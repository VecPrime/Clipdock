//! One queue item, start to finish:
//! 1. yt-dlp fetches the streams into a hidden working folder;
//! 2. FFmpeg converts them only if an editor would reject them;
//! 3. the finished file moves into the save folder, then the extras follow.
//!
//! Nothing half-finished ever appears under its final name.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::errors;
use crate::metadata::{base_args, check_url};
use crate::naming::{self, NameParts};
use crate::process::{self, run_lines, JobControl, Pipe, Tool, CANCELLED};
use crate::srt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Picture and sound in one file.
    Both,
    Audio,
    /// Picture only, no sound track at all.
    Video,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub id: String,
    pub url: String,
    pub mode: Mode,
    /// Short side in pixels, from `Resolution::res`. None means the best there is.
    pub res: Option<u32>,
    pub fps: u32,
    /// "wav" or "mp3"
    pub audio_format: String,
    pub audio_bitrate: u32,
    pub editor_ready: bool,
    pub trim_start: Option<f64>,
    pub trim_end: Option<f64>,
    /// "jpg", "png" or none
    pub thumbnail: Option<String>,
    pub subtitle_lang: Option<String>,
    pub save_dir: String,
    pub filename_template: String,
    pub cookies_file: Option<String>,
    // Already known from the preview; used for the filename.
    pub title: String,
    pub creator: String,
    pub upload_date: String,
    pub game: String,
    pub video_id: String,
    pub resolution_label: String,
    pub duration: Option<f64>,
    /// Cut widescreen video to 9:16. 0 keeps the left edge, 1 the right.
    #[serde(default)]
    pub crop: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOutcome {
    pub path: String,
    pub size: u64,
    /// Extras that couldn't be saved. The video itself is fine.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent<'a> {
    id: &'a str,
    /// "downloading" or "processing"
    status: &'a str,
    detail: &'a str,
    percent: Option<f64>,
    /// Bytes per second
    speed: Option<f64>,
    /// Seconds
    eta: Option<f64>,
}

/// Emits `download-progress`, at most about seven times a second per item.
struct Reporter<'a> {
    app: &'a AppHandle,
    id: &'a str,
    last: Option<(Instant, String)>,
}

impl Reporter<'_> {
    fn send(&mut self, status: &str, detail: &str, percent: Option<f64>, speed: Option<f64>, eta: Option<f64>) {
        if let Some((at, last_detail)) = &self.last {
            if last_detail == detail && at.elapsed() < Duration::from_millis(140) {
                return;
            }
        }
        self.last = Some((Instant::now(), detail.to_string()));
        let percent = percent.map(|p| p.clamp(0.0, 100.0));
        let _ = self.app.emit(
            "download-progress",
            ProgressEvent { id: self.id, status, detail, percent, speed, eta },
        );
    }
}

type Trim = Option<(f64, f64)>;

impl DownloadTask {
    fn trim(&self) -> Result<Trim, String> {
        if self.trim_start.is_none() && self.trim_end.is_none() {
            return Ok(None);
        }
        let start = self.trim_start.unwrap_or(0.0).max(0.0);
        let end = self
            .trim_end
            .or(self.duration)
            .ok_or("Set an out point. This video's length isn't known.")?;
        if let Some(d) = self.duration {
            if start >= d {
                return Err("The in point is past the end of the video.".into());
            }
        }
        if end - start < 0.1 {
            return Err("The out point has to be after the in point.".into());
        }
        Ok(Some((start, self.duration.map_or(end, |d| end.min(d)))))
    }

    fn final_ext(&self) -> &str {
        match self.mode {
            Mode::Audio if self.audio_format == "mp3" => "mp3",
            Mode::Audio => "wav",
            _ => "mp4",
        }
    }
}

