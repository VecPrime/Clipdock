import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DownloadOutcome, DownloadTask, ProgressEvent, Settings, VideoInfo } from "./types";

/** Matches `CANCELLED` in src-tauri/src/process.rs. */
export const CANCELLED = "__cancelled__";

export const api = {
  fetchMetadata: (url: string) => invoke<VideoInfo>("fetch_metadata", { url }),
  fetchThumbnail: (url: string) => invoke<string>("fetch_thumbnail", { url }),
  startDownload: (task: DownloadTask) => invoke<DownloadOutcome>("start_download", { task }),
  cancelDownload: (id: string) => invoke<void>("cancel_download", { id }),
  loadSettings: () => invoke<Settings>("load_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  pickFolder: (current: string) => invoke<string | null>("pick_folder", { current }),
  pickCookiesFile: () => invoke<string | null>("pick_cookies_file"),
  revealFile: (path: string) => invoke<void>("reveal_file", { path }),
  downloaderVersion: () => invoke<string>("downloader_version"),
  updateDownloader: () => invoke<string>("update_downloader"),
  appVersion: () => invoke<string>("app_version"),
  prepareAppUpdate: () => invoke<string | null>("prepare_app_update"),
  installAppUpdate: () => invoke<void>("install_app_update"),
  hideToTray: () => invoke<void>("hide_to_tray"),
  quitApp: () => invoke<void>("quit_app"),
  onProgress: (cb: (e: ProgressEvent) => void) =>
    listen<ProgressEvent>("download-progress", (e) => cb(e.payload)),
};
