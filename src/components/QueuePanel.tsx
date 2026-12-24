import { api } from "../lib/api";
import { isFinished } from "../hooks/useQueue";
import { bytes, clock, tierLabel, timeLeft } from "../lib/format";
import { fitResolution } from "../lib/options";
import type { QueueItem, QueueStatus } from "../lib/types";
import { Close, Folder, Retry } from "./icons";

const BADGE: Record<QueueStatus, { text: string; style: string }> = {
  queued: { text: "Queued", style: "bg-white/10 text-soft" },
  downloading: { text: "Downloading", style: "bg-accent/25 text-white" },
  processing: { text: "Processing", style: "bg-[#f3c969]/20 text-[#ffe0a0]" },
  done: { text: "Done", style: "bg-good/15 text-good" },
  error: { text: "Error", style: "bg-bad/15 text-bad" },
  cancelled: { text: "Cancelled", style: "bg-white/10 text-faint" },
};

export function QueuePanel(props: {
  items: QueueItem[];
  onCancel: (id: string) => void;
  onRetry: (id: string) => void;
  onRemove: (id: string) => void;
  onClear: () => void;
  onError: (message: string) => void;
}) {
  const { items } = props;
  const waiting = items.filter((i) => !isFinished(i)).length;
  return (
    <section aria-label="Download queue" className="glass flex min-h-0 flex-col rounded-[26px]">
      <div className="flex h-14 shrink-0 items-center justify-between pr-3 pl-5">
        <h2 className="text-[16px] font-semibold">
          Queue {waiting > 0 && <span className="ml-1 font-normal text-soft tabular-nums">{waiting} left</span>}
        </h2>
        {items.some(isFinished) && (
          <button type="button" onClick={props.onClear} className="rounded-full px-3 py-1 text-[13px] text-soft transition-colors hover:bg-white/10 hover:text-white">
            Clear finished
          </button>
        )}
      </div>
      {items.length === 0 ? (
        <p className="m-auto max-w-[220px] pb-14 text-center text-soft">Downloads appear here. Paste several links at once to line them all up.</p>
      ) : (
        <ul className="min-h-0 flex-1 space-y-2 overflow-y-auto px-2.5 pb-2.5">
          {items.map((i) => <Item key={i.id} item={i} {...props} />)}
        </ul>
      )}
    </section>
  );
}

function summary({ options, info }: QueueItem): string {
  const clip = options.trim ? `, ${clock(options.trim.end - options.trim.start)} clip` : "";
  if (options.mode === "audio") {
    return (options.audioFormat === "wav" ? "WAV audio" : `MP3 audio, ${options.audioBitrate} kbps`) + clip;
  }
  const size = tierLabel((info && fitResolution(info, options.tier)?.tier) ?? options.tier);
  return `${size} ${options.mode === "video" ? "muted video" : "video"}${clip}`;
}

function Item({ item, onCancel, onRetry, onRemove, onError }: { item: QueueItem } & Parameters<typeof QueuePanel>[0]) {
  const badge = BADGE[item.status];
  const busy = item.status === "downloading" || item.status === "processing";
  const action = "grid size-7 shrink-0 place-items-center rounded-lg text-soft transition-colors hover:bg-white/10 hover:text-white";
  const facts = [
    item.percent !== null && `${Math.floor(item.percent)}%`,
    item.speed && `${bytes(item.speed)}/s`,
    item.eta !== null && timeLeft(item.eta),
  ].filter(Boolean);
  return (
    <li className="rounded-2xl bg-black/25 p-3">
      <div className="flex items-start gap-3">
        <div className="size-11 shrink-0 overflow-hidden rounded-lg bg-white/10">
          {item.image && <img src={item.image} alt="" className="size-full object-cover" />}
        </div>
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium" title={item.info?.title ?? item.url}>{item.info?.title ?? item.url.replace(/^https?:\/\/(www\.)?/, "")}</p>
          <p className="truncate text-[12.5px] text-soft">
            {summary(item)}
          </p>
        </div>
        <div className="-mr-1 flex">
          {item.outcome && (
            <button type="button" aria-label="Show in folder" title="Show in folder" className={action} onClick={() => api.revealFile(item.outcome!.path).catch((e) => onError(String(e)))}><Folder /></button>
          )}
          {(item.status === "error" || item.status === "cancelled") && (
            <button type="button" aria-label="Try again" title="Try again" className={action} onClick={() => onRetry(item.id)}><Retry /></button>
          )}
          {!isFinished(item) && (
            <button type="button" aria-label="Cancel" title="Cancel" className={action} onClick={() => onCancel(item.id)}><Close /></button>
          )}
          {isFinished(item) && (
            <button type="button" aria-label="Remove from list" title="Remove from list" className={action} onClick={() => onRemove(item.id)}><Close /></button>
          )}
        </div>
      </div>

      {busy && (
        <div role="progressbar" aria-label={item.detail} aria-valuenow={item.percent ?? undefined} className="mt-3 h-1.5 overflow-hidden rounded-full bg-white/10">
          {item.percent === null ? (
            <div className="h-full w-1/3 animate-sweep rounded-full bg-accent/70" />
          ) : (
            <div className="h-full rounded-full bg-accent transition-[width] duration-200" style={{ width: `${item.percent}%` }} />
          )}
        </div>
      )}
      <div className="mt-2.5 flex items-center gap-2 text-[12.5px]">
        <span className={`rounded-full px-2 py-0.5 font-medium ${badge.style}`}>{badge.text}</span>
        <span className="min-w-0 flex-1 truncate text-soft tabular-nums">{busy && (facts.length ? facts.map((f, i) => <span key={i} className="mr-2.5">{f}</span>) : item.detail)}{item.outcome && bytes(item.outcome.size)}</span>
      </div>
      {item.status === "processing" && facts.length > 0 && <p className="mt-1.5 text-[12.5px] text-faint">{item.detail}</p>}
      {item.error && <p role="alert" className="mt-2 text-[13px] text-bad select-text">{item.error}</p>}
      {item.outcome?.warnings.map((w) => <p key={w} className="mt-1.5 text-[12.5px] text-[#ffe0a0]">{w}</p>)}
    </li>
  );
}
