import { api } from "../lib/api";
import { Modal } from "./Modal";

export function CloseDialog({ busy, onError, onClose }: { busy: boolean; onError: (message: string) => void; onClose: () => void }) {
  const button = "chip rounded-xl px-4 py-2";
  return (
    <Modal label="Close Clipdock" className="w-[420px]" onClose={onClose}>
      {(close) => (
        <div className="p-6">
          <h2 className="text-[19px] font-semibold">Close Clipdock?</h2>
          <p className="mt-2 text-soft">
            {busy ? "Downloads are still running. Closing stops them." : "Are you sure you want to close the app?"}
          </p>
          <div className="mt-6 flex justify-end gap-2">
            <button type="button" autoFocus className={button} onClick={close}>Cancel</button>
            <button type="button" className={button} onClick={() => { close(); api.hideToTray().catch((e) => onError(String(e))); }}>Minimize to tray</button>
            <button type="button" className="rounded-xl bg-[#c42b1c] px-5 py-2 text-[13px] font-semibold text-white transition hover:brightness-115" onClick={() => api.quitApp()}>Close</button>
          </div>
        </div>
      )}
    </Modal>
  );
}
