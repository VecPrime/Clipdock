import { clock } from "../lib/format";
import type { Playlist } from "../lib/types";

export function PlaylistPicker({ list, picked, onPick }: { list: Playlist; picked: Set<string>; onPick: (picked: Set<string>) => void }) {
  const all = picked.size === list.entries.length;
  const toggle = (url: string) => {
    const next = new Set(picked);
    if (!next.delete(url)) next.add(url);
    onPick(next);
  };
  return (
    <div>
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0">
          <h2 className="truncate text-[19px] font-semibold">{list.title}</h2>
          <p className="text-soft">{picked.size} of {list.entries.length} videos picked</p>
        </div>
        <button type="button" className="chip shrink-0" onClick={() => onPick(new Set(all ? [] : list.entries.map((e) => e.url)))}>
          {all ? "Pick none" : "Pick all"}
        </button>
      </div>
      <ul className="mt-3 max-h-56 space-y-1 overflow-y-auto">
        {list.entries.map((e, i) => (
          <li key={`${i}-${e.url}`}>
            <label className="flex cursor-pointer items-center gap-3 rounded-lg bg-black/20 px-3 py-1.5 text-[13px] transition-colors hover:bg-white/10">
              <input type="checkbox" className="size-4 accent-[var(--color-accent)]" checked={picked.has(e.url)} onChange={() => toggle(e.url)} />
              <span className="min-w-0 flex-1 truncate">{e.title}</span>
              {e.duration !== null && <span className="text-faint tabular-nums">{clock(e.duration)}</span>}
            </label>
          </li>
        ))}
      </ul>
    </div>
  );
}
