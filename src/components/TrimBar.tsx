import { useEffect, useRef, useState } from "react";
import { clock, parseClock } from "../lib/format";
import { Toggle } from "./controls";

type Trim = { start: number; end: number };
const MIN_LENGTH = 0.5;

export function TrimBar(props: { chapters: { title: string; start: number; end: number }[]; duration: number; trim: Trim | null; onChange: (trim: Trim | null) => void }) {
  const { chapters, duration, trim, onChange } = props;
  // Stays on a chapter only while the points still match it.
  const chapter = chapters.findIndex((c) => trim && Math.abs(c.start - trim.start) < 0.05 && Math.abs(Math.min(c.end, duration) - trim.end) < 0.05);
  const track = useRef<HTMLDivElement>(null);
  const current = trim ?? { start: 0, end: duration };

  const set = (edge: keyof Trim, seconds: number) => {
    const t = Math.round(seconds * 10) / 10;
    onChange(
      edge === "start"
        ? { ...current, start: Math.min(Math.max(0, t), Math.max(0, current.end - MIN_LENGTH)) }
        : { ...current, end: Math.max(Math.min(duration, t), Math.min(duration, current.start + MIN_LENGTH)) },
    );
  };

  const handle = (edge: keyof Trim) => {
    const at = current[edge];
    return (
      <button
        type="button"
        role="slider"
        aria-label={edge === "start" ? "In point" : "Out point"}
        aria-valuemin={0}
        aria-valuemax={duration}
        aria-valuenow={at}
        aria-valuetext={clock(at)}
        className="absolute top-0 h-full w-3 cursor-ew-resize touch-none bg-accent before:absolute before:inset-x-[5px] before:inset-y-2.5 before:rounded-full before:bg-ink/60"
        style={{
          left: `calc(${(at / duration) * 100}% ${edge === "start" ? "" : "- 12px"} )`,
          borderRadius: edge === "start" ? "8px 0 0 8px" : "0 8px 8px 0",
        }}
        onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onPointerMove={(e) => {
          if (!e.currentTarget.hasPointerCapture(e.pointerId) || !track.current) return;
          const box = track.current.getBoundingClientRect();
          set(edge, ((e.clientX - box.left) / box.width) * duration);
        }}
        onKeyDown={(e) => {
          const step = e.shiftKey ? 10 : 1;
          if (e.key === "ArrowLeft") set(edge, at - step);
          if (e.key === "ArrowRight") set(edge, at + step);
        }}
      />
    );
  };

  return (
    <div>
      <div className="flex min-h-9 flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <div className="shrink-0">
          <Toggle label="Trim to a clip" checked={!!trim} onChange={(on) => onChange(on ? { start: 0, end: duration } : null)} />
        </div>
        {chapters.length > 0 && (
          <select
            aria-label="Trim to a chapter"
            className="field h-8 max-w-52 min-w-0 px-2 text-[13px]"
            value={chapter}
            onChange={(e) => {
              const c = chapters[Number(e.target.value)];
              if (c) onChange({ start: c.start, end: Math.min(c.end, duration) });
            }}
          >
            <option value={-1} className="bg-ink">Pick a chapter</option>
            {chapters.map((c, i) => (
              <option key={`${i}-${c.start}`} value={i} className="bg-ink">{c.title} ({clock(c.start)})</option>
            ))}
          </select>
        )}
        {trim && (
          <div className="flex items-center gap-2.5 text-[13px] text-soft tabular-nums">
            <TimeField label="In" value={trim.start} onCommit={(t) => set("start", t)} />
            <TimeField label="Out" value={trim.end} onCommit={(t) => set("end", t)} />
            <span className="min-w-24 text-right">{clock(trim.end - trim.start)} long</span>
          </div>
        )}
      </div>
      {trim && (
        <div ref={track} className="relative mt-3 h-10 rounded-lg bg-black/35">
          <div aria-hidden className="absolute inset-0 rounded-lg opacity-50" style={{ backgroundImage: "repeating-linear-gradient(90deg, rgb(255 255 255 / .3) 0 1px, transparent 1px 5%)", maskImage: "linear-gradient(to bottom, #000 25%, transparent 25% 75%, #000 75%)" }} />
          <div
            aria-hidden
            className="absolute inset-y-0 rounded-lg border-y-2 border-accent"
            style={{
              left: `${(trim.start / duration) * 100}%`,
              right: `${100 - (trim.end / duration) * 100}%`,
              background: "color-mix(in srgb, var(--accent) 20%, transparent)",
            }}
          />
          {handle("start")}
          {handle("end")}
        </div>
      )}
    </div>
  );
}

function TimeField({ label, value, onCommit }: { label: string; value: number; onCommit: (t: number) => void }) {
  const [text, setText] = useState(clock(value, true));
  useEffect(() => setText(clock(value, true)), [value]);
  const invalid = parseClock(text) === null;
  const commit = () => {
    const t = parseClock(text);
    if (t === null) setText(clock(value, true));
    else {
      onCommit(t);
      // The value may be clamped back to what it was, which wouldn't re-render.
      setText(clock(t, true));
    }
  };
  return (
    <label className="flex items-center gap-1.5">
      {label}
      <input
        className="field h-8 w-[98px] text-center tabular-nums"
        value={text}
        aria-invalid={invalid}
        spellCheck={false}
        style={invalid ? { borderColor: "var(--color-bad)" } : undefined}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => e.key === "Enter" && commit()}
      />
    </label>
  );
}
