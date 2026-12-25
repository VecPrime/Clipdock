import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Backdrop } from "./components/Backdrop";
import { CloseDialog } from "./components/CloseDialog";
import { CopyDetails } from "./components/CopyDetails";
import { Alert, Close, Download, Folder, Link } from "./components/icons";
import { OptionsPanel } from "./components/OptionsPanel";
import { PlatformSwitcher, type Tab } from "./components/PlatformSwitcher";
import { PreviewCard } from "./components/PreviewCard";
import { PlaylistPicker } from "./components/PlaylistPicker";
import { QueuePanel, summary } from "./components/QueuePanel";
import { SettingsSheet } from "./components/SettingsSheet";
import { TitleBar } from "./components/TitleBar";
import { TrimBar } from "./components/TrimBar";
import { useAppUpdate } from "./hooks/useAppUpdate";
import { useHistory } from "./hooks/useHistory";
import { isFinished, useQueue } from "./hooks/useQueue";
import { useSlider } from "./hooks/useSlider";
import { api } from "./lib/api";
import { detectPlatform, extractLinks, isPlaylist, PLATFORM_NAMES } from "./lib/links";
import { DEFAULT_OPTIONS, matchesPreset, presetById, PRESETS, recommendedPreset } from "./lib/options";
import type { DownloadOutcome, Options, Playlist, QueueItem, Settings, VideoInfo } from "./lib/types";

const PLACEHOLDER: Record<Tab, string> = {
  auto: "Paste a YouTube, Twitch or Instagram link",
  youtube: "Paste a YouTube video or Shorts link",
  twitch: "Paste a Twitch VOD or clip link",
  instagram: "Paste an Instagram reel or post link",
};

type Preview =
  | { state: "empty" }
  | { state: "loading" }
  | { state: "error"; message: string }
  | { state: "playlist"; list: Playlist; picked: Set<string> }
  | { state: "ready"; info: VideoInfo; image: string | null };

export default function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  useEffect(() => void api.loadSettings().then(setSettings), []);

  const loaded = !!settings;
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (!loaded) return;
    // Long enough to read as an animation instead of a flicker.
    const t = setTimeout(() => {
      setShown(true);
      const splash = document.getElementById("splash");
      splash?.classList.add("done");
      setTimeout(() => splash?.remove(), 600);
    }, Math.max(0, 900 - performance.now()));
    return () => clearTimeout(t);
  }, [loaded]);

  const animations = settings?.animations;
  useEffect(() => {
    document.documentElement.dataset.motion = animations === false ? "off" : "on";
  }, [animations]);

  return (
    settings && (
      <div className={`h-full transition duration-700 ease-out ${shown ? "opacity-100" : "scale-[0.985] opacity-0"}`}>
        <Main settings={settings} setSettings={setSettings} />
      </div>
    )
  );
}

