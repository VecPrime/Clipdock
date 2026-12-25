import { useState, type MouseEvent } from "react";
import { api } from "../lib/api";
import { draggableFile } from "../lib/drag";
import { isFinished } from "../hooks/useQueue";
import { bytes, clock, tierLabel, timeLeft } from "../lib/format";
import { PLATFORM_NAMES } from "../lib/links";
import { fitResolution } from "../lib/options";
import type { HistoryEntry, QueueItem, QueueStatus } from "../lib/types";
import { Segmented } from "./controls";
import { CopyDetails } from "./CopyDetails";
import { ContextMenu, type Menu } from "./ContextMenu";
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
  history: HistoryEntry[];
  onCancel: (id: string) => void;
  onRetry: (id: string) => void;
  onRemove: (id: string) => void;
  onClear: () => void;
  onForget: (id: string) => void;
  onClearHistory: () => void;
  onAgain: (url: string) => void;
  onAudio: (entry: HistoryEntry, format: "wav" | "mp3") => void;
  onError: (message: string) => void;
}) {
  const { items, history } = props;
  const [tab, setTab] = useState<"queue" | "history">("queue");
  const waiting = items.filter((i) => !isFinished(i)).length;
  return (
    <section aria-label="Downloads" className="glass flex min-h-0 flex-col rounded-[26px]">
      <div className="flex h-14 shrink-0 items-center justify-between gap-2 px-3">
        <Segmented
          label="Show"
          value={tab}
          onChange={setTab}
          choices={[
            { value: "queue", label: waiting ? `Queue (${waiting})` : "Queue" },
            { value: "history", label: "History" },
          ]}
        />
        {tab === "queue" && items.some(isFinished) && (
          <button type="button" onClick={props.onClear} className="rounded-full px-3 py-1 text-[13px] text-soft transition-colors hover:bg-white/10 hover:text-white">
            Clear finished
          </button>
        )}
        {tab === "history" && history.length > 0 && <ClearHistory onClear={props.onClearHistory} />}
      </div>
      {tab === "history" ? (
        <History {...props} onQueued={() => setTab("queue")} />
      ) : items.length === 0 ? (
        <p className="m-auto max-w-[220px] pb-14 text-center text-soft">Downloads appear here. Paste several links at once to line them all up.</p>
      ) : (
        <ul className="min-h-0 flex-1 space-y-2 overflow-y-auto px-2.5 pb-2.5">
          {items.map((i) => <Item key={i.id} item={i} {...props} />)}
        </ul>
      )}
    </section>
  );
}

/** Takes two clicks, because it can't be undone. The files stay. */
function ClearHistory({ onClear }: { onClear: () => void }) {
  const [sure, setSure] = useState(false);
  return (
    <button
      type="button"
      onClick={() => (sure ? onClear() : setSure(true))}
      onBlur={() => setSure(false)}
      onMouseLeave={() => setSure(false)}
      className={`rounded-full px-3 py-1 text-[13px] transition-colors hover:bg-white/10 ${sure ? "text-bad" : "text-soft hover:text-white"}`}
    >
      {sure ? "Click again to clear" : "Clear history"}
    </button>
  );
}

const ACTION = "grid size-7 shrink-0 place-items-center rounded-lg text-soft transition-colors hover:bg-white/10 hover:text-white";

