//! Running the bundled tools, and stopping them completely.
//!
//! `yt-dlp.exe` is a self-extracting program that starts a second copy of
//! itself, which in turn starts FFmpeg and Deno. Killing just the process we
//! spawned would leave the rest downloading in the background, so each run is
//! placed in a Windows Job Object and the whole job is terminated at once. If
//! Clipdock itself dies, Windows closes the job handle and does the same.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;

pub const CANCELLED: &str = "__cancelled__";

#[derive(Clone, Copy)]
pub enum Tool {
    YtDlp,
    Ffmpeg,
    Ffprobe,
    Deno,
}

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Tool::YtDlp => "yt-dlp",
            Tool::Ffmpeg => "ffmpeg",
            Tool::Ffprobe => "ffprobe",
            Tool::Deno => "deno",
        }
    }
}

/// Tauri strips the target triple and places sidecars beside the app's exe,
/// both in `tauri dev` and once installed.
pub fn bin_dir() -> Result<PathBuf, String> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .ok_or_else(|| "Clipdock can't find its own install folder.".to_string())
}

pub fn tool_path(tool: Tool) -> Result<PathBuf, String> {
    let file = format!("{}{}", tool.name(), std::env::consts::EXE_SUFFIX);
    let path = bin_dir()?.join(&file);
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!(
            "{file} is missing from the Clipdock folder. Antivirus software sometimes removes it. Reinstall Clipdock to restore it."
        ))
    }
}

/// Held shared while yt-dlp is in use, and alone while it replaces itself.
pub static TOOL_LOCK: tokio::sync::RwLock<()> = tokio::sync::RwLock::const_new(());

pub fn command(tool: Tool) -> Result<Command, String> {
    Ok(prepare(Command::new(tool_path(tool)?)))
}

fn prepare(mut cmd: Command) -> Command {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    #[cfg(unix)]
    cmd.process_group(0);
    cmd
}

/// Handle to a process and everything it starts.
struct ProcessTree {
    #[cfg(windows)]
    job: std::os::windows::io::OwnedHandle,
    #[cfg(unix)]
    pgid: i32,
}

impl ProcessTree {
    #[cfg(windows)]
    fn attach(child: &Child) -> Result<Self, String> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::*;
        let err = |what: &str| format!("{what} ({})", std::io::Error::last_os_error());
        let process = child.raw_handle().ok_or("The download process ended immediately.")?;
        // SAFETY: every handle passed here is live, and the job handle is owned
        // by `OwnedHandle` as soon as it has been checked.
        unsafe {
            let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if raw.is_null() {
                return Err(err("Windows wouldn't create a job for the download"));
            }
            let job = OwnedHandle::from_raw_handle(raw as _);
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let configured = SetInformationJobObject(
                job.as_raw_handle() as _,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const _,
                std::mem::size_of_val(&info) as u32,
            );
            if configured == 0
                || AssignProcessToJobObject(job.as_raw_handle() as _, process as _) == 0
            {
                return Err(err("Windows wouldn't manage the download process"));
            }
            Ok(Self { job })
        }
    }

    #[cfg(unix)]
    fn attach(child: &Child) -> Result<Self, String> {
        let pgid = child.id().ok_or("The download process ended immediately.")? as i32;
        Ok(Self { pgid })
    }

    fn kill(&self) {
        #[cfg(windows)]
        unsafe {
            use std::os::windows::io::AsRawHandle;
            windows_sys::Win32::System::JobObjects::TerminateJobObject(
                self.job.as_raw_handle() as _,
                1,
            );
        }
        #[cfg(unix)]
        unsafe {
            libc::killpg(self.pgid, libc::SIGKILL);
        }
    }
}

/// Cancellation switch for one queue item, shared by all its steps.
#[derive(Default)]
pub struct JobControl {
    cancelled: AtomicBool,
    tree: Mutex<Option<ProcessTree>>,
}

impl JobControl {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(tree) = self.tree.lock().unwrap().as_ref() {
            tree.kill();
        }
    }
}

#[derive(Default)]
pub struct Jobs(Mutex<HashMap<String, Arc<JobControl>>>);

impl Jobs {
    pub fn register(&self, id: &str) -> Result<Arc<JobControl>, String> {
        let mut jobs = self.0.lock().unwrap();
        if jobs.contains_key(id) {
            return Err("This item is already downloading.".into());
        }
        let ctl = Arc::new(JobControl::default());
        jobs.insert(id.to_string(), ctl.clone());
        Ok(ctl)
    }

    pub fn remove(&self, id: &str) {
        self.0.lock().unwrap().remove(id);
    }

    pub fn cancel(&self, id: &str) {
        let ctl = self.0.lock().unwrap().get(id).cloned();
        if let Some(ctl) = ctl {
            ctl.cancel();
        }
    }

