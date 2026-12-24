import { PLATFORM_NAMES } from "../lib/links";
import type { Platform } from "../lib/types";

export type Tab = Platform | "auto";
const TABS: Tab[] = ["auto", "youtube", "twitch", "instagram"];

export function PlatformSwitcher({ value, onChange }: { value: Tab; onChange: (tab: Tab) => void }) {
  return (
    <nav aria-label="Platform" className="glass relative z-10 mx-auto flex rounded-full p-1.5">
      <span
        aria-hidden
        className="absolute top-1.5 bottom-1.5 left-1.5 w-28 rounded-full transition-transform duration-500 ease-[cubic-bezier(0.3,1.25,0.5,1)]"
        style={{
          transform: `translateX(${TABS.indexOf(value) * 100}%)`,
          background: "linear-gradient(to bottom, color-mix(in srgb, var(--accent) 42%, transparent), color-mix(in srgb, var(--accent) 22%, transparent))",
          boxShadow: "inset 0 1px 0 rgb(255 255 255 / 0.4), inset 0 0 0 1px rgb(255 255 255 / 0.1), 0 6px 22px -6px var(--accent)",
        }}
      />
      {TABS.map((tab) => (
        <button
          key={tab}
          type="button"
          aria-pressed={tab === value}
          onClick={() => onChange(tab)}
          className={`relative h-8 w-28 rounded-full text-[13.5px] font-semibold transition-colors ${
            tab === value ? "text-white" : "text-soft hover:text-white"
          }`}
        >
          {tab === "auto" ? "Auto" : PLATFORM_NAMES[tab]}
        </button>
      ))}
    </nav>
  );
}
