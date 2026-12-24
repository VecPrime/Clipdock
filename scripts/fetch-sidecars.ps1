# Downloads the four bundled tools into src-tauri/binaries under the names Tauri
# expects (<tool>-<target triple>.exe). Run from the project root: npm run sidecars
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$triple = 'x86_64-pc-windows-msvc'
$out = Join-Path $PSScriptRoot '..\src-tauri\binaries'
$tmp = Join-Path $env:TEMP ("clipdock-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force $out, $tmp | Out-Null

function Get-File($url, $name) {
    Write-Host "Downloading $name"
    $path = Join-Path $tmp $name
    Invoke-WebRequest -UseBasicParsing $url -OutFile $path
    return $path
}
# Get-FileHash and Expand-Archive fail to load when Windows PowerShell is started
# from PowerShell 7, so these two use .NET directly.
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Expand-Zip($path, $folder) {
    [IO.Compression.ZipFile]::ExtractToDirectory($path, $folder)
}
function Assert-Hash($path, $expected) {
    $sha = [Security.Cryptography.SHA256]::Create()
    $stream = [IO.File]::OpenRead($path)
    try { $actual = [BitConverter]::ToString($sha.ComputeHash($stream)) -replace '-', '' }
    finally { $stream.Dispose(); $sha.Dispose() }
    if ($actual -ne $expected) {
        throw "$path doesn't match its published checksum. Nothing was installed from it."
    }
}

try {
    $base = 'https://github.com/yt-dlp/yt-dlp/releases/latest/download'
    $ytdlp = Get-File "$base/yt-dlp.exe" 'yt-dlp.exe'
    $sums = Get-Content (Get-File "$base/SHA2-256SUMS" 'sums.txt')
    Assert-Hash $ytdlp ((($sums | Where-Object { $_ -match '\syt-dlp\.exe$' }) -split '\s+')[0])
    Copy-Item $ytdlp "$out\yt-dlp-$triple.exe" -Force

    $base = 'https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip'
    $deno = Get-File $base 'deno.zip'
    $sum = Get-Content -Raw (Get-File "$base.sha256sum" 'deno.txt')
    Assert-Hash $deno ([regex]::Match($sum, '[0-9A-Fa-f]{64}').Value)
    Expand-Zip $deno "$tmp\deno"
    Copy-Item "$tmp\deno\deno.exe" "$out\deno-$triple.exe" -Force

    # Pinned to the release Clipdock was tested with.
    $ff = Get-File 'https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip' 'ffmpeg.zip'
    Assert-Hash $ff 'b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd'
    Expand-Zip $ff "$tmp\ffmpeg"
    foreach ($tool in 'ffmpeg', 'ffprobe') {
        $exe = Get-ChildItem "$tmp\ffmpeg" -Recurse -Filter "$tool.exe" | Select-Object -First 1
        Copy-Item $exe.FullName "$out\$tool-$triple.exe" -Force
    }
    Write-Host "Done. Tools are in src-tauri\binaries"
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
