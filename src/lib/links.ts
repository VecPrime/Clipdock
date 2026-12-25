import type { Platform } from "./types";

export const PLATFORM_NAMES: Record<Platform, string> = {
  youtube: "YouTube",
  twitch: "Twitch",
  instagram: "Instagram",
};

/** Instant guess for the switcher. Rust does the strict check. */
export function detectPlatform(link: string): Platform | null {
  let host: string;
  try {
    host = new URL(link.includes("://") ? link : `https://${link}`).hostname.toLowerCase();
  } catch {
    return null;
  }
  const on = (domain: string) => host === domain || host.endsWith(`.${domain}`);
  if (on("youtube.com") || on("youtu.be") || on("youtube-nocookie.com")) return "youtube";
  if (on("twitch.tv")) return "twitch";
  if (on("instagram.com")) return "instagram";
  return null;
}

/** Every distinct supported link in a blob of pasted text. */
export function extractLinks(text: string): string[] {
  const found = text
    .split(/[\s,<>"]+/)
    .filter((part) => part.includes("/") && detectPlatform(part) !== null);
  return [...new Set(found)];
}

export function isPlaylist(link: string): boolean {
  if (detectPlatform(link) !== "youtube") return false;
  const url = new URL(link.includes("://") ? link : `https://${link}`);
  return url.pathname.replace(/\/$/, "") === "/playlist" && !!url.searchParams.get("list");
}
