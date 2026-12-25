import { tierLabel } from "../lib/format";
import { fitResolution, pickSubtitle, previewName, STANDARD_TIERS, TOKENS } from "../lib/options";
import type { Options, Settings, VideoInfo } from "../lib/types";
import { Row, Segmented, Toggle, type Choice } from "./controls";
import { CropPicker } from "./CropPicker";

export function OptionsPanel(props: {
  info: VideoInfo | null;
  image: string | null;
  options: Options;
  settings: Settings;
  onChange: (change: Partial<Options>) => void;
  onSettings: (change: Partial<Settings>) => void;
}) {
  const { info, image, options, settings, onChange, onSettings } = props;
  const aspect = info?.aspectRatio ?? 16 / 9;
  const audioOnly = options.mode === "audio";
  const resolution = info ? fitResolution(info, options.tier) : null;

  const offered = info?.resolutions.map((r) => r.tier) ?? [];
  const extra = offered.filter((t) => t > 480);
  const tiers = [...new Set([...STANDARD_TIERS, ...(extra.length ? extra : offered)])].sort((a, b) => b - a);
  const tierChoices: Choice<number>[] = tiers.map((t) => ({
    value: t,
    label: tierLabel(t),
    unavailable: info && !offered.includes(t) ? "This video isn't available in this size" : undefined,
  }));

  // An unknown rate (0) is not a reason to lock the choice.
  const no60 = !!resolution && resolution.maxFps > 0 && resolution.maxFps < 45;
  const converts = !!resolution && !resolution.h264 && settings.editorReady && !audioOnly && !options.trim;
  const subtitle = info ? pickSubtitle(info, { ...options, subtitles: true }) : null;

  return (
    <div className="grid gap-3.5">
      <Row label="Output">
        <Segmented
          label="Output"
          value={options.mode}
          onChange={(mode) => onChange({ mode })}
          choices={[
            { value: "both", label: "Video + Audio" },
            { value: "audio", label: "Audio Only", unavailable: info && !info.hasAudio ? "This video has no sound" : undefined },
            { value: "video", label: "Video Only (Muted)" },
          ]}
        />
      </Row>

      {audioOnly ? (
        <Row label="Format">
          <div className="flex items-center gap-3">
            <div className="w-40">
              <Segmented label="Audio format" value={options.audioFormat} onChange={(audioFormat) => onChange({ audioFormat })} choices={[{ value: "wav", label: "WAV" }, { value: "mp3", label: "MP3" }]} />
            </div>
            <div className="flex-1">
              {options.audioFormat === "mp3" ? (
                <Segmented label="Bitrate" value={options.audioBitrate} onChange={(audioBitrate) => onChange({ audioBitrate })} choices={[128, 192, 256, 320].map((b) => ({ value: b, label: `${b} kbps` }))} />
              ) : (
                <span className="text-[13px] text-soft">Uncompressed, 48 kHz</span>
              )}
            </div>
          </div>
        </Row>
      ) : (
        <Row label="Quality">
          <div className="flex gap-3">
            <div className="flex-1">
              <Segmented label="Resolution" value={resolution?.tier ?? options.tier} choices={tierChoices} onChange={(tier) => onChange({ tier })} />
            </div>
            <div className="w-40">
              <Segmented
                label="Frame rate"
                value={no60 ? 30 : options.fps}
                onChange={(fps) => onChange({ fps: fps as 30 | 60 })}
                choices={[
                  { value: 60, label: "60 fps", unavailable: no60 ? `This video was made at ${resolution.maxFps} fps` : undefined },
                  { value: 30, label: "30 fps" },
                ]}
              />
            </div>
          </div>
        </Row>
      )}
      {converts && (
        <p className="-mt-1 pl-[100px] text-[12.5px] text-soft">
          {tierLabel(resolution.tier)} isn't offered in H.264 here, so Clipdock converts it after downloading. Long videos take a while.
        </p>
      )}

      {/* Video that is already vertical has nothing to crop. */}
      {!audioOnly && aspect > 0.6 && (
        <Row label="Shorts">
          <div className="grid gap-2.5 py-0.5">
            <Toggle label="Crop to 9:16" hint="1080x1920 for Shorts and Reels" checked={options.crop !== null} onChange={(on) => onChange({ crop: on ? 0.5 : null })} />
            {options.crop !== null && <CropPicker image={image} aspect={aspect} value={options.crop} onChange={(crop) => onChange({ crop })} />}
          </div>
        </Row>
      )}

      <Row label="Extras">
        <div className="grid grid-cols-2 gap-4 py-0.5">
          <Toggle label="Save thumbnail" hint={`Full size, .${settings.thumbnailFormat}`} checked={options.thumbnail} disabled={!!info && !info.thumbnail} onChange={(thumbnail) => onChange({ thumbnail })} />
          <div className="flex items-center gap-2">
            <Toggle
              label="Save subtitles"
              hint={info && !info.subtitles.length ? "None on this video" : ".srt file"}
              checked={options.subtitles && !(info && !info.subtitles.length)}
              disabled={!!info && !info.subtitles.length}
              onChange={(subtitles) => onChange({ subtitles })}
            />
            {info && options.subtitles && info.subtitles.length > 1 && (
              <select aria-label="Subtitle language" className="field h-8 w-28 shrink-0 px-2 text-[13px]" value={subtitle ?? ""} onChange={(e) => onChange({ subtitleLang: e.target.value })}>
                {info.subtitles.map((s) => (
                  <option key={s.code} value={s.code} className="bg-ink">{s.name}{s.auto ? " (auto)" : ""}</option>
                ))}
              </select>
            )}
          </div>
        </div>
      </Row>

      <Row label="File name">
        <div>
          <input
            aria-label="File name template"
            className="field w-full"
            spellCheck={false}
            value={settings.filenameTemplate}
            onChange={(e) => onSettings({ filenameTemplate: e.target.value })}
          />
          <div className="mt-2 flex flex-wrap items-center gap-1.5">
            {TOKENS.map((t) => {
              const used = settings.filenameTemplate.includes(`{${t}}`);
              return (
                <button
                  key={t}
                  type="button"
                  aria-pressed={used}
                  onClick={() => {
                    const now = settings.filenameTemplate;
                    onSettings({
                      filenameTemplate: used
                        ? now.replace(new RegExp(`[_\\- ]*\\{${t}\\}`), "").replace(/^[_\- ]+/, "")
                        : now ? `${now}_{${t}}` : `{${t}}`,
                    });
                  }}
                  className={`rounded-md px-2 py-0.5 text-[12.5px] transition-colors ${used ? "bg-white/[0.17] text-white" : "text-faint hover:bg-white/10 hover:text-white"}`}
                >
                  {t}
                </button>
              );
            })}
          </div>
          <p className="mt-1.5 truncate text-[12.5px] text-soft" title={previewName(settings.filenameTemplate, info, options)}>
            {previewName(settings.filenameTemplate, info, options)}
          </p>
        </div>
      </Row>
    </div>
  );
}
