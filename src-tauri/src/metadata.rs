//! Reading a link: which site, which kind of video, which qualities.

use serde::Serialize;
use serde_json::Value;
use url::Url;

use crate::errors;
use crate::process::{self, Tool};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Youtube,
    Twitch,
    Instagram,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Platform::Youtube => "YouTube",
            Platform::Twitch => "Twitch",
            Platform::Instagram => "Instagram",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resolution {
    /// Named size: 2160, 1440, 1080...
    pub tier: u32,
    /// Real short side in pixels, which is what yt-dlp sorts on.
    pub res: u32,
    pub max_fps: u32,
    /// The site offers this size in H.264, so no conversion is needed.
    pub h264: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubtitleTrack {
    pub code: String,
    pub name: String,
    pub auto: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoInfo {
    pub url: String,
    pub id: String,
    pub platform: Platform,
    pub title: String,
    pub creator: String,
    pub duration: Option<f64>,
    pub aspect_ratio: Option<f64>,
    pub short_form: bool,
    pub thumbnail: Option<String>,
    pub upload_date: String,
    pub game: String,
    pub has_audio: bool,
    pub resolutions: Vec<Resolution>,
    pub subtitles: Vec<SubtitleTrack>,
    /// More than one when the link is a multi-part post. Only the first is used.
    pub item_count: u64,
    /// Empty unless the video is split into at least two.
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Chapter {
    pub title: String,
    pub start: f64,
    pub end: f64,
}

fn chapters(json: &Value) -> Vec<Chapter> {
    let found: Vec<Chapter> = json["chapters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            let (start, end) = (c["start_time"].as_f64()?, c["end_time"].as_f64()?);
            let title = text(c, &["title"]);
            (end - start >= 0.5).then(|| Chapter {
                title: if title.is_empty() { "Untitled chapter".into() } else { title },
                start,
                end,
            })
        })
        .collect();
    if found.len() > 1 { found } else { vec![] }
}

const NOT_SUPPORTED: &str = "Paste a link from YouTube, Twitch or Instagram.";

/// Accepts only video pages on the supported sites, so mistakes are explained
/// at once instead of after a slow network round trip.
pub fn check_url(input: &str) -> Result<(Url, Platform), String> {
    let input = input.trim();
    let full = if input.contains("://") { input.to_string() } else { format!("https://{input}") };
    let url = Url::parse(&full).map_err(|_| NOT_SUPPORTED.to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(NOT_SUPPORTED.into());
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let on = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    let parts: Vec<&str> = url.path_segments().map(|s| s.filter(|p| !p.is_empty()).collect()).unwrap_or_default();
    let first = parts.first().copied().unwrap_or("");

    if on("youtu.be") {
        return if first.is_empty() {
            Err("This YouTube link is incomplete. Copy it from the video's Share button.".into())
        } else {
            Ok((url, Platform::Youtube))
        };
    }
    if on("youtube.com") || on("youtube-nocookie.com") {
        let is_video = (first == "watch" && url.query_pairs().any(|(k, v)| k == "v" && !v.is_empty()))
            || (matches!(first, "shorts" | "live" | "embed" | "v" | "clip") && parts.len() > 1);
        return match (is_video, first) {
            (true, _) => Ok((url, Platform::Youtube)),
            (_, "playlist") => Err("This is a playlist. Paste the links of the videos you want instead.".into()),
            _ => Err("This YouTube page isn't a video. Open the video and copy its link.".into()),
        };
    }
    if on("twitch.tv") {
        let is_video = (host == "clips.twitch.tv" && !first.is_empty())
            || (first == "videos" && parts.len() > 1)
            || (parts.len() > 2 && matches!(parts[1], "clip" | "video" | "v"));
        return if is_video {
            Ok((url, Platform::Twitch))
        } else {
            Err("This Twitch page isn't a VOD or clip. Open one and copy its link.".into())
        };
    }
    if on("instagram.com") {
        let is_video = parts.len() > 1
            && parts.iter().any(|p| matches!(*p, "p" | "reel" | "reels" | "tv" | "stories" | "share"));
        return if is_video {
            Ok((url, Platform::Instagram))
        } else {
            Err("This Instagram page isn't a post or reel. Open one and copy its link.".into())
        };
    }
    Err(NOT_SUPPORTED.into())
}

/// Shorts, Reels and Twitch clips count as short-form by address. Anything else
/// has to be both vertical and at most three minutes, the Shorts limit.
pub fn is_short_form(url: &Url, platform: Platform, aspect: Option<f64>, duration: Option<f64>) -> bool {
    let path = url.path();
    let by_url = match platform {
        Platform::Youtube => path.starts_with("/shorts/"),
        Platform::Instagram => path.contains("/reel"),
        Platform::Twitch => url.host_str() == Some("clips.twitch.tv") || path.contains("/clip/"),
    };
    by_url || (aspect.is_some_and(|a| a < 0.9) && duration.map_or(true, |d| d <= 180.0))
}

/// Arguments every yt-dlp run needs.
pub fn base_args(cookies: Option<&str>) -> Result<Vec<String>, String> {
    let mut args = common_args(cookies)?;
    args.extend(["--no-playlist", "--playlist-items", "1"].map(String::from));
    Ok(args)
}

fn common_args(cookies: Option<&str>) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = [
        "--ignore-config",
        // Without this, titles outside the PC's own language arrive garbled.
        "--encoding", "utf-8",
        "--color", "never",
        "--socket-timeout", "20",
        "--js-runtimes",
    ]
    .map(String::from)
    .to_vec();
    // YouTube needs a JavaScript runtime to unlock its full list of formats.
    args.push(format!("deno:{}", process::tool_path(Tool::Deno)?.display()));
    if let Some(file) = cookies.filter(|c| !c.is_empty()) {
        if !std::path::Path::new(file).is_file() {
            return Err("The cookies file in Settings can't be found. Choose it again or remove it.".into());
        }
        args.extend(["--cookies".into(), file.into()]);
    }
    Ok(args)
}

#[derive(serde::Serialize)]
pub struct PlaylistEntry {
    pub url: String,
    pub title: String,
    pub duration: Option<f64>,
}

#[derive(serde::Serialize)]
pub struct Playlist {
    pub title: String,
    pub entries: Vec<PlaylistEntry>,
}

/// The most videos listed from one playlist.
const PLAYLIST_LIMIT: &str = "200";

pub fn is_playlist(url: &Url) -> bool {
    url.host_str().is_some_and(|h| h == "youtube.com" || h.ends_with(".youtube.com"))
        && url.path().trim_end_matches('/') == "/playlist"
        && url.query_pairs().any(|(k, v)| k == "list" && !v.is_empty())
}

pub async fn playlist(input: &str, cookies: Option<&str>) -> Result<Playlist, String> {
    let full = if input.contains("://") { input.trim().to_string() } else { format!("https://{}", input.trim()) };
    let url = Url::parse(&full).ok().filter(is_playlist).ok_or("Paste a YouTube playlist link.")?;
    let mut cmd = process::command(Tool::YtDlp)?;
    cmd.args(common_args(cookies)?)
        .args(["--flat-playlist", "--playlist-end", PLAYLIST_LIMIT, "--dump-single-json", "--no-warnings", "--"])
        .arg(url.as_str());
    let out = process::output(cmd, 120).await?;
    let json: Value = out
        .stdout
        .lines()
        .find(|l| l.starts_with('{'))
        .and_then(|l| serde_json::from_str(l).ok())
        .ok_or_else(|| errors::report(url.as_str(), &out.stderr))?;
    let entries = playlist_entries(&json);
    if entries.is_empty() {
        return Err("This playlist has no videos that can be downloaded.".into());
    }
    let title = text(&json, &["title"]);
    Ok(Playlist { title: if title.is_empty() { "Playlist".into() } else { title }, entries })
}

fn playlist_entries(json: &Value) -> Vec<PlaylistEntry> {
    let Some(list) = json["entries"].as_array() else { return vec![] };
    list.iter()
        .filter_map(|e| {
            let link = e["url"].as_str().or(e["webpage_url"].as_str())?;
            let (url, _) = check_url(link).ok()?;
            let title = text(e, &["title"]);
            // Removed and private videos stay in the list under these names.
            if matches!(title.as_str(), "[Private video]" | "[Deleted video]") {
                return None;
            }
            Some(PlaylistEntry {
                url: url.to_string(),
                title: if title.is_empty() { url.to_string() } else { title },
                duration: e["duration"].as_f64(),
            })
        })
        .collect()
}

pub async fn fetch(input: &str, cookies: Option<&str>) -> Result<VideoInfo, String> {
    let (url, platform) = check_url(input)?;
    errors::forget(url.as_str());
    let mut cmd = process::command(Tool::YtDlp)?;
    cmd.args(base_args(cookies)?)
        .args(["--dump-json", "--no-warnings", "--"])
        .arg(url.as_str());
    let out = process::output(cmd, 90).await?;
    let json: Value = out
        .stdout
        .lines()
        .find(|l| l.starts_with('{'))
        .and_then(|l| serde_json::from_str(l).ok())
        .ok_or_else(|| {
            if out.success { "There's no video at this link.".to_string() } else { errors::report(url.as_str(), &out.stderr) }
        })?;
    parse(&json, &url, platform)
}

fn text(v: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|k| v[*k].as_str().map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("")
        .to_string()
}

fn tier_of(short: u32, long: u32) -> u32 {
    // Judge widescreen films by width: 1920x800 is sold as 1080p.
    let size = short.max(long * 9 / 16);
    [4320, 2160, 1440, 1080, 720, 480, 360, 240, 144]
        .into_iter()
        .find(|t| f64::from(size) >= f64::from(*t) * 0.9)
        .unwrap_or(size)
}

fn resolutions(json: &Value) -> Vec<Resolution> {
    let mut found: Vec<Resolution> = Vec::new();
    let single = [json.clone()];
    let formats = json["formats"].as_array().map(Vec::as_slice).unwrap_or(&single);
    for f in formats {
        let id = f["format_id"].as_str().unwrap_or("");
        let codec = f["vcodec"].as_str().unwrap_or("");
        // Skip audio, storyboards, and Twitch's cropped portrait copies of clips.
        if codec == "none" || f["protocol"].as_str() == Some("mhtml") || id.starts_with("portrait") {
            continue;
        }
        let side = |k: &str| f[k].as_f64().unwrap_or(0.0) as u32;
        let (w, h) = (side("width"), side("height"));
        let (short, long) = match (w, h) {
            (0, 0) => continue,
            (0, s) | (s, 0) => (s, s),
            _ => (w.min(h), w.max(h)),
        };
        let tier = tier_of(short, long);
        let fps = f["fps"].as_f64().unwrap_or(0.0).round() as u32;
        let h264 = codec.is_empty() || codec.starts_with("avc") || codec.starts_with("h264");
        match found.iter_mut().find(|r| r.tier == tier) {
            Some(r) => {
                r.res = r.res.max(short);
                r.max_fps = r.max_fps.max(fps);
                r.h264 |= h264;
            }
            None => found.push(Resolution { tier, res: short, max_fps: fps, h264 }),
        }
    }
    found.sort_by(|a, b| b.tier.cmp(&a.tier));
    found
}

fn subtitles(json: &Value) -> Vec<SubtitleTrack> {
    let tracks = |key: &str, auto: bool| -> Vec<SubtitleTrack> {
        let Some(map) = json[key].as_object() else { return vec![] };
        map.iter()
            .filter(|(code, _)| !matches!(code.as_str(), "live_chat" | "rechat"))
            // Every auto caption is also offered machine-translated into about a
            // hundred languages. Keep the spoken language and English.
            .filter(|(code, _)| !auto || code.ends_with("-orig") || code.as_str() == "en")
            .map(|(code, list)| SubtitleTrack {
                code: code.clone(),
                name: list[0]["name"].as_str().unwrap_or(code).to_string(),
                auto,
            })
            .collect()
    };
    let mut all = tracks("subtitles", false);
    all.sort_by_key(|t| (!t.code.starts_with("en"), t.name.clone()));
    let auto = tracks("automatic_captions", true);
    let has_original = |code: &str| auto.iter().any(|t| t.code == format!("{code}-orig"));
    all.extend(auto.iter().filter(|t| !has_original(&t.code)).cloned());
    all
}

fn parse(json: &Value, url: &Url, platform: Platform) -> Result<VideoInfo, String> {
    match json["live_status"].as_str() {
        Some("is_live") => {
            return Err("This is live right now. Come back when the stream has ended.".into())
        }
        Some("is_upcoming") => {
            return Err("This video hasn't started yet. Try again after it airs.".into())
        }
        _ => {}
    }
    let duration = json["duration"].as_f64().filter(|d| *d > 0.0);
    let aspect = json["aspect_ratio"].as_f64().or_else(|| {
        let (w, h) = (json["width"].as_f64()?, json["height"].as_f64()?);
        (h > 0.0).then_some(w / h)
    });

    let mut title = text(json, &["title", "fulltitle"]);
    if platform == Platform::Instagram {
        // Instagram has no titles, so yt-dlp says "Video by name". The first
        // line of the caption is far easier to recognise.
        let caption = json["description"].as_str().unwrap_or("");
        if let Some(line) = caption.lines().map(str::trim).find(|l| !l.is_empty()) {
            title = line.chars().take(90).collect();
        }
    }
    let mut game = json["game"].as_str().or(json["categories"][0].as_str()).unwrap_or("");
    if platform == Platform::Twitch && game.is_empty() {
        game = json["chapters"][0]["title"].as_str().unwrap_or("");
    }
    if platform != Platform::Twitch {
        game = "";
    }
    let raw_date = text(json, &["upload_date", "release_date"]);
    let upload_date = if raw_date.len() == 8 && raw_date.is_ascii() {
        format!("{}-{}-{}", &raw_date[..4], &raw_date[4..6], &raw_date[6..])
    } else {
        String::new()
    };
    let has_audio = json["formats"].as_array().map_or(true, |fs| {
        fs.iter().any(|f| f["acodec"].as_str() != Some("none"))
    });

    Ok(VideoInfo {
        url: url.to_string(),
        id: text(json, &["id"]),
        platform,
        title: if title.is_empty() { "Untitled video".into() } else { title },
        creator: text(json, &["channel", "uploader", "creator", "uploader_id"]),
        duration,
        aspect_ratio: aspect,
        short_form: is_short_form(url, platform, aspect, duration),
        thumbnail: json["thumbnail"].as_str().map(String::from),
        upload_date,
        game: game.to_string(),
        has_audio,
        resolutions: resolutions(json),
        subtitles: subtitles(json),
        chapters: chapters(json),
        item_count: json["playlist_count"].as_u64().or(json["n_entries"].as_u64()).unwrap_or(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lists_only_playable_playlist_entries() {
        let found = playlist_entries(&json!({ "entries": [
            { "url": "https://www.youtube.com/watch?v=a", "title": "One", "duration": 5 },
            { "url": "https://www.youtube.com/watch?v=b", "title": "[Private video]" },
            { "url": "https://example.com/x", "title": "Elsewhere" },
        ]}));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "One");
        assert!(is_playlist(&Url::parse("https://www.youtube.com/playlist?list=PL1").unwrap()));
        assert!(!is_playlist(&Url::parse("https://www.youtube.com/watch?v=a&list=PL1").unwrap()));
    }

    #[test]
    fn reads_chapters_when_there_are_several() {
        let many = json!({ "chapters": [
            { "title": "Just Chatting", "start_time": 0, "end_time": 60 },
            { "title": "Outer Wilds", "start_time": 60, "end_time": 90 },
        ]});
        assert_eq!(chapters(&many).len(), 2);
        assert!(chapters(&json!({ "chapters": [{ "start_time": 0, "end_time": 9 }] })).is_empty());
    }

    #[test]
    fn recognises_video_links() {
        for (link, platform) in [
            ("https://www.youtube.com/watch?v=abc", Platform::Youtube),
            ("youtu.be/abc?t=4", Platform::Youtube),
            ("https://m.youtube.com/shorts/abc", Platform::Youtube),
            ("https://music.youtube.com/watch?v=abc", Platform::Youtube),
            ("https://www.twitch.tv/videos/123", Platform::Twitch),
            ("https://clips.twitch.tv/Funny", Platform::Twitch),
            ("https://www.twitch.tv/someone/clip/Funny", Platform::Twitch),
            ("https://www.instagram.com/reel/xyz/", Platform::Instagram),
            ("https://www.instagram.com/someone/p/xyz/", Platform::Instagram),
        ] {
            assert_eq!(check_url(link).map(|r| r.1), Ok(platform), "{link}");
        }
    }

    #[test]
    fn rejects_everything_else() {
        for link in [
            "", "hello", "--exec=calc", "file:///C:/x", "https://youtube.com.evil.test/watch?v=a",
            "https://notyoutube.com/watch?v=a", "https://www.youtube.com/@channel",
            "https://www.youtube.com/playlist?list=x", "https://www.twitch.tv/someone",
            "https://www.instagram.com/someone/", "https://vimeo.com/1",
        ] {
            assert!(check_url(link).is_err(), "{link}");
        }
    }

    #[test]
    fn classifies_form() {
        let is = |link: &str, aspect, duration| {
            let (u, p) = check_url(link).unwrap();
            is_short_form(&u, p, aspect, duration)
        };
        assert!(is("https://www.youtube.com/shorts/a", None, None));
        assert!(is("https://www.instagram.com/reel/a", None, None));
        assert!(is("https://clips.twitch.tv/a", Some(1.78), Some(30.0)));
        assert!(is("https://youtu.be/a", Some(0.56), Some(45.0)));
        assert!(!is("https://youtu.be/a", Some(0.56), Some(1200.0)));
        assert!(!is("https://youtu.be/a", Some(1.78), Some(45.0)));
    }

    #[test]
    fn groups_formats_into_named_sizes() {
        let j = json!({"formats": [
            {"format_id": "sb0", "vcodec": "none", "protocol": "mhtml", "width": 48, "height": 27},
            {"format_id": "140", "vcodec": "none", "acodec": "mp4a"},
            {"format_id": "136", "vcodec": "avc1", "width": 1280, "height": 720, "fps": 30},
            {"format_id": "299", "vcodec": "avc1", "width": 1920, "height": 800, "fps": 59.94},
            {"format_id": "315", "vcodec": "vp9", "width": 3840, "height": 1600, "fps": 60},
            {"format_id": "portrait-1080", "vcodec": "avc1", "height": 1080},
        ]});
        let r: Vec<_> = resolutions(&j).iter().map(|r| (r.tier, r.res, r.max_fps, r.h264)).collect();
        assert_eq!(r, [(2160, 1600, 60, false), (1080, 800, 60, true), (720, 720, 30, true)]);
    }

    #[test]
    fn drops_translated_captions() {
        let j = json!({
            "subtitles": {"de": [{"name": "German"}], "live_chat": [{}]},
            "automatic_captions": {"en-orig": [{"name": "English (Original)"}], "en": [{"name": "English"}], "fr": [{"name": "French"}]}
        });
        let codes: Vec<_> = subtitles(&j).into_iter().map(|t| t.code).collect();
        assert_eq!(codes, ["de", "en-orig"]);
    }
}
