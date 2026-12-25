<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="112" alt="Clipdock icon">

# Clipdock

**Save YouTube, Twitch and Instagram videos as files your editor opens first time.**

[![Latest version](https://img.shields.io/github/v/release/VecPrime/Clipdock?style=flat-square&label=version&color=5b7cfa)](https://github.com/VecPrime/Clipdock/releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/VecPrime/Clipdock/build.yml?style=flat-square)](https://github.com/VecPrime/Clipdock/actions/workflows/build.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-5b7cfa?style=flat-square)

[**Download for Windows**](https://github.com/VecPrime/Clipdock/releases/latest) &nbsp;&nbsp; [Website](https://vecprime.github.io/Clipdock/) &nbsp;&nbsp; [Build it yourself](docs/DEVELOPMENT.md)

<br>

<img src="docs/main.png" width="860" alt="Clipdock downloading one chapter of a Twitch video">

</div>

## What it does

- **Reads the link for you.** Paste it and Clipdock spots the site, shows a preview and suggests settings for long or short videos.
- **Makes editor-ready files.** You get H.264 and AAC in an MP4, or WAV and MP3 for sound, ready for Premiere Pro and CapCut.
- **Cuts clips to the frame.** Set in and out points and download 25 seconds of a six-hour VOD instead of all of it.
- **Splits picture and sound.** Save both, only the audio, or silent B-roll.
- **Takes a whole list.** Paste several links at once and watch the speed and time left for each.
- **Saves the extras.** Add the thumbnail, subtitles that match your clip, and file names built your way.
- **Updates itself.** New versions download in the background and install when you restart.
- **Stays out of the way.** Minimize it to the tray while it works, and it asks before closing.
- **Catches links you copy.** It offers to add them, and only looks at web addresses. Turn this off in Settings.
- **Tells you when it's done.** A Windows notification appears if you're in another app.
- **Remembers your downloads.** Search the history, or drag a finished file straight into your editor.
- **Handles playlists.** Pick which videos to grab from a YouTube playlist.
- **Makes vertical cuts.** Crop widescreen video to 9:16 for Shorts and Reels.
- **Cuts by chapter.** Pick a chapter and the in and out points are set for you.
- **Makes problems easy to report.** Failed downloads have a Copy error details button.
- **Keeps its downloader fresh.** It updates in the background, so site changes get fixed sooner.

<div align="center">
<br>
<img src="docs/short-form.png" width="700" alt="Clipdock with a vertical YouTube short loaded and the Short-Form preset suggested">
</div>

## Install

1. Download the `setup.exe` file from the [latest release](https://github.com/VecPrime/Clipdock/releases/latest).
2. Open it. Everything Clipdock needs is included.
3. If Windows shows "Windows protected your PC", choose **More info**, then **Run anyway**. It appears because the installer doesn't have a paid signing certificate.

## If something doesn't work

| What you see | What to do |
| --- | --- |
| A site stopped working | Open **Settings** and choose **Update** beside the downloader. Sites change often, and this is usually the fix. |
| A post needs a sign-in | Export a `cookies.txt` file from your browser and choose it in **Settings**. Treat it like a password. |
| 1440p or 4K takes a long time | YouTube doesn't offer those sizes in H.264, so Clipdock converts them. Choose 1080p, or turn off **Editor-ready files**. |
| 60 fps is greyed out | The video was made at a lower frame rate. |

Still stuck? [Open an issue](https://github.com/VecPrime/Clipdock/issues) with the link and the message you see.

## Built with

[Tauri](https://tauri.app), [Rust](https://www.rust-lang.org) and [React](https://react.dev), on top of [yt-dlp](https://github.com/yt-dlp/yt-dlp), [FFmpeg](https://ffmpeg.org) and [Deno](https://deno.com). FFmpeg is included under the GPL. The [development guide](docs/DEVELOPMENT.md) covers building, releasing and how the code is laid out.

Clipdock isn't connected to YouTube, Twitch or Instagram. Download only what you own or have permission to use.
