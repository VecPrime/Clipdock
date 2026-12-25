import { tierLabel } from "./format";
import { PLATFORM_NAMES } from "./links";
import type { DownloadTask, Options, QueueItem, Resolution, VideoInfo } from "./types";

export const DEFAULT_OPTIONS: Options = {
  mode: "both",
  tier: 1080,
  fps: 60,
  audioFormat: "wav",
  audioBitrate: 320,
  trim: null,
  thumbnail: false,
  subtitles: false,
  subtitleLang: null,
  crop: null,
};

export interface Preset {
  id: string;
  name: string;
  apply: Partial<Options>;
}

/** 60 means "up to 60": a 30 fps source stays at 30. Short clips keep full size. */
export const PRESETS: Preset[] = [
  { id: "short", name: "Short-Form 60fps (MP4)", apply: { mode: "both", tier: 2160, fps: 60 } },
  { id: "long", name: "Long-Form 1080p (MP4)", apply: { mode: "both", tier: 1080, fps: 60 } },
  { id: "wav", name: "Audio Only (WAV)", apply: { mode: "audio", audioFormat: "wav" } },
  { id: "broll", name: "B-Roll Mute (Video Only)", apply: { mode: "video", tier: 2160, fps: 60 } },
];

export const presetById = (id: string) => PRESETS.find((p) => p.id === id);

export function matchesPreset(options: Options, preset: Preset): boolean {
  return Object.entries(preset.apply).every(([k, v]) => options[k as keyof Options] === v);
}

export const recommendedPreset = (info: VideoInfo) => (info.shortForm ? "short" : "long");

/** Standard sizes always show, so the control doesn't jump between videos. */
export const STANDARD_TIERS = [2160, 1080, 720, 480];

/** Largest size at or under the request, else the smallest there is. */
export function fitResolution(info: VideoInfo, tier: number): Resolution | null {
  const sorted = [...info.resolutions].sort((a, b) => b.tier - a.tier);
  return sorted.find((r) => r.tier <= tier) ?? sorted.at(-1) ?? null;
}

export function pickSubtitle(info: VideoInfo, options: Options): string | null {
  if (!options.subtitles) return null;
  const chosen = info.subtitles.find((s) => s.code === options.subtitleLang);
  return (chosen ?? info.subtitles[0])?.code ?? null;
}

export function buildTask(item: QueueItem, info: VideoInfo): DownloadTask {
  const { options, settings } = item;
  const resolution = fitResolution(info, options.tier);
  return {
    id: item.id,
    url: info.url,
    mode: options.mode,
    res: resolution?.res ?? null,
    fps: options.fps,
    audioFormat: options.audioFormat,
    audioBitrate: options.audioBitrate,
    editorReady: settings.editorReady,
    trimStart: options.trim?.start ?? null,
    trimEnd: options.trim?.end ?? null,
    thumbnail: options.thumbnail ? settings.thumbnailFormat : null,
    subtitleLang: pickSubtitle(info, options),
    saveDir: settings.saveDir,
    filenameTemplate: settings.filenameTemplate,
    cookiesFile: settings.cookiesFile,
    title: info.title,
    creator: info.creator,
    uploadDate: info.uploadDate,
    game: info.game,
    videoId: info.id,
    resolutionLabel: resolution ? tierLabel(resolution.tier) : "",
    duration: info.duration,
    crop: options.mode === "audio" ? null : options.crop,
  };
}

export const TOKENS = ["platform", "title", "channel", "date", "game", "resolution", "id"] as const;

/** Preview of the name Rust will produce (src-tauri/src/naming.rs decides). */
export function previewName(template: string, info: VideoInfo | null, options: Options): string {
  const res = info ? fitResolution(info, options.tier)?.tier : options.tier;
  const values: Record<string, string> = {
    platform: info ? PLATFORM_NAMES[info.platform] : "YouTube",
    title: info?.title ?? "Video title",
    channel: info?.creator ?? "Channel",
    date: info?.uploadDate ?? "2026-01-31",
    game: info ? info.game : "",
    resolution: options.mode === "audio" || !res ? "" : tierLabel(res),
    id: info?.id ?? "abc123",
  };
  const name = template
    .replace(/\{(\w+)\}/g, (_, key: string) => values[key] ?? "")
    .replace(/[<>:"/\\|?*]/g, " ")
    .replace(/([_\- ])\1+/g, "$1")
    .replace(/^[_\-. ]+|[_\-. ]+$/g, "")
    .slice(0, 140);
  const ext = options.mode === "audio" ? options.audioFormat : "mp4";
  return `${name || "video"}.${ext}`;
}
