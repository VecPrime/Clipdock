/** Shows which 9:16 slice of a widescreen frame is kept, and lets you move it. */
export function CropPicker({ image, aspect, value, onChange }: { image: string | null; aspect: number; value: number; onChange: (value: number) => void }) {
  // The kept slice as a share of the frame's width.
  const width = Math.min(1, 9 / 16 / aspect);
  return (
    <div className="flex items-center gap-4">
      <div className="relative h-24 shrink-0 overflow-hidden rounded-lg bg-white/10" style={{ aspectRatio: aspect }}>
        {image && <img src={image} alt="" draggable={false} className="size-full object-cover" />}
        <div
          aria-hidden
          className="absolute inset-y-0 rounded-sm border-2 border-accent shadow-[0_0_0_999px_rgb(0_0_0/0.65)]"
          style={{ width: `${width * 100}%`, left: `${value * (1 - width) * 100}%` }}
        />
      </div>
      <label className="min-w-0 flex-1 text-[12.5px] text-soft">
        Slide to choose what stays in frame
        <input type="range" aria-label="Crop position" min={0} max={100} value={Math.round(value * 100)} onChange={(e) => onChange(Number(e.target.value) / 100)} className="mt-2 w-full accent-[var(--color-accent)]" />
      </label>
    </div>
  );
}
