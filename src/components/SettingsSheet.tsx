import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { PRESETS } from "../lib/options";
import type { Settings } from "../lib/types";
import { Segmented, Toggle } from "./controls";
import { Close } from "./icons";
import { Modal } from "./Modal";

export function SettingsSheet(props: { settings: Settings; onChange: (c: Partial<Settings>) => void; onPickFolder: () => void; onCheckUpdate: () => Promise<string | null>; onClose: () => void }) {
  const { settings, onChange, onPickFolder, onCheckUpdate, onClose } = props;
  const [version, setVersion] = useState("");
  const [update, setUpdate] = useState<{ busy: boolean; note: string }>({ busy: false, note: "" });

  const [appVersion, setAppVersion] = useState("");
  const [appCheck, setAppCheck] = useState<{ busy: boolean; note: string }>({ busy: false, note: "" });

  useEffect(() => {
    void api.appVersion().then(setAppVersion);
    api.downloaderVersion().then(setVersion, (e) => setUpdate({ busy: false, note: String(e) }));
  }, []);

  const runUpdate = async () => {
    setUpdate({ busy: true, note: "" });
    try {
      const next = await api.updateDownloader();
      setUpdate({ busy: false, note: next === version ? "Already up to date." : `Updated to ${next}.` });
      setVersion(next);
    } catch (e) {
      setUpdate({ busy: false, note: String(e) });
    }
  };

  const checkApp = async () => {
    setAppCheck({ busy: true, note: "" });
    try {
      const next = await onCheckUpdate();
      setAppCheck({ busy: false, note: next ? `Version ${next} is ready. Choose Restart to update at the top.` : "You have the newest version." });
    } catch (e) {
      setAppCheck({ busy: false, note: String(e) });
    }
  };

  const heading = "mb-2 text-[13px] text-soft";
  const button = "chip shrink-0 rounded-xl disabled:opacity-50";
  return (
    <Modal label="Settings" className="max-h-[calc(100%-40px)] w-[520px] overflow-y-auto" onClose={onClose}>
      {(close) => (
      <div className="grid gap-4 p-6">
        <div className="flex items-center justify-between">
          <h2 className="text-[19px] font-semibold">Settings</h2>
          <button type="button" aria-label="Close settings" onClick={close} className="grid size-8 place-items-center rounded-full text-soft hover:bg-white/10 hover:text-white"><Close /></button>
        </div>

        <div>
          <p className={heading}>Save downloads to</p>
          <div className="flex items-center gap-2">
            <span className="field flex min-w-0 flex-1 items-center"><span className="truncate" title={settings.saveDir}>{settings.saveDir}</span></span>
            <button type="button" className={button} onClick={onPickFolder}>Change</button>
          </div>
        </div>

        <label className="block">
          <span className={`block ${heading}`}>Start each link with</span>
          <select className="field w-full" value={settings.defaultPreset} onChange={(e) => onChange({ defaultPreset: e.target.value })}>
            <option value="" className="bg-ink">The best preset for its format</option>
            {PRESETS.map((p) => <option key={p.id} value={p.id} className="bg-ink">{p.name}</option>)}
          </select>
        </label>

        <Toggle
          label="Editor-ready files"
          hint="Converts video to H.264 and AAC when needed, so Premiere Pro and CapCut open it. Turn off for faster downloads in the original codec."
          checked={settings.editorReady}
          onChange={(editorReady) => onChange({ editorReady })}
        />

        <div className="grid grid-cols-2 gap-5">
          <Toggle label="Minimize to tray" hint="Minimize hides it by the clock." checked={settings.minimizeToTray} onChange={(minimizeToTray) => onChange({ minimizeToTray })} />
          <Toggle label="Animations" hint="Fades and sliding buttons." checked={settings.animations} onChange={(animations) => onChange({ animations })} />
          <Toggle label="Notifications" hint="When downloads finish." checked={settings.notify} onChange={(notify) => onChange({ notify })} />
          <Toggle label="Catch copied links" hint="Offer links you copy." checked={settings.catchLinks} onChange={(catchLinks) => onChange({ catchLinks })} />
        </div>

        <div className="grid grid-cols-2 gap-5">
          <div>
            <p className={heading}>Downloads at once</p>
            <Segmented label="Downloads at once" value={settings.maxParallel} onChange={(maxParallel) => onChange({ maxParallel })} choices={[1, 2, 3, 4].map((n) => ({ value: n, label: String(n) }))} />
          </div>
          <div>
            <p className={heading}>Thumbnail format</p>
            <Segmented label="Thumbnail format" value={settings.thumbnailFormat} onChange={(thumbnailFormat) => onChange({ thumbnailFormat })} choices={[{ value: "jpg", label: "JPG" }, { value: "png", label: "PNG" }]} />
          </div>
        </div>

        <div>
          <p className={heading}>Cookies file, for posts that need your sign-in</p>
          <div className="flex items-center gap-2">
            <span className="field flex min-w-0 flex-1 items-center"><span className={`truncate ${settings.cookiesFile ? "" : "text-faint"}`}>{settings.cookiesFile ?? "None"}</span></span>
            {settings.cookiesFile && <button type="button" className={button} onClick={() => onChange({ cookiesFile: null })}>Remove</button>}
            <button type="button" className={button} onClick={async () => { const f = await api.pickCookiesFile(); if (f) onChange({ cookiesFile: f }); }}>Choose</button>
          </div>
          <p className="mt-2 text-[12.5px] text-faint">This file works like a password for your account. Keep it private.</p>
        </div>

        <div className="flex items-center justify-between gap-4 border-t border-white/10 pt-5">
          <div className="min-w-0">
            <p className="font-medium">Clipdock <span className="font-normal text-soft tabular-nums">{appVersion}</span></p>
            <p className="text-[12.5px] text-faint" role="status">{appCheck.note || "New versions download by themselves."}</p>
          </div>
          <button type="button" className={button} disabled={appCheck.busy} onClick={checkApp}>{appCheck.busy ? "Checking" : "Check now"}</button>
        </div>

        <div className="flex items-center justify-between gap-4">
          <div className="min-w-0">
            <p className="font-medium">Downloader {version && <span className="font-normal text-soft tabular-nums">{version}</span>}</p>
            <p className="text-[12.5px] text-faint" role="status">{update.note || "Update this first when a site stops working."}</p>
          </div>
          <button type="button" className={button} disabled={update.busy} onClick={runUpdate}>{update.busy ? "Updating" : "Update"}</button>
        </div>
      </div>
      )}
    </Modal>
  );
}
