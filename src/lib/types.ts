export type Platform = "youtube" | "twitch" | "instagram";
export type Mode = "both" | "audio" | "video";
export type AudioFormat = "wav" | "mp3";

export interface Resolution {
  tier: number;
  res: number;
  maxFps: number;
  h264: boolean;
}

export interface SubtitleTrack {
  code: string;
  name: string;
  auto: boolean;
}

export interface VideoInfo {
  url: string;
  id: string;
  platform: Platform;
  title: string;
  creator: string;
  duration: number | null;
  aspectRatio: number | null;
  shortForm: boolean;
  thumbnail: string | null;
  uploadDate: string;
  game: string;
  hasAudio: boolean;
  resolutions: Resolution[];
  subtitles: SubtitleTrack[];
  itemCount: number;
  chapters: { title: string; start: number; end: number }[];
}

export interface Settings {
  saveDir: string;
  /** A preset id, or "" to follow the detected format. */
  defaultPreset: string;
  filenameTemplate: string;
  thumbnailFormat: "jpg" | "png";
  editorReady: boolean;
  maxParallel: number;
  cookiesFile: string | null;
  minimizeToTray: boolean;
  animations: boolean;
  notify: boolean;
  catchLinks: boolean;
  updateDownloader: boolean;
}

export interface HistoryEntry {
  id: string;
  url: string;
  platform: Platform;
  title: string;
  summary: string;
  path: string;
  size: number;
  finishedAt: number;
  trim: Options["trim"];
}

export interface Playlist {
  title: string;
  entries: { url: string; title: string; duration: number | null }[];
}

/** What the person asks for. Fitted to each video by `buildTask`. */
export interface Options {
  mode: Mode;
  tier: number;
  fps: 30 | 60;
  audioFormat: AudioFormat;
  audioBitrate: number;
  trim: { start: number; end: number } | null;
  thumbnail: boolean;
  subtitles: boolean;
  /** Chosen track, or null for the first one the video has. */
  subtitleLang: string | null;
  /** Cut to 9:16, from 0 (left) to 1 (right). Null leaves the frame alone. */
  crop: number | null;
}

export interface DownloadTask {
  id: string;
  url: string;
  mode: Mode;
  res: number | null;
  fps: number;
  audioFormat: AudioFormat;
  audioBitrate: number;
  editorReady: boolean;
  trimStart: number | null;
  trimEnd: number | null;
  thumbnail: string | null;
  subtitleLang: string | null;
  saveDir: string;
  filenameTemplate: string;
  cookiesFile: string | null;
  title: string;
  creator: string;
  uploadDate: string;
  game: string;
  videoId: string;
  resolutionLabel: string;
  duration: number | null;
  crop: number | null;
}

export interface DownloadOutcome {
  path: string;
  size: number;
  warnings: string[];
}

export interface ProgressEvent {
  id: string;
  status: "downloading" | "processing";
  detail: string;
  percent: number | null;
  speed: number | null;
  eta: number | null;
}

export type QueueStatus = "queued" | "downloading" | "processing" | "done" | "error" | "cancelled";

export interface QueueItem {
  id: string;
  url: string;
  platform: Platform;
  /** Null until read, for links added in a batch. */
  info: VideoInfo | null;
  image: string | null;
  options: Options;
  settings: Settings;
  status: QueueStatus;
  detail: string;
  percent: number | null;
  speed: number | null;
  eta: number | null;
  error: string | null;
  outcome: DownloadOutcome | null;
}
