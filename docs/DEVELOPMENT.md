# Developing Clipdock

Tauri v2 and Rust behind a React, TypeScript and Tailwind CSS v4 interface.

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

## Release an update

From an up-to-date `main` with nothing uncommitted:

```powershell
npm version minor          # 1.1.0 becomes 1.2.0; use patch for small fixes
git push --follow-tags
```

GitHub builds, signs and publishes the installer. Installed copies check at launch and every four hours, download the new version in the background, and show **Restart to update**.

This needs two things:

- the repository is public, so installed copies can reach the release
- the update signing key is saved as a repository secret named `TAURI_SIGNING_PRIVATE_KEY`

Keep a private backup of that key and never commit it. If it's lost, installed copies can't be updated and everyone has to reinstall by hand. If it leaks, someone else could sign a fake update.

To build a test installer without releasing, run the workflow by hand from the Actions tab.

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
      ├─ updates.rs                updating the app itself
      ├─ naming.rs, srt.rs, settings.rs, errors.rs
```

## Choices worth knowing

- **Deno is bundled as a fourth tool.** yt-dlp needs a JavaScript runtime for full YouTube support.
- **The interface has no shell permission.** Tools are started only by Rust, with arguments built there, so `capabilities/default.json` grants just events and window controls. `tauri-plugin-shell` isn't used because its kill stops only the first process, and yt-dlp starts several. `process.rs` uses a Windows Job Object to stop them all.
- **H.264 first.** YouTube offers H.264 only up to 1080p. Larger sizes are downloaded as VP9 or AV1 and converted, which is slow for long videos. Turn off "Editor-ready files" in Settings to skip that.
- **Clips are re-encoded** so the cut lands on the exact frame.
- **60 fps means up to 60.** Frames are never invented for a 30 fps source.
- Settings are stored in `%APPDATA%\app.clipdock.desktop\settings.json`.
