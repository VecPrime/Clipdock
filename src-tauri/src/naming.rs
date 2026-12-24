//! Filename templates and safe, non-clashing output paths.

use std::path::{Path, PathBuf};

pub struct NameParts<'a> {
    pub platform: &'a str,
    pub title: &'a str,
    pub channel: &'a str,
    pub date: &'a str,
    pub game: &'a str,
    pub resolution: &'a str,
    pub id: &'a str,
}

const MAX_CHARS: usize = 140;

fn clean(value: &str) -> String {
    let replaced: String = value
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Drops separators left doubled or dangling by an empty token.
fn tidy(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        let repeated = matches!(c, '_' | '-' | ' ') && out.ends_with(c);
        if !repeated {
            out.push(c);
        }
    }
    out.trim_matches(|c| matches!(c, '_' | '-' | ' ' | '.')).to_string()
}

pub fn render(template: &str, p: &NameParts) -> String {
    let mut name = String::new();
    let mut rest = template;
    // One pass, so a title that happens to contain "{date}" is left alone.
    while let Some(open) = rest.find('{') {
        name.push_str(&clean_literal(&rest[..open]));
        let Some(len) = rest[open..].find('}') else {
            rest = &rest[open + 1..];
            continue;
        };
        let value = match &rest[open + 1..open + len] {
            "platform" => p.platform,
            "title" => p.title,
            "channel" | "streamer" | "creator" => p.channel,
            "date" => p.date,
            "game" => p.game,
            "resolution" => p.resolution,
            "id" => p.id,
            _ => "",
        };
        name.push_str(&clean(value));
        rest = &rest[open + len + 1..];
    }
    name.push_str(&clean_literal(rest));

    let mut name: String = tidy(&name).chars().take(MAX_CHARS).collect();
    name = name.trim_end_matches([' ', '.']).to_string();
    if name.is_empty() {
        name = "video".into();
    }
    // Windows reserves these names whatever the extension.
    let stem = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered = stem.len() == 4
        && (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.ends_with(|c: char| c.is_ascii_digit());
    if numbered || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        name.insert(0, '_');
    }
    name
}

/// Like `clean`, but keeps the spaces the user typed between tokens.
fn clean_literal(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '}') && !c.is_control())
        .collect()
}

/// `name.ext`, or `name (2).ext` and so on if any of `exts` is already taken.
/// Checking all of them keeps a video and its subtitles under one name.
pub fn free_stem(dir: &Path, name: &str, exts: &[&str]) -> String {
    let taken = |stem: &str| exts.iter().any(|e| with_ext(dir, stem, e).exists());
    if !taken(name) {
        return name.to_string();
    }
    (2..)
        .map(|n| format!("{name} ({n})"))
        .find(|stem| !taken(stem))
        .unwrap_or_else(|| name.to_string())
}

pub fn with_ext(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    dir.join(format!("{stem}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts<'a>(title: &'a str, game: &'a str) -> NameParts<'a> {
        NameParts { platform: "Twitch", title, channel: "Riot Games", date: "2026-12-24", game, resolution: "1080p", id: "x1" }
    }

    #[test]
    fn fills_and_sanitizes() {
        let p = parts("GRAND final: 1/2? \u{1F3C6}", "League");
        assert_eq!(render("{platform}_{title}_{date}", &p), "Twitch_GRAND final 1 2 \u{1F3C6}_2026-12-24");
        assert_eq!(render("{channel} - {game} - {resolution}", &p), "Riot Games - League - 1080p");
    }

    #[test]
    fn empty_tokens_leave_no_gaps() {
        assert_eq!(render("{platform}_{game}_{title}", &parts("A", "")), "Twitch_A");
        assert_eq!(render("{nope}", &parts("A", "")), "video");
    }

    #[test]
    fn cannot_escape_the_folder() {
        assert_eq!(render("../../{title}", &parts("..\\..\\x", "")), ".. .. x".trim_start_matches(['.', ' ']));
        assert_eq!(render("CON", &parts("", "")), "_CON");
        assert_eq!(render("{title}", &parts("literal {date}", "")), "literal {date}");
    }

    #[test]
    fn limits_length() {
        let long = "あ".repeat(400);
        assert_eq!(render("{title}", &parts(&long, "")).chars().count(), MAX_CHARS);
    }
}