    pub fn cancel_all(&self) {
        for ctl in self.0.lock().unwrap().values() {
            ctl.cancel();
        }
    }

    pub fn any_active(&self) -> bool {
        !self.0.lock().unwrap().is_empty()
    }
}

/// Which pipe a line came from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pipe {
    Out,
    Err,
}

/// Splits on `\n` and `\r`: FFmpeg redraws its status line with bare carriage
/// returns, so waiting for newlines would hide all progress until the end.
async fn pump<R: AsyncRead + Unpin>(mut r: R, pipe: Pipe, tx: mpsc::Sender<(Pipe, String)>) {
    let mut buf = [0u8; 8192];
    let mut line: Vec<u8> = Vec::new();
    loop {
        let n = match r.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        for &b in &buf[..n] {
            if b == b'\n' || b == b'\r' {
                if !line.is_empty() {
                    let text = String::from_utf8_lossy(&line).into_owned();
                    line.clear();
                    if tx.send((pipe, text)).await.is_err() {
                        return;
                    }
                }
            } else {
                line.push(b);
            }
        }
    }
    if !line.is_empty() {
        let _ = tx.send((pipe, String::from_utf8_lossy(&line).into_owned())).await;
    }
}

/// Runs a tool, passing each output line to `on_line` as it is printed.
/// Returns whether it exited cleanly, or `CANCELLED`.
pub async fn run_lines(
    mut cmd: Command,
    ctl: &JobControl,
    mut on_line: impl FnMut(Pipe, &str),
) -> Result<bool, String> {
    if ctl.is_cancelled() {
        return Err(CANCELLED.into());
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("A bundled tool couldn't start: {e}"))?;
    match ProcessTree::attach(&child) {
        Ok(tree) => *ctl.tree.lock().unwrap() = Some(tree),
        Err(e) => {
            let _ = child.kill().await;
            return Err(e);
        }
    }
    // A cancel that landed between the first check and attaching.
    if ctl.is_cancelled() {
        ctl.cancel();
    }
    let (tx, mut rx) = mpsc::channel(256);
    if let Some(out) = child.stdout.take() {
        tokio::spawn(pump(out, Pipe::Out, tx.clone()));
    }
    if let Some(err) = child.stderr.take() {
        tokio::spawn(pump(err, Pipe::Err, tx.clone()));
    }
    drop(tx);
    while let Some((pipe, line)) = rx.recv().await {
        on_line(pipe, &line);
    }
    let status = child.wait().await;
    *ctl.tree.lock().unwrap() = None;
    if ctl.is_cancelled() {
        return Err(CANCELLED.into());
    }
    Ok(status.map(|s| s.success()).unwrap_or(false))
}

pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs a short command to completion, giving up after `secs`.
pub async fn output(cmd: Command, secs: u64) -> Result<Output, String> {
    let ctl = JobControl::default();
    let (mut stdout, mut stderr) = (String::new(), String::new());
    let run = run_lines(cmd, &ctl, |pipe, line| {
        let target = if pipe == Pipe::Out { &mut stdout } else { &mut stderr };
        target.push_str(line);
        target.push('\n');
    });
    let finished = tokio::time::timeout(Duration::from_secs(secs), run).await;
    match finished {
        Ok(result) => {
            let success = result?;
            Ok(Output { success, stdout, stderr })
        }
        Err(_) => {
            ctl.cancel();
            Err("The site took too long to respond. Check your connection and try again.".into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shell that starts a second, long-running process, like yt-dlp does.
    fn nested() -> Command {
        #[cfg(windows)]
        let (shell, args) = ("cmd", ["/c", "echo ready& cmd /c ping -n 30 127.0.0.1"]);
        #[cfg(unix)]
        let (shell, args) = ("sh", ["-c", "echo ready; sh -c 'sleep 30; true'; true"]);
        let mut cmd = Command::new(shell);
        cmd.args(args);
        prepare(cmd)
    }

    #[tokio::test]
    async fn cancel_stops_the_whole_tree() {
        let jobs = Jobs::default();
        let ctl = jobs.register("a").unwrap();
        assert!(jobs.register("a").is_err());
        let started = std::time::Instant::now();
        // The grandchild keeps the pipe open, so this only returns once it is dead too.
        let result = run_lines(nested(), &ctl, |_, line| {
            if line.trim() == "ready" {
                jobs.cancel("a");
            }
        })
        .await;
        assert_eq!(result, Err(CANCELLED.to_string()));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[tokio::test]
    async fn splits_on_carriage_returns() {
        let (tx, mut rx) = mpsc::channel(8);
        pump(&b"a\rb\r\nc"[..], Pipe::Out, tx).await;
        let mut lines = vec![];
        while let Some((_, l)) = rx.recv().await {
            lines.push(l);
        }
        assert_eq!(lines, ["a", "b", "c"]);
    }
}
