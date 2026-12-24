# Clipdock

Editor-ready downloads from YouTube, Twitch and Instagram. Tauri v2, Rust, React, TypeScript, Tailwind CSS v4.

## Build it on Windows

You need [Node.js 20.19+](https://nodejs.org), [Rust](https://rustup.rs) and the **Desktop development with C++** workload from the Visual Studio Build Tools.

```powershell
npm install
npm run sidecars        # downloads yt-dlp, FFmpeg, FFprobe and Deno into src-tauri\binaries
npm run tauri dev       # run it with live reload
npm run tauri build     # make the release build
```

The build produces:

- `src-tauri\target\release\bundle\nsis\Clipdock_1.0.0_x64-setup.exe`, the installer to share
- `src-tauri\target\release\clipdock.exe`, the app itself, which needs the four tools beside it

Run the backend tests with `cargo test` inside `src-tauri`.

## Release from GitHub

`.github/workflows/build.yml` builds the installer on a Windows machine. Run it by hand from the Actions tab, or push a version tag to also publish a release:

```powershell
git tag v1.0.0
git push origin v1.0.0
```

## Layout

```
clipdock/
├─ index.html, package.json, vite.config.ts, tsconfig.json
├─ scripts/fetch-sidecars.ps1     downloads and checks the bundled tools
├─ src/                           interface
│  ├─ App.tsx                     link input, detection, preview, page layout
│  ├─ index.css                   glass surfaces, platform accents
│  ├─ hooks/useQueue.ts           scheduling, progress, cancel, retry
│  ├─ lib/
│  │  ├─ api.ts                   every call into Rust
│  │  ├─ links.ts                 platform detection, reading a pasted list
│  │  ├─ options.ts               presets, choosing a resolution, filename preview
│  │  ├─ format.ts, types.ts
│  └─ components/                 PlatformSwitcher, PreviewCard, TrimBar, OptionsPanel,
│                                 QueuePanel, SettingsSheet, TitleBar, Backdrop, controls
└─ src-tauri/
   ├─ tauri.conf.json             window, security policy, bundle.externalBin
   ├─ capabilities/default.json   what the interface may do
   ├─ binaries/                   sidecars, named by target triple
   └─ src/
      ├─ lib.rs                   the #[tauri::command] functions
      ├─ metadata.rs              link checks, yt-dlp --dump-json, format detection
      ├─ download.rs              yt-dlp arguments, progress events, FFmpeg conversion
      ├─ process.rs               starting tools, streaming output, cancelling
      ├─ naming.rs, srt.rs, settings.rs, errors.rs
```

## Choices worth knowing

- **Deno is bundled as a fourth tool.** yt-dlp needs a JavaScript runtime for full YouTube support.
- **The interface has no shell permission.** Tools are started only by Rust, with arguments built there, so `capabilities/default.json` grants just events and window controls. `tauri-plugin-shell` isn't used because its kill stops only the first process, and yt-dlp starts several. `process.rs` uses a Windows Job Object to stop them all.
- **H.264 first.** YouTube offers H.264 only up to 1080p. Larger sizes are downloaded as VP9 or AV1 and converted, which is slow for long videos. Turn off "Editor-ready files" in Settings to skip that.
- **Clips are re-encoded** so the cut lands on the exact frame.
- **60 fps means up to 60.** Frames are never invented for a 30 fps source.
- Settings are stored in `%APPDATA%\app.clipdock.desktop\settings.json`.

## When a site stops working

Sites change often. Open Settings and choose **Update** beside the downloader. That updates yt-dlp without rebuilding the app.

Some Instagram posts and age-restricted videos need a sign-in. Export a `cookies.txt` file from your browser and choose it in Settings. Treat that file like a password.

Download only what you own or have permission to use. FFmpeg is included under the GPL, so keep its licence terms in mind if you distribute the installer.
