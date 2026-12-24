/**
 * The light behind the glass. Idle, it is two soft pools of the platform's
 * accent; with a video loaded, the video's own thumbnail shines through.
 */
export function Backdrop({ image }: { image: string | null }) {
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
      <div
        className="absolute inset-0 transition-opacity duration-700"
        style={{
          opacity: image ? 0.25 : 1,
          background:
            "radial-gradient(48% 55% at 16% 8%, color-mix(in srgb, var(--accent) 34%, transparent), transparent), radial-gradient(46% 60% at 92% 88%, color-mix(in srgb, var(--accent) 22%, transparent), transparent), radial-gradient(40% 40% at 70% 20%, #24345f, transparent)",
        }}
      />
      {image && (
        <img key={image.length} src={image} alt="" className="absolute inset-0 size-full scale-125 object-cover opacity-70 blur-[64px] saturate-150" />
      )}
      <div className="absolute inset-0 bg-ink transition-opacity duration-700" style={{ opacity: image ? 0.6 : 0.4 }} />
    </div>
  );
}
