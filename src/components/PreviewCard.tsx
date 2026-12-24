import { clock } from "../lib/format";
import { PLATFORM_NAMES } from "../lib/links";
import type { VideoInfo } from "../lib/types";

export function PreviewCard({ info, image }: { info: VideoInfo; image: string | null }) {
  const vertical = (info.aspectRatio ?? (info.shortForm ? 0.56 : 1.78)) < 0.9;
  return (
    <div className="flex gap-5">
      <div
        className={`relative shrink-0 overflow-hidden rounded-2xl bg-black/40 ring-1 ring-white/10 ${
          vertical ? "h-[190px] w-[107px]" : "h-[153px] w-[272px]"
        }`}
      >
        {image && <img src={image} alt="" className="size-full object-cover" />}
        {info.duration !== null && (
          <span className="absolute right-2 bottom-2 rounded-md bg-black/75 px-1.5 py-0.5 text-[12px] font-semibold tabular-nums">
            {clock(info.duration)}
          </span>
        )}
      </div>
      <div className="flex min-w-0 flex-1 flex-col justify-center">
        <h2 className="line-clamp-3 text-[21px] leading-[1.25] font-semibold tracking-[-0.01em] text-balance select-text">{info.title}</h2>
        <p className="mt-1.5 truncate text-soft select-text">
          {info.creator || "Unknown creator"}
          {info.game && <span className="text-faint"> playing {info.game}</span>}
        </p>
        <div className="mt-3 flex flex-wrap items-center gap-2 text-[12.5px]">
          <span className="rounded-full bg-accent px-2.5 py-1 font-semibold text-ink">
            {info.shortForm ? "Short-Form" : "Long-Form"}
          </span>
          <span className="rounded-full bg-white/10 px-2.5 py-1 text-white/85">{vertical ? "Vertical 9:16" : shape(info.aspectRatio)}</span>
          <span className="rounded-full bg-white/10 px-2.5 py-1 text-white/85">{PLATFORM_NAMES[info.platform]}</span>
        </div>
        {info.itemCount > 1 && (
          <p className="mt-2.5 text-[12.5px] text-soft">This post has {info.itemCount} parts. Clipdock saves the first.</p>
        )}
      </div>
    </div>
  );
}

function shape(ratio: number | null): string {
  if (ratio === null || Math.abs(ratio - 16 / 9) < 0.05) return "Landscape 16:9";
  if (Math.abs(ratio - 1) < 0.1) return "Square 1:1";
  if (Math.abs(ratio - 4 / 3) < 0.05) return "Landscape 4:3";
  return `Landscape ${ratio.toFixed(2)}:1`;
}