function History({ history, onForget, onAgain, onAudio, onError, onQueued }: Parameters<typeof QueuePanel>[0] & { onQueued: () => void }) {
  const [search, setSearch] = useState("");
  const [menu, setMenu] = useState<Menu | null>(null);
  const reveal = (path: string) => api.revealFile(path).catch((err) => onError(String(err)));
  const openMenu = (e: MouseEvent, entry: HistoryEntry) => {
    e.preventDefault();
    const audio = (format: "wav" | "mp3") => () => {
      onAudio(entry, format);
      onQueued();
    };
    setMenu({
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: "Download again as audio (WAV)", run: audio("wav") },
        { label: "Download again as audio (MP3)", run: audio("mp3") },
        { label: "Get again", run: () => onAgain(entry.url) },
        { label: "Show in folder", run: () => reveal(entry.path) },
        { label: "Remove from history", run: () => onForget(entry.id) },
      ],
    });
  };
  const wanted = search.trim().toLowerCase();
  const found = history.filter((e) => `${e.title} ${PLATFORM_NAMES[e.platform]} ${e.summary}`.toLowerCase().includes(wanted));
  if (!history.length) {
    return <p className="m-auto max-w-[220px] pb-14 text-center text-soft">Finished downloads are remembered here.</p>;
  }
  return (
    <>
      <input
        aria-label="Search history"
        placeholder="Search history"
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        className="well mx-2.5 mb-2 h-9 shrink-0 rounded-xl px-3 select-text placeholder:text-faint focus:outline-none focus:border-accent/70"
      />
      <ul className="min-h-0 flex-1 space-y-2 overflow-y-auto px-2.5 pb-2.5">
        {found.map((e) => (
          <li key={e.id} {...draggableFile(e.path, onError)} onContextMenu={(event) => openMenu(event, e)} className="cursor-grab rounded-2xl bg-black/25 p-3 select-none">
            <p className="truncate font-medium">{e.title}</p>
            <p className="truncate text-[12.5px] text-soft">{PLATFORM_NAMES[e.platform]}, {e.summary}</p>
            <div className="mt-1 flex items-center gap-1 text-[12.5px] text-faint">
              <span className="min-w-0 flex-1 truncate tabular-nums">{new Date(e.finishedAt).toLocaleDateString()}, {bytes(e.size)}</span>
              <button type="button" className="rounded-lg px-2 py-1 text-soft transition-colors hover:bg-white/10 hover:text-white" onClick={() => onAgain(e.url)}>Get again</button>
              <button type="button" aria-label="Show in folder" title="Show in folder" className={ACTION} onClick={() => reveal(e.path)}><Folder /></button>
              <button type="button" aria-label="Remove from history" title="Remove from history" className={ACTION} onClick={() => onForget(e.id)}><Close /></button>
            </div>
          </li>
        ))}
        {!found.length && <li className="px-2 py-6 text-center text-soft">Nothing matches that search.</li>}
      </ul>
      {menu && <ContextMenu menu={menu} onClose={() => setMenu(null)} />}
    </>
  );
}

export function summary({ options, info }: QueueItem): string {
  const clip = options.trim ? `, ${clock(options.trim.end - options.trim.start)} clip` : "";
  if (options.mode === "audio") {
    return (options.audioFormat === "wav" ? "WAV audio" : `MP3 audio, ${options.audioBitrate} kbps`) + clip;
  }
  const size = tierLabel((info && fitResolution(info, options.tier)?.tier) ?? options.tier);
  return `${size} ${options.mode === "video" ? "muted video" : "video"}${options.crop !== null ? ", 9:16" : ""}${clip}`;
}

function Item({ item, onCancel, onRetry, onRemove, onError }: { item: QueueItem } & Parameters<typeof QueuePanel>[0]) {
  const badge = BADGE[item.status];
  const busy = item.status === "downloading" || item.status === "processing";
  const action = ACTION;
  const facts = [
    item.percent !== null && `${Math.floor(item.percent)}%`,
    item.speed && `${bytes(item.speed)}/s`,
    item.eta !== null && timeLeft(item.eta),
  ].filter(Boolean);
  return (
    <li {...(item.outcome ? draggableFile(item.outcome.path, onError) : {})} className={`rounded-2xl bg-black/25 p-3 ${item.outcome ? "cursor-grab select-none" : ""}`}>
      <div className="flex items-start gap-3">
        <div className="size-11 shrink-0 overflow-hidden rounded-lg bg-white/10">
          {item.image && <img src={item.image} alt="" draggable={false} className="size-full object-cover" />}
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
      {item.error && (
        <>
          <p role="alert" className="mt-2 text-[13px] text-bad select-text">{item.error}</p>
          <div className="mt-2"><CopyDetails url={item.url} message={item.error} settings={summary(item)} onError={onError} /></div>
        </>
      )}
      {item.outcome?.warnings.map((w) => <p key={w} className="mt-1.5 text-[12.5px] text-[#ffe0a0]">{w}</p>)}
    </li>
  );
}
