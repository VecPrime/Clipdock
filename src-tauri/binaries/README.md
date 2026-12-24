`npm run sidecars` fills this folder:

    yt-dlp-x86_64-pc-windows-msvc.exe
    ffmpeg-x86_64-pc-windows-msvc.exe
    ffprobe-x86_64-pc-windows-msvc.exe
    deno-x86_64-pc-windows-msvc.exe

Tauri strips the `-x86_64-pc-windows-msvc` part when it bundles them.