function Main({ settings, setSettings }: { settings: Settings; setSettings: (s: Settings) => void }) {
  const [chosenTab, setChosenTab] = useState<Tab>("auto");
  const [text, setText] = useState("");
  const [preview, setPreview] = useState<Preview>({ state: "empty" });
  const [options, setOptions] = useState<Options>(() => ({
    ...DEFAULT_OPTIONS,
    ...presetById(settings.defaultPreset)?.apply,
  }));
  const [showSettings, setShowSettings] = useState(false);
  const [notice, setNotice] = useState("");
  const [closing, setClosing] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const history = useHistory(setNotice);
  const remember = useCallback(
    (item: QueueItem, outcome: DownloadOutcome) => {
      history.add({
        id: item.id,
        url: item.url,
        platform: item.platform,
        title: item.info?.title ?? item.url,
        summary: summary(item),
        path: outcome.path,
        size: outcome.size,
        finishedAt: Date.now(),
        trim: item.options.trim,
      });
    },
    [history.add],
  );
  const queue = useQueue(settings.maxParallel, remember);
  const [copied, setCopied] = useState("");
  const update = useAppUpdate();

  const links = extractLinks(text);
  const batch = links.length > 1;
  const detected = links.length ? detectPlatform(links[0]) : null;
  const tab: Tab = detected ?? chosenTab;
  const info = preview.state === "ready" ? preview.info : null;
  const image = preview.state === "ready" ? preview.image : null;

  useEffect(() => {
    document.documentElement.dataset.platform = tab;
  }, [tab]);

  const changeSettings = useCallback(
    (change: Partial<Settings>) => {
      const next = { ...settings, ...change };
      setSettings(next);
      api.saveSettings(next).catch((e) => setNotice(String(e)));
    },
    [settings, setSettings],
  );

  // Read a link shortly after it stops changing.
  const single = !batch ? text.trim() : "";
  const { defaultPreset, cookiesFile } = settings;
  useEffect(() => {
    const mine = ++request.current;
    if (!single) return setPreview({ state: "empty" });
    if (!detectPlatform(single)) {
      // Wait until it looks like a finished address before calling it wrong.
      const t = setTimeout(() => {
        if (mine === request.current) setPreview({ state: "error", message: "Paste a link from YouTube, Twitch or Instagram." });
      }, 700);
      return () => clearTimeout(t);
    }
    setPreview({ state: "loading" });
    const t = setTimeout(async () => {
      try {
        if (isPlaylist(single)) {
          const list = await api.fetchPlaylist(single);
          if (mine === request.current) setPreview({ state: "playlist", list, picked: new Set(list.entries.map((e) => e.url)) });
          return;
        }
        const found = await api.fetchMetadata(single);
        if (mine !== request.current) return;
        setPreview({ state: "ready", info: found, image: null });
        const preset = presetById(defaultPreset || recommendedPreset(found));
        setOptions((o) => ({ ...o, ...preset?.apply, trim: null, subtitleLang: null, crop: null }));
        if (found.thumbnail) {
          const data = await api.fetchThumbnail(found.thumbnail).catch(() => null);
          if (mine === request.current) setPreview({ state: "ready", info: found, image: data });
        }
      } catch (e) {
        if (mine === request.current) setPreview({ state: "error", message: String(e) });
      }
    }, 250);
    return () => clearTimeout(t);
  }, [single, defaultPreset, cookiesFile]);

  // The X button, Alt+F4 and the taskbar all ask first.
  useEffect(() => {
    const off = getCurrentWindow().onCloseRequested((e) => {
      e.preventDefault();
      setClosing(true);
    });
    const fromTray = listen("ask-to-close", () => setClosing(true));
    return () => {
      void off.then((stop) => stop());
      void fromTray.then((stop) => stop());
    };
  }, []);

  // Keep the downloader current, since sites change under it.
  const autoUpdate = settings.updateDownloader;
  useEffect(() => {
    if (!autoUpdate) return;
    // A failure is left for next time: the copy already here still works.
    const run = () => void api.autoUpdateDownloader().catch(() => {});
    const soon = setTimeout(run, 5_000);
    const again = setInterval(run, 6 * 60 * 60 * 1000);
    return () => {
      clearTimeout(soon);
      clearInterval(again);
    };
  }, [autoUpdate]);

  // Offer a link as soon as it's copied, even from another window.
  const known = useRef<string[]>([]);
  known.current = [text.trim(), ...queue.items.filter((i) => !isFinished(i)).map((i) => i.url)];
  const { notify, catchLinks } = settings;
  useEffect(() => {
    if (!catchLinks) return setCopied("");
    const off = api.onLinkCopied(async (url) => {
      if (!detectPlatform(url) || known.current.includes(url)) return;
      setCopied(url);
      if (notify && !(await inFront())) void api.notify("Link copied", "Click to open Clipdock and add it.");
    });
    return () => void off.then((stop) => stop());
  }, [catchLinks, notify]);

  // Say so once everything has finished, if nobody is looking.
  const reported = useRef(new Set<string>());
  useEffect(() => {
    if (queue.items.some((i) => !isFinished(i))) return;
    const fresh = queue.items.filter((i) => (i.status === "done" || i.status === "error") && !reported.current.has(i.id));
    fresh.forEach((i) => reported.current.add(i.id));
    if (!fresh.length || !notify) return;
    const done = fresh.filter((i) => i.outcome);
    const failed = fresh.length - done.length;
    void inFront().then((looking) => {
      if (looking) return;
      const one = done.length === 1 && !failed ? done[0] : null;
      const title = !done.length ? "Download failed" : done.length === 1 ? "Download finished" : `${done.length} downloads finished`;
      const body = one ? (one.info?.title ?? one.url) : failed ? `${failed} failed. Open Clipdock to see why.` : "Click to open Clipdock.";
      api.notify(title, body, one?.outcome?.path ?? null).catch((e) => setNotice(String(e)));
    });
  }, [queue.items, notify]);

  // Ctrl+V works anywhere in the window.
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const el = e.target as HTMLElement;
      if (el !== input.current && el.closest("input, textarea, dialog")) return;
      const pasted = e.clipboardData?.getData("text")?.trim();
      if (!pasted) return;
      e.preventDefault();
      // Newlines survive as spaces, so a pasted list stays a list.
      setText(pasted.replace(/\s+/g, " "));
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, []);

  const pickFolder = async () => {
    const dir = await api.pickFolder(settings.saveDir);
    if (dir) changeSettings({ saveDir: dir });
  };

  // Links queued without a preview are each read when their turn comes.
  const queueLinks = (urls: string[]) => {
    const shared = { ...options, trim: null, subtitleLang: null };
    queue.add(urls.map((url) => ({ url, platform: detectPlatform(url)!, info: null, image: null, options: shared, settings })));
  };
  const picked = preview.state === "playlist" ? preview.list.entries.map((e) => e.url).filter((u) => preview.picked.has(u)) : [];
  const several = batch ? links : picked;

  const add = () => {
    if (several.length) {
      queueLinks(several);
      setText("");
    } else if (info) {
      queue.add([{ url: info.url, platform: info.platform, info, image, options, settings }]);
    }
  };

  const presets = useSlider<HTMLDivElement>('[aria-pressed="true"]');
  const recommended = info ? recommendedPreset(info) : null;
  return (
    <div className="relative flex h-full flex-col">
      <Backdrop image={image} />
      <TitleBar
        onSettings={() => setShowSettings(true)}
        toTray={settings.minimizeToTray}
        onError={setNotice}
        update={update.ready}
        updateBlocked={queue.items.some((i) => !isFinished(i))}
        onUpdate={() => api.installAppUpdate().catch((e) => setNotice(String(e)))}
      />
      <div className="relative flex shrink-0 justify-center pt-1 pb-4">
        <PlatformSwitcher
          value={tab}
          onChange={(next) => {
            setChosenTab(next);
            // A pasted link decides the platform, so choosing another starts over.
            if (detected && next !== detected && next !== "auto") setText("");
            input.current?.focus();
          }}
        />
      </div>

      <main className="relative grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_350px] gap-4 px-4 pb-4">
        <section aria-label="New download" className="glass flex min-h-0 flex-col rounded-[26px]">
          <div className="min-h-0 flex-1 overflow-y-auto p-5">
            <div className="well flex h-[52px] items-center gap-3 rounded-2xl pr-2 pl-4 transition-colors focus-within:border-accent/70">
              <span className="text-accent"><Link size={18} /></span>
              <input
                ref={input}
                autoFocus
                aria-label="Video link"
                spellCheck={false}
                className="h-full min-w-0 flex-1 bg-transparent text-[15.5px] select-text placeholder:text-faint focus:outline-none"
                placeholder={PLACEHOLDER[tab]}
                value={text}
                onChange={(e) => setText(e.target.value)}
              />
              {text && (
                <button type="button" aria-label="Clear link" onClick={() => { setText(""); input.current?.focus(); }} className="grid size-9 place-items-center rounded-xl text-soft hover:bg-white/10 hover:text-white"><Close /></button>
              )}
            </div>

            <div className="mt-5 min-h-[153px]">
              {batch ? (
                <BatchList links={links} />
              ) : preview.state === "loading" ? (
                <Loading />
              ) : preview.state === "error" ? (
                <div role="alert" className="flex min-h-[153px] items-center gap-4 rounded-2xl bg-bad/10 px-6 py-4 text-[15px]">
                  <span className="shrink-0 text-bad"><Alert size={24} /></span>
                  <div>
                    <p className="select-text">{preview.message}</p>
                    {single && detectPlatform(single) && (
                      <div className="mt-3"><CopyDetails key={single} url={single} message={preview.message} settings="reading the link" onError={setNotice} /></div>
                    )}
                  </div>
                </div>
              ) : preview.state === "playlist" ? (
                <PlaylistPicker list={preview.list} picked={preview.picked} onPick={(next) => setPreview({ ...preview, picked: next })} />
              ) : preview.state === "ready" ? (
                <PreviewCard info={preview.info} image={preview.image} />
              ) : (
                <div className="flex h-[153px] flex-col items-center justify-center rounded-2xl border border-dashed border-white/15 text-center">
                  <p className="text-[17px] font-semibold">Press Ctrl+V to load a video</p>
                  <p className="mt-1 text-soft">Paste one link to preview it, or a whole list to queue it.</p>
                </div>
              )}
            </div>

            <div ref={presets.ref} role="group" aria-label="Presets" className="relative mt-5 flex flex-wrap gap-1.5">
              <span aria-hidden style={presets.style} className={`${presets.className} rounded-full border border-accent/60 bg-accent/20`} />
              {PRESETS.map((p) => {
                const on = matchesPreset(options, p);
                return (
                  <button
                    key={p.id}
                    type="button"
                    aria-pressed={on}
                    onClick={() => setOptions((o) => ({ ...o, ...p.apply }))}
                    className={`chip relative ${on ? "!border-transparent !bg-transparent !text-white" : ""}`}
                  >
                    {p.name}
                    {recommended === p.id && <span className="ml-1.5 text-[12px] font-medium text-accent brightness-125">Suggested</span>}
                  </button>
                );
              })}
            </div>

            {info?.duration && !batch && (
              <div className="mt-5 border-t border-white/10 pt-4">
                <TrimBar key={info.id} chapters={info.chapters} duration={info.duration} trim={options.trim} onChange={(trim) => setOptions((o) => ({ ...o, trim }))} />
              </div>
            )}
            <div className="mt-4 border-t border-white/10 pt-5">
              <OptionsPanel info={batch ? null : info} image={batch ? null : image} options={options} settings={settings} onChange={(c) => setOptions((o) => ({ ...o, ...c }))} onSettings={changeSettings} />
            </div>
          </div>

          <div className="flex h-[72px] shrink-0 items-center justify-between gap-4 border-t border-white/10 px-5">
            <button type="button" onClick={pickFolder} title={settings.saveDir} className="flex min-w-0 items-center gap-2.5 rounded-xl px-2 py-1.5 text-left text-soft transition-colors hover:bg-white/10 hover:text-white">
              <Folder size={18} />
              <span className="truncate">{settings.saveDir || "Choose a folder"}</span>
            </button>
            <button
              type="button"
              onClick={add}
              disabled={!several.length && !info}
              className="flex h-11 shrink-0 items-center gap-2.5 rounded-2xl bg-accent px-6 text-[15px] font-semibold text-ink shadow-[inset_0_1px_0_rgb(255_255_255/0.5)] transition hover:brightness-110 active:scale-[0.98] disabled:bg-white/10 disabled:text-white/40 disabled:shadow-none"
            >
              <Download size={18} />
              {batch ? `Download all ${links.length}` : picked.length ? `Download ${picked.length} ${picked.length === 1 ? "video" : "videos"}` : info && options.trim ? "Download clip" : "Download"}
            </button>
          </div>
        </section>

        <QueuePanel items={queue.items} history={history.entries} onForget={history.remove} onClearHistory={history.clear} onAgain={setText} onAudio={(e, audioFormat) => queue.add([{ url: e.url, platform: e.platform, info: null, image: null, settings, options: { ...options, mode: "audio", audioFormat, trim: e.trim, crop: null, thumbnail: false, subtitles: false, subtitleLang: null } }])} onCancel={queue.cancel} onRetry={queue.retry} onRemove={queue.remove} onClear={queue.clearFinished} onError={setNotice} />
      </main>

      {copied && (
        <div role="status" className="glass absolute top-14 left-1/2 z-30 flex w-[560px] -translate-x-1/2 items-center gap-3 rounded-2xl !bg-[#1a1f2ef2] py-2.5 pr-2.5 pl-4">
          <span className="text-accent"><Link size={18} /></span>
          <p className="min-w-0 flex-1 truncate" title={copied}>Copied: {copied.replace(/^https?:\/\/(www\.)?/, "")}</p>
          <button type="button" className="chip" onClick={() => { setText(copied); setCopied(""); }}>Preview</button>
          {!isPlaylist(copied) && (
            <button type="button" className="chip !border-transparent !bg-accent !font-semibold !text-ink" onClick={() => { queueLinks([copied]); setCopied(""); }}>Add to queue</button>
          )}
          <button type="button" aria-label="Dismiss" onClick={() => setCopied("")} className="grid size-7 place-items-center rounded-lg text-soft hover:bg-white/10"><Close /></button>
        </div>
      )}
      {notice && (
        <div role="alert" className="glass absolute bottom-6 left-1/2 z-30 flex -translate-x-1/2 items-center gap-3 rounded-2xl !bg-[#1a1f2ee6] py-2.5 pr-2.5 pl-5">
          {notice}
          <button type="button" aria-label="Dismiss" onClick={() => setNotice("")} className="grid size-7 place-items-center rounded-lg text-soft hover:bg-white/10"><Close /></button>
        </div>
      )}
      {showSettings && <SettingsSheet settings={settings} onChange={changeSettings} onPickFolder={pickFolder} onCheckUpdate={update.check} onClose={() => setShowSettings(false)} />}
      {closing && <CloseDialog busy={queue.items.some((i) => !isFinished(i))} onError={setNotice} onClose={() => setClosing(false)} />}
    </div>
  );
}