/// yt-dlp's `-f` and `-S` for this task.
fn format_args(task: &DownloadTask, trimmed: bool) -> Vec<String> {
    let pick = match task.mode {
        Mode::Audio => "ba/b",
        // Trimming video re-encodes inside yt-dlp. Always pairing it with m4a
        // audio makes an mp4, so FFmpeg writes H.264 rather than slow VP9.
        _ if trimmed => "bv*+ba[ext=m4a]/b[ext=mp4]/bv*+ba/b/bv*",
        Mode::Both => "bv*+ba/b/bv*",
        Mode::Video => "bv/bv*/b",
    };
    let mut args = vec!["-f".to_string(), pick.to_string()];
    if task.mode == Mode::Audio {
        return args;
    }
    // Size and frame rate first, then SDR over HDR, then H.264 when it exists.
    let mut sort = vec!["lang".to_string()];
    sort.push(task.res.map_or("res".into(), |r| format!("res:{r}")));
    sort.push(format!("fps:{}", task.fps));
    sort.push("+hdr".into());
    if task.editor_ready {
        sort.push("vcodec:h264".into());
    }
    if task.editor_ready {
        sort.push("acodec:aac".into());
    }
    sort.push("quality".into());
    args.extend(["-S".into(), sort.join(",")]);
    // Matroska rounds timestamps to the millisecond, which editors read as a
    // variable frame rate, so clips (H.264 by now) go straight into mp4.
    let container = if trimmed { "mp4" } else { "mp4/mkv" };
    args.extend(["--merge-output-format".into(), container.into()]);
    args
}

fn trim_args(task: &DownloadTask, trim: Trim) -> Vec<String> {
    let Some((start, end)) = trim else { return vec![] };
    // Without forced keyframes the cut lands on the nearest one, seconds off,
    // and audio-only clips keep the length of everything before the in point.
    let encoder = if task.mode == Mode::Audio {
        // The most Opus accepts for a single channel.
        "ffmpeg_o:-b:a 256k"
    } else {
        "ffmpeg_o:-crf 18 -preset veryfast -pix_fmt yuv420p -b:a 320k"
    };
    vec![
        "--download-sections".into(),
        format!("*{start:.3}-{end:.3}"),
        "--force-keyframes-at-cuts".into(),
        "--downloader-args".into(),
        encoder.into(),
    ]
}

const PROGRESS: &str = "download:@P|%(info.format_id)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s";
const PLAN: &str = "before_dl:@F%(requested_formats.:.{format_id,filesize,filesize_approx})j";

/// Combines the separate video and audio downloads into one percentage.
#[derive(Default)]
struct StreamProgress {
    /// (format id, expected bytes)
    plan: Vec<(String, f64)>,
    done: HashMap<String, f64>,
}

struct Tick {
    percent: Option<f64>,
    speed: Option<f64>,
    eta: Option<f64>,
}

impl StreamProgress {
    fn set_plan(&mut self, json: &str) {
        let Ok(Value::Array(list)) = serde_json::from_str::<Value>(json) else { return };
        self.plan = list
            .iter()
            .map(|f| {
                let size = f["filesize"].as_f64().or(f["filesize_approx"].as_f64()).unwrap_or(0.0);
                (f["format_id"].as_str().unwrap_or("").to_string(), size)
            })
            .collect();
        if self.plan.iter().any(|(_, size)| *size <= 0.0) {
            // Sizes unknown: the picture is nearly all of the data.
            for (i, item) in self.plan.iter_mut().enumerate() {
                item.1 = if i == 0 { 0.9 } else { 0.1 };
            }
        }
    }

