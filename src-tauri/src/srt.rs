//! Re-times subtitles so they line up with a trimmed clip.

fn parse_time(s: &str) -> Option<i64> {
    let (hms, ms) = s.trim().split_once([',', '.'])?;
    let mut total = 0i64;
    for part in hms.split(':') {
        total = total * 60 + part.parse::<i64>().ok()?;
    }
    Some(total * 1000 + format!("{ms:0<3}").get(..3)?.parse::<i64>().ok()?)
}

fn format_time(ms: i64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02},{:03}", s / 3600, s / 60 % 60, s % 60, ms % 1000)
}

/// Keeps cues that overlap `start..end` (seconds) and shifts them to begin at zero.
pub fn trim(srt: &str, start: f64, end: f64) -> String {
    let (start, end) = ((start * 1000.0) as i64, (end * 1000.0) as i64);
    let text = srt.replace("\r\n", "\n");
    let mut out = String::new();
    let mut index = 1;
    for block in text.split("\n\n") {
        let Some((timing_at, timing)) =
            block.lines().enumerate().find(|(_, l)| l.contains("-->"))
        else {
            continue;
        };
        let Some((from, to)) = timing.split_once("-->") else { continue };
        let to = to.trim().split(' ').next().unwrap_or("");
        let (Some(from), Some(to)) = (parse_time(from), parse_time(to)) else { continue };
        if to <= start || from >= end {
            continue;
        }
        let body: Vec<&str> = block.lines().skip(timing_at + 1).collect();
        out.push_str(&format!(
            "{index}\n{} --> {}\n{}\n\n",
            format_time((from - start).max(0)),
            format_time(to.min(end) - start),
            body.join("\n")
        ));
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::trim;

    #[test]
    fn shifts_clips_and_renumbers() {
        let src = "1\n00:00:01,000 --> 00:00:03,000\nbefore\n\n2\n00:00:09,500 --> 00:00:11,000\nstraddles\n\n3\r\n00:00:12,000 --> 00:00:30,000\r\ntwo\r\nlines\r\n\r\n4\n00:01:00,000 --> 00:01:02,000\nafter\n";
        assert_eq!(
            trim(src, 10.0, 20.0),
            "1\n00:00:00,000 --> 00:00:01,000\nstraddles\n\n2\n00:00:02,000 --> 00:00:10,000\ntwo\nlines\n\n"
        );
    }
}