async function inFront() {
  const window = getCurrentWindow();
  return (await window.isVisible()) && (await window.isFocused());
}

function BatchList({ links }: { links: string[] }) {
  return (
    <div>
      <h2 className="text-[21px] font-semibold">{links.length} links ready</h2>
      <p className="mt-1 text-soft">Each one gets the settings below, at the closest quality it has.</p>
      <ul className="mt-3 max-h-40 space-y-1 overflow-y-auto">
        {links.map((l) => (
          <li key={l} className="flex gap-3 rounded-lg bg-black/20 px-3 py-1.5 text-[13px]">
            <span className="w-20 shrink-0 font-medium">{PLATFORM_NAMES[detectPlatform(l)!]}</span>
            <span className="truncate text-soft">{l.replace(/^https?:\/\/(www\.)?/, "")}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

function Loading() {
  return (
    <div role="status" aria-label="Reading the link" className="flex items-center gap-5">
      <div className="relative h-[153px] w-[272px] shrink-0 overflow-hidden rounded-2xl bg-white/[0.07]">
        <div className="absolute inset-y-0 w-1/3 animate-sweep bg-gradient-to-r from-transparent via-white/15 to-transparent" />
      </div>
      <p className="text-soft">Reading the link. This usually takes a few seconds.</p>
    </div>
  );
}