    fn line(&mut self, line: &str) -> Option<Tick> {
        let f: Vec<&str> = line.strip_prefix("@P|")?.split('|').collect();
        let num = |i: usize| f.get(i).and_then(|s| s.parse::<f64>().ok());
        let id = f.first()?.to_string();
        let total = num(2).or(num(3)).filter(|t| *t > 0.0);
        let fraction = total.map(|t| (num(1).unwrap_or(0.0) / t).min(1.0));
        let speed = num(4);
        let mut eta = num(5);
        let percent = if self.plan.len() < 2 {
            fraction.map(|x| x * 100.0)
        } else {
            // HLS estimates wobble; never let the bar run backwards.
            let seen = self.done.entry(id.clone()).or_insert(0.0);
            *seen = seen.max(fraction.unwrap_or(0.0));
            let whole: f64 = self.plan.iter().map(|(_, s)| s).sum();
            let got: f64 = self
                .plan
                .iter()
                .map(|(id, s)| s * self.done.get(id).copied().unwrap_or(0.0))
                .sum();
            // Add the streams still to come to yt-dlp's per-stream estimate.
            if let (Some(e), Some(sp)) = (eta, speed.filter(|s| *s > 0.0)) {
                let later: f64 = self
                    .plan
                    .iter()
                    .filter(|(p, s)| *p != id && *s > 1.0 && !self.done.contains_key(p))
                    .map(|(_, s)| s)
                    .sum();
                eta = Some(e + later / sp);
            }
            Some(got / whole * 100.0)
        };
        Some(Tick { percent, speed, eta })
    }
}

/// Reads `time=00:00:05.20` from FFmpeg's status line.
fn ffmpeg_time(line: &str) -> Option<f64> {
    let t = line.split("time=").nth(1)?.split_whitespace().next()?;
    t.split(':').try_fold(0.0, |acc, part| part.parse::<f64>().ok().map(|n| acc * 60.0 + n))
}

fn keep_error(log: &mut String, line: &str) {
    if log.len() < 64 * 1024 {
        log.push_str(line);
        log.push('\n');
    }
}

/// Hidden folder inside the save folder, so the last step is an instant rename
/// and large VODs never pass through the system drive.
struct WorkDir(PathBuf);

impl WorkDir {
    fn create(save_dir: &Path, id: &str) -> Result<Self, String> {
        if !save_dir.is_dir() {
            return Err("The save folder doesn't exist any more. Choose another one.".into());
        }
        let safe: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        let dir = save_dir.join(format!(".clipdock-{safe}"));
        std::fs::create_dir_all(&dir)
            .map_err(|_| "Clipdock can't write to that folder. Choose another one.".to_string())?;
        Ok(Self(dir))
    }

