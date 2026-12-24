export function clock(seconds: number, forceHours = false): string {
  const total = Math.max(0, Math.round(seconds * 10) / 10);
  const whole = Math.floor(total);
  const tenth = Math.round((total - whole) * 10);
  const pad = (n: number) => String(n).padStart(2, "0");
  const h = Math.floor(whole / 3600);
  const rest = `${pad(Math.floor(whole / 60) % 60)}:${pad(whole % 60)}`;
  return (h > 0 || forceHours ? `${pad(h)}:${rest}` : rest) + (tenth ? `.${tenth}` : "");
}

/** Accepts 1:02:03, 02:03, 75 or 12.5. Returns null if it isn't a time. */
export function parseClock(text: string): number | null {
  const t = text.trim();
  if (!/^\d+(:\d{1,2}){0,2}(\.\d+)?$/.test(t)) return null;
  return t.split(":").reduce((sum, part) => sum * 60 + Number(part), 0);
}

export function bytes(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(2)} GB`;
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(n / 1e3))} KB`;
}

export function timeLeft(seconds: number): string {
  const s = Math.max(1, Math.round(seconds));
  if (s < 60) return `${s}s left`;
  if (s < 3600) return `${Math.floor(s / 60)}m ${s % 60}s left`;
  return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m left`;
}

export const tierLabel = (tier: number) => (tier === 2160 ? "4K" : tier === 4320 ? "8K" : `${tier}p`);
