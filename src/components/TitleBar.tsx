import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "../lib/api";
import { Close, Minus, Sliders, Square } from "./icons";

export function TitleBar(props: { onSettings: () => void; update: string | null; updateBlocked: boolean; onUpdate: () => void; toTray: boolean; onError: (message: string) => void }) {
  const { onSettings, update, updateBlocked, onUpdate, toTray, onError } = props;
  const win = getCurrentWindow();
  const button = "grid h-9 w-11 place-items-center text-soft transition-colors hover:bg-white/10 hover:text-white";
  return (
    <header data-tauri-drag-region className="relative z-20 flex h-9 shrink-0 items-center">
      <span data-tauri-drag-region className="flex-1 pl-4 text-[13px] font-semibold text-white/85">
        Clipdock
      </span>
      {update && (
        <button
          type="button"
          onClick={onUpdate}
          disabled={updateBlocked}
          title={updateBlocked ? "Available when your downloads finish" : `Install Clipdock ${update} and reopen`}
          className="mr-1 h-7 rounded-full bg-accent px-3.5 text-[13px] font-semibold text-ink transition hover:brightness-110 disabled:opacity-60"
        >
          Restart to update
        </button>
      )}
      <button type="button" className="mr-2 flex h-7 items-center gap-2 rounded-full px-3 text-[13px] text-soft transition-colors hover:bg-white/10 hover:text-white" onClick={onSettings}>
        <Sliders size={15} /> Settings
      </button>
      <button type="button" aria-label={toTray ? "Minimize to tray" : "Minimize"} title={toTray ? "Minimize to tray" : undefined} className={button} onClick={() => (toTray ? api.hideToTray().catch((e) => onError(String(e))) : win.minimize())}><Minus size={14} /></button>
      <button type="button" aria-label="Maximize or restore" className={button} onClick={() => win.toggleMaximize()}><Square size={13} /></button>
      <button type="button" aria-label="Close" className={`${button} hover:!bg-[#c42b1c]`} onClick={() => win.close()}><Close size={15} /></button>
    </header>
  );
}