    async fn remove(self) {
        // Windows can hold a killed process's files open for a moment.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }

    /// Largest finished file whose name starts with `prefix`.
    fn find(&self, prefix: &str, exts: Option<&[&str]>) -> Option<PathBuf> {
        std::fs::read_dir(&self.0)
            .ok()?
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
            .map(|e| e.path())
            .filter(|p| {
                let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                !matches!(ext, "part" | "ytdl" | "json") && exts.map_or(true, |list| list.contains(&ext))
            })
            .max_by_key(|p| p.metadata().map(|m| m.len()).unwrap_or(0))
    }
}

pub async fn run(app: &AppHandle, task: DownloadTask, ctl: Arc<JobControl>) -> Result<DownloadOutcome, String> {
    let trim = task.trim()?;
    let key = check_url(&task.url)?.0;
    errors::forget(key.as_str());
    let work = WorkDir::create(Path::new(&task.save_dir), &task.id)?;
    let result = steps(app, &task, trim, &ctl, &work).await;
    work.remove().await;
    result.map_err(|e| if ctl.is_cancelled() { CANCELLED.into() } else { e })
}

async fn steps(
    app: &AppHandle,
    task: &DownloadTask,
    trim: Trim,
    ctl: &JobControl,
    work: &WorkDir,
) -> Result<DownloadOutcome, String> {
    let mut report = Reporter { app, id: &task.id, last: None };
    let (url, platform) = check_url(&task.url)?;

    fetch_streams(task, url.as_str(), trim, ctl, work, &mut report).await?;
    let source = work
        .find("media.", None)
        .ok_or("The download finished without producing a file. Try again.")?;
    let (finished, ext) = finalize(task, &source, ctl, work, &mut report).await?;

    let save_dir = Path::new(&task.save_dir);
    let name = naming::render(
        &task.filename_template,
        &NameParts {
            platform: platform.label(),
            title: &task.title,
            channel: &task.creator,
            date: &task.upload_date,
            game: &task.game,
            resolution: if task.mode == Mode::Audio { "" } else { &task.resolution_label },
            id: &task.video_id,
        },
    );
    let mut exts = vec![ext.as_str()];
    if let Some(t) = &task.thumbnail {
        exts.push(t);
    }
    if task.subtitle_lang.is_some() {
        exts.push("srt");
    }

    let mut warnings = Vec::new();
    let (mut thumb, mut subs) = (None, None);
    if task.thumbnail.is_some() || task.subtitle_lang.is_some() {
        report.send("processing", "Saving extras", None, None, None);
        (thumb, subs) = fetch_extras(task, url.as_str(), ctl, work, &mut warnings).await?;
    }

    // Chosen last, with no waiting in between, so parallel items can't collide.
    let stem = naming::free_stem(save_dir, &name, &exts);
    let target = naming::with_ext(save_dir, &stem, &ext);
    std::fs::rename(&finished, &target).map_err(|e| format!("The finished file couldn't be saved: {e}"))?;
    if let (Some(file), Some(t)) = (thumb, &task.thumbnail) {
        if std::fs::rename(file, naming::with_ext(save_dir, &stem, t)).is_err() {
            warnings.push("The thumbnail couldn't be saved.".into());
        }
    }
    if let Some(file) = subs {
        let saved = std::fs::read_to_string(file).and_then(|text| {
            let text = match trim {
                Some((start, end)) => srt::trim(&text, start, end),
                None => text,
            };
            std::fs::write(naming::with_ext(save_dir, &stem, "srt"), text)
        });
        if saved.is_err() {
            warnings.push("The subtitles couldn't be saved.".into());
        }
    }

    Ok(DownloadOutcome {
        size: target.metadata().map(|m| m.len()).unwrap_or(0),
        path: target.to_string_lossy().into_owned(),
        warnings,
    })
}

async fn fetch_streams(
    task: &DownloadTask,
    url: &str,
    trim: Trim,
    ctl: &JobControl,
    work: &WorkDir,
    report: &mut Reporter<'_>,
) -> Result<(), String> {
    let mut cmd = process::command(Tool::YtDlp)?;
    // Checked here so a missing FFmpeg is reported before a long download.
    process::tool_path(Tool::Ffmpeg)?;
    process::tool_path(Tool::Ffprobe)?;
    cmd.args(base_args(task.cookies_file.as_deref())?)
        .arg("--ffmpeg-location")
        .arg(process::bin_dir()?)
        .args(["--newline", "--progress", "--no-quiet", "--progress-delta", "0.2"])
        .args(["--progress-template", PROGRESS, "--print", PLAN])
        .args(["--no-mtime", "--concurrent-fragments", "4", "--retries", "5"])
        .args(format_args(task, trim.is_some()))
        .args(trim_args(task, trim))
        .arg("-P")
        .arg(&work.0)
        .args(["-o", "media.%(ext)s", "--"])
        .arg(url);

    let detail = if trim.is_some() { "Downloading the clip" } else { "Downloading" };
    report.send("downloading", detail, Some(0.0), None, None);
    let started = Instant::now();
    let mut streams = StreamProgress::default();
    let mut log = String::new();
    let ok = run_lines(cmd, ctl, |pipe, line| {
        if let Some(plan) = line.strip_prefix("@F") {
            streams.set_plan(plan);
        } else if let Some(t) = streams.line(line) {
            report.send("downloading", detail, t.percent, t.speed, t.eta);
        } else if let (Some((start, end)), Some(at)) = (trim, ffmpeg_time(line)) {
            // Clips are cut by FFmpeg, which reports position instead of bytes.
            let part = (at / (end - start)).clamp(0.0, 1.0);
            let eta = (part > 0.02).then(|| started.elapsed().as_secs_f64() * (1.0 - part) / part);
            report.send("downloading", detail, Some(part * 100.0), None, eta);
        } else if line.starts_with("[Merger]") {
            report.send("processing", "Joining picture and sound", None, None, None);
        } else if pipe == Pipe::Err {
            keep_error(&mut log, line);
        }
    })
    .await?;
    if ok {
        Ok(())
    } else {
        Err(errors::report(url, &log))
    }
}

/// What ffprobe says about a downloaded file.
#[derive(Debug, Default, Clone, PartialEq)]
struct Probe {
    vcodec: Option<String>,
    pix_fmt: String,
    fps: f64,
    /// Exact rate as a fraction, e.g. 60000/1001
    rate: (u32, u32),
    acodec: Option<String>,
    duration: f64,
    width: u32,
    height: u32,
}

fn parse_probe(json: &Value) -> Probe {
    let mut p = Probe {
        duration: json["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0),
        ..Default::default()
    };
    for s in json["streams"].as_array().into_iter().flatten() {
        let codec = s["codec_name"].as_str().unwrap_or("unknown").to_string();
        match s["codec_type"].as_str() {
            Some("video") if p.vcodec.is_none() && s["disposition"]["attached_pic"] != 1 => {
                p.vcodec = Some(codec);
                p.pix_fmt = s["pix_fmt"].as_str().unwrap_or("").into();
                p.width = s["width"].as_u64().unwrap_or(0) as u32;
                p.height = s["height"].as_u64().unwrap_or(0) as u32;
                let rate = |k: &str| -> Option<(u32, u32)> {
                    let (n, d) = s[k].as_str()?.split_once('/')?;
                    let (n, d) = (n.parse().ok()?, d.parse().ok()?);
                    (n > 0 && d > 0).then_some((n, d))
                };
                if let Some((n, d)) = rate("avg_frame_rate").or(rate("r_frame_rate")) {
                    p.rate = (n, d);
                    p.fps = f64::from(n) / f64::from(d);
                }
            }
            Some("audio") if p.acodec.is_none() => p.acodec = Some(codec),
            _ => {}
        }
    }
    p
}

async fn probe(file: &Path) -> Result<Probe, String> {
    let mut cmd = process::command(Tool::Ffprobe)?;
    cmd.args(["-v", "error", "-show_streams", "-show_format", "-of", "json"]).arg(file);
    let out = process::output(cmd, 120).await?;
    let json = serde_json::from_str(&out.stdout)
        .map_err(|_| "The downloaded file is damaged. Try again.".to_string())?;
    Ok(parse_probe(&json))
}

#[derive(Debug, PartialEq)]
struct Plan {
    args: Vec<String>,
    ext: String,
    detail: &'static str,
}

/// Decides the FFmpeg pass. `None` means the file is already right as it is.
fn plan_conversion(task: &DownloadTask, p: &Probe, source_ext: &str) -> Result<Option<Plan>, String> {
    let s = |list: &[&str]| list.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    if task.mode == Mode::Audio {
        if p.acodec.is_none() {
            return Err("This video has no sound to extract.".into());
        }
        let mut args = s(&["-map", "0:a:0", "-vn"]);
        // 48 kHz is the native rate of video projects.
        if task.final_ext() == "mp3" {
            args.extend(s(&["-c:a", "libmp3lame", "-b:a"]));
            args.push(format!("{}k", task.audio_bitrate.clamp(64, 320)));
        } else {
            args.extend(s(&["-c:a", "pcm_s16le"]));
        }
        args.extend(s(&["-ar", "48000"]));
        let detail = if task.final_ext() == "mp3" { "Converting to MP3" } else { "Converting to WAV" };
        return Ok(Some(Plan { args, ext: task.final_ext().into(), detail }));
    }

    let Some(vcodec) = p.vcodec.as_deref() else {
        return Err("This link only has sound. Choose Audio only instead.".into());
    };
    let keep_audio = task.mode == Mode::Both && p.acodec.is_some();
    let halve = p.fps > f64::from(task.fps) * 1.05;
    let plain = vcodec == "h264" && matches!(p.pix_fmt.as_str(), "yuv420p" | "yuvj420p");
    // Only something wider than 9:16 has sides to cut off.
    let crop = task.crop.filter(|_| u64::from(p.width) * 16 > u64::from(p.height) * 9 + u64::from(p.height) / 10);
    let encode_video = crop.is_some() || halve || (task.editor_ready && !plain);
    let encode_audio = keep_audio && task.editor_ready && p.acodec.as_deref() != Some("aac");

    let mp4_video = encode_video || matches!(vcodec, "h264" | "hevc" | "av1");
    let mp4_audio = !keep_audio || encode_audio || matches!(p.acodec.as_deref(), Some("aac" | "mp3"));
    let ext = if task.editor_ready || (mp4_video && mp4_audio) { "mp4" } else { "mkv" };
    let drop_audio = task.mode == Mode::Video && p.acodec.is_some();
    if !encode_video && !encode_audio && !drop_audio && source_ext == ext {
        return Ok(None);
    }

    let mut args = s(&["-map", "0:v:0"]);
    if keep_audio {
        args.extend(s(&["-map", "0:a:0"]));
    } else {
        args.push("-an".into());
    }
    if encode_video {
        // Halve 59.94 to 29.97, not 30, so frames are dropped evenly.
        let rate = if halve && (p.fps / 2.0 - f64::from(task.fps)).abs() < 0.5 {
            format!("{}/{}", p.rate.0, p.rate.1 * 2)
        } else if halve {
            task.fps.to_string()
        } else {
            String::new()
        };
        let mut filter = String::new();
        if !rate.is_empty() {
            filter = format!("fps={rate},");
        }
        if let Some(at) = crop {
            let at = at.clamp(0.0, 1.0);
            filter.push_str(&format!(
                "crop=trunc(ih*9/32)*2:ih:(iw-ow)*{at:.3}:0,scale=1080:1920:flags=lanczos,setsar=1,format=yuv420p"
            ));
        } else {
            filter.push_str("scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p");
        }
        args.extend(s(&["-vf", &filter, "-fps_mode", "cfr"]));
        args.extend(s(&["-c:v", "libx264", "-preset", "veryfast", "-crf", "18"]));
    } else {
        args.extend(s(&["-c:v", "copy"]));
    }
    if keep_audio {
        args.extend(if encode_audio { s(&["-c:a", "aac", "-b:a", "320k"]) } else { s(&["-c:a", "copy"]) });
    }
    if ext == "mp4" {
        args.extend(s(&["-movflags", "+faststart"]));
    }
    let detail = match (encode_video, halve && plain) {
        _ if crop.is_some() => "Cropping to 9:16",
        (true, true) => "Converting to a lower frame rate",
        (true, false) => "Converting to H.264",
        _ if drop_audio => "Removing the sound",
        _ => "Finishing the file",
    };
    Ok(Some(Plan { args, ext: ext.into(), detail }))
}

async fn finalize(
    task: &DownloadTask,
    source: &Path,
    ctl: &JobControl,
    work: &WorkDir,
    report: &mut Reporter<'_>,
) -> Result<(PathBuf, String), String> {
    let info = probe(source).await?;
    let source_ext = source.extension().and_then(|e| e.to_str()).unwrap_or("").to_string();
    let Some(plan) = plan_conversion(task, &info, &source_ext)? else {
        return Ok((source.to_path_buf(), source_ext));
    };
    let target = work.0.join(format!("final.{}", plan.ext));
    let mut cmd = process::command(Tool::Ffmpeg)?;
    cmd.args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-progress", "pipe:1", "-i"])
        .arg(source)
        .args(&plan.args)
        .arg(&target);

    report.send("processing", plan.detail, Some(0.0), None, None);
    let started = Instant::now();
    let mut log = String::new();
    let ok = run_lines(cmd, ctl, |pipe, line| {
        if pipe == Pipe::Err {
            return keep_error(&mut log, line);
        }
        let Some(at) = line.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) else { return };
        if info.duration > 0.0 {
            let part = (at / 1e6 / info.duration).clamp(0.0, 1.0);
            let eta = (part > 0.02).then(|| started.elapsed().as_secs_f64() * (1.0 - part) / part);
            report.send("processing", plan.detail, Some(part * 100.0), None, eta);
        }
    })
    .await?;
    if !ok {
        let l = log.to_lowercase();
        errors::report(check_url(&task.url)?.0.as_str(), &log);
        return Err(if l.contains("no space left") {
            "The drive is full. Free up space or choose another folder.".into()
        } else {
            let last = log.lines().last().unwrap_or("no reason given").to_string();
            format!("The file downloaded but couldn't be converted: {last}")
        });
    }
    Ok((target, plan.ext))
}

/// Thumbnail and subtitles run separately from the video, so a rate-limited
/// caption can't throw away a finished download.
async fn fetch_extras(
    task: &DownloadTask,
    url: &str,
    ctl: &JobControl,
    work: &WorkDir,
    warnings: &mut Vec<String>,
) -> Result<(Option<PathBuf>, Option<PathBuf>), String> {
    let mut cmd = process::command(Tool::YtDlp)?;
    cmd.args(base_args(task.cookies_file.as_deref())?)
        .arg("--ffmpeg-location")
        .arg(process::bin_dir()?)
        .args(["--skip-download", "--ignore-errors", "--no-warnings", "-P"])
        .arg(&work.0)
        .args(["-o", "extra.%(ext)s"]);
    if let Some(format) = &task.thumbnail {
        cmd.args(["--write-thumbnail", "--convert-thumbnails", format]);
    }
    if let Some(lang) = &task.subtitle_lang {
        cmd.args(["--write-subs", "--write-auto-subs", "--sub-format", "srt/vtt/best"])
            .args(["--convert-subs", "srt", "--sub-langs", lang]);
    }
    cmd.arg("--").arg(url);
    if let Err(e) = run_lines(cmd, ctl, |_, _| {}).await {
        if e == CANCELLED {
            return Err(e);
        }
    }
    let thumb = task.thumbnail.as_deref().and_then(|t| work.find("extra.", Some(&[t])));
    let subs = task.subtitle_lang.as_ref().and_then(|_| work.find("extra.", Some(&["srt"])));
    if task.thumbnail.is_some() && thumb.is_none() {
        warnings.push("The thumbnail couldn't be downloaded.".into());
    }
    if task.subtitle_lang.is_some() && subs.is_none() {
        warnings.push("The subtitles couldn't be downloaded.".into());
    }
    Ok((thumb, subs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(mode: Mode) -> DownloadTask {
        DownloadTask {
            id: "a".into(), url: String::new(), mode, res: Some(1080), fps: 60,
            audio_format: "wav".into(), audio_bitrate: 320, editor_ready: true,
            trim_start: None, trim_end: None, thumbnail: None, subtitle_lang: None,
            save_dir: String::new(), filename_template: String::new(), cookies_file: None,
            title: String::new(), creator: String::new(), upload_date: String::new(),
            game: String::new(), video_id: String::new(), resolution_label: String::new(),
            duration: Some(100.0),
            crop: None,
        }
    }

    fn source(v: &str, fps: f64, a: Option<&str>) -> Probe {
        Probe {
            vcodec: Some(v.into()), pix_fmt: "yuv420p".into(), fps, rate: (60000, 1001),
            acodec: a.map(Into::into), duration: 100.0, width: 1920, height: 1080,
        }
    }

    fn plan(t: &DownloadTask, p: &Probe, ext: &str) -> String {
        plan_conversion(t, p, ext).unwrap().map_or("none".into(), |p| format!("{} > {}", p.args.join(" "), p.ext))
    }

    #[test]
    fn leaves_compatible_files_untouched() {
        assert_eq!(plan(&task(Mode::Both), &source("h264", 59.94, Some("aac")), "mp4"), "none");
        assert_eq!(plan(&task(Mode::Video), &source("h264", 59.94, None), "mp4"), "none");
    }

    #[test]
    fn converts_only_what_editors_reject() {
        let p = plan(&task(Mode::Both), &source("vp9", 59.94, Some("opus")), "mkv");
        assert!(p.contains("libx264") && p.contains("-c:a aac") && p.ends_with("> mp4"), "{p}");
        let p = plan(&task(Mode::Both), &source("h264", 59.94, Some("opus")), "mkv");
        assert!(p.contains("-c:v copy") && p.contains("-c:a aac"), "{p}");
    }

    #[test]
    fn mutes_without_reencoding() {
        let p = plan(&task(Mode::Video), &source("h264", 30.0, Some("aac")), "mp4");
        assert!(p.contains("-an") && p.contains("-c:v copy"), "{p}");
    }

    #[test]
    fn halves_frame_rate_exactly() {
        let mut t = task(Mode::Both);
        t.fps = 30;
        assert!(plan(&t, &source("h264", 59.94, Some("aac")), "mp4").contains("fps=60000/2002"));
        assert_eq!(plan(&t, &source("h264", 29.97, Some("aac")), "mp4"), "none");
    }

    #[test]
    fn original_codecs_stay_put() {
        let mut t = task(Mode::Both);
        t.editor_ready = false;
        assert_eq!(plan(&t, &source("vp9", 60.0, Some("opus")), "mkv"), "none");
        assert_eq!(plan(&t, &source("av1", 60.0, Some("aac")), "mp4"), "none");
    }

    #[test]
    fn audio_needs_a_sound_track() {
        assert!(plan_conversion(&task(Mode::Audio), &source("h264", 30.0, None), "mp4").is_err());
        assert!(plan(&task(Mode::Audio), &source("h264", 30.0, Some("aac")), "m4a").contains("pcm_s16le"));
    }

    #[test]
    fn crops_only_wide_video() {
        let mut t = task(Mode::Both);
        t.crop = Some(0.5);
        let p = plan(&t, &source("h264", 30.0, Some("aac")), "mp4");
        assert!(p.contains("crop=") && p.contains("scale=1080:1920") && p.contains("-c:a copy"), "{p}");
        let mut tall = source("h264", 30.0, Some("aac"));
        (tall.width, tall.height) = (1080, 1920);
        assert_eq!(plan(&t, &tall, "mp4"), "none");
    }

    #[test]
    fn validates_trim() {
        let mut t = task(Mode::Both);
        assert_eq!(t.trim(), Ok(None));
        t.trim_start = Some(10.0);
        assert_eq!(t.trim(), Ok(Some((10.0, 100.0))));
        t.trim_end = Some(500.0);
        assert_eq!(t.trim(), Ok(Some((10.0, 100.0))));
        t.trim_end = Some(10.0);
        assert!(t.trim().is_err());
        t.trim_start = Some(200.0);
        assert!(t.trim().is_err());
    }

    #[test]
    fn blends_two_streams_into_one_bar() {
        let mut s = StreamProgress::default();
        s.set_plan(r#"[{"format_id":"299","filesize":900},{"format_id":"140","filesize":100}]"#);
        assert_eq!(s.line("@P|299|450|900|NA|100.0|4").unwrap().percent, Some(45.0));
        assert_eq!(s.line("@P|299|450|900|NA|100.0|4").unwrap().eta, Some(5.0));
        s.line("@P|299|900|900|NA|NA|NA");
        assert_eq!(s.line("@P|140|50|100|NA|100.0|0.5").unwrap().percent, Some(95.0));
        assert!(s.line("[download] Destination").is_none());
    }

    #[test]
    fn reads_ffmpeg_status() {
        assert_eq!(ffmpeg_time("frame=1 size=0kB time=00:01:05.50 bitrate=N/A speed=2x"), Some(65.5));
        assert_eq!(ffmpeg_time("time=N/A bitrate"), None);
    }
}
