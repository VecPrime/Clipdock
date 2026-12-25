//! Turns yt-dlp's output into one sentence that says what to do next, and keeps
//! the original output in memory for "Copy error details".

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// The last failure for each link, until it is tried again.
static LOGS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);

pub fn report(url: &str, log: &str) -> String {
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines[lines.len().saturating_sub(40)..].join("\n");
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    if let Ok(mut logs) = LOGS.lock() {
        logs.insert(url.to_string(), scrub(&tail, &home));
    }
    friendly(log)
}

pub fn forget(url: &str) {
    if let Ok(mut logs) = LOGS.lock() {
        logs.remove(url);
    }
}

pub fn details(url: &str) -> Option<String> {
    LOGS.lock().ok()?.get(url).cloned()
}

/// Takes out what shouldn't be pasted to someone else: the account folder's
/// name, and the signed tokens that media addresses carry.
fn scrub(log: &str, home: &str) -> String {
    let log = if home.len() > 3 { log.replace(home, "~") } else { log.to_string() };
    let mut out = String::with_capacity(log.len());
    for piece in log.split_inclusive(char::is_whitespace) {
        match piece.find("://").and_then(|at| piece[at..].find('?').map(|q| at + q)) {
            Some(query) => {
                out.push_str(&piece[..query]);
                out.push_str("?...");
                out.extend(piece.chars().last().filter(|c| c.is_whitespace()));
            }
            None => out.push_str(piece),
        }
    }
    out
}

pub fn friendly(log: &str) -> String {
    let l = log.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| l.contains(n));
    let msg = if has(&["not a bot", "confirm you’re not", "confirm you're not"]) {
        "YouTube is asking for a sign-in from this connection. Wait a while, or add a cookies.txt file in Settings."
    } else if has(&["confirm your age", "age-restricted", "inappropriate for some users"]) {
        "This video is age-restricted. Add a cookies.txt file in Settings to download it with your account."
    } else if has(&["members-only", "join this channel", "subscriber-only", "subscribers only", "only available to subscribers"]) {
        "This video is for members or subscribers only."
    } else if has(&["private video", "video is private", "account is private", "this post is private"]) {
        "This video is private, so it can't be downloaded."
    } else if has(&["login required", "log in", "rate-limit reached", "empty media response", "sign in", "login page", "--cookies"]) {
        "This post needs a sign-in to view. Add a cookies.txt file in Settings, then try again."
    } else if has(&["drm protected", "drm-protected"]) {
        "This video is copy-protected, so it can't be downloaded."
    } else if has(&["not available in your country", "geo restrict", "geo-restrict", "blocked it in your country"]) {
        "This video isn't available in your country."
    } else if has(&["premieres in", "live event will begin", "will begin in"]) {
        "This video hasn't started yet. Try again after it airs."
    } else if has(&["there is no video in this post", "no video formats found", "no video could be found"]) {
        "There's no video at this link."
    } else if has(&["requested format is not available"]) {
        "That format isn't available for this video. Choose a different resolution or output."
    } else if has(&["no space left", "not enough space", "errno 28"]) {
        "The drive is full. Free up space or choose another folder."
    } else if has(&["permission denied", "access is denied", "errno 13"]) {
        "Clipdock can't write to that folder. Choose another one."
    } else if has(&["getaddrinfo", "failed to resolve", "name resolution", "network is unreachable", "timed out", "connection refused", "connection reset", "connection aborted", "unable to connect"]) {
        "The site couldn't be reached. Check your connection and try again."
    } else if has(&["http error 429", "too many requests"]) {
        "The site is limiting requests right now. Wait a few minutes and try again."
    } else if has(&["video unavailable", "has been removed", "does not exist", "http error 404", "no longer available", "video is unavailable", "clip not found", "account associated with this video has been terminated"]) {
        "This video is unavailable. It may have been deleted, or the link may be wrong."
    } else if has(&["ffmpeg exited with code"]) {
        "The clip couldn't be cut from this video. Try different in and out points, or download it whole."
    } else if has(&["http error 403"]) {
        "The site refused the download. Update the downloader in Settings and try again."
    } else if has(&["unsupported url", "is not a valid url"]) {
        "This link doesn't point to a video. Copy the link from the video's own page."
    } else {
        let raw = log
            .lines()
            .rev()
            .find_map(|line| line.trim().strip_prefix("ERROR:"))
            .map(|line| line.split("; please report").next().unwrap_or(line).trim())
            .map(|line| line.chars().take(220).collect::<String>());
        return match raw {
            Some(r) if !r.is_empty() => {
                format!("{}. If this keeps happening, update the downloader in Settings.", r.trim_end_matches('.'))
            }
            _ => "The download failed. Update the downloader in Settings and try again.".into(),
        };
    };
    msg.to_string()
}

#[cfg(test)]
mod tests {
    use super::{friendly, scrub};

    #[test]
    fn hides_private_details() {
        let out = scrub("C:\\Users\\sam\\x.txt https://a.example/v.ts?token=abc\nnext", "C:\\Users\\sam");
        assert_eq!(out, "~\\x.txt https://a.example/v.ts?...\nnext");
    }

    #[test]
    fn maps_common_failures() {
        for (log, expect) in [
            ("ERROR: [youtube] abc: Private video. Sign in if you've been granted access", "private"),
            ("ERROR: [youtube] abc: Sign in to confirm you’re not a bot. Use --cookies", "connection"),
            ("ERROR: [youtube] abc: Sign in to confirm your age.", "age-restricted"),
            ("ERROR: [youtube] abc: Video unavailable", "unavailable"),
            ("ERROR: [Instagram] X: Requested content is not available, rate-limit reached or login required", "sign-in"),
            ("ERROR: [youtube] abc: Requested format is not available. Use --list-formats", "format"),
            ("ERROR: Unable to download webpage: <urlopen error [Errno 11001] getaddrinfo failed>", "reached"),
        ] {
            assert!(friendly(log).contains(expect), "{log} -> {}", friendly(log));
        }
    }

    #[test]
    fn unknown_errors_keep_the_reason() {
        assert!(friendly("WARNING: x\nERROR: Something odd; please report this").starts_with("Something odd"));
    }
}
