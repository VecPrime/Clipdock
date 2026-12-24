import { useId, type ReactNode } from "react";

export interface Choice<T> {
  value: T;
  label: string;
  /** Set when the choice can't be used; shown on hover. */
  unavailable?: string;
}

export function Segmented<T extends string | number>(props: {
  label: string;
  value: T;
  choices: Choice<T>[];
  onChange: (value: T) => void;
}) {
  const { label, value, choices, onChange } = props;
  const move = (from: number, step: number) => {
    for (let n = 1; n <= choices.length; n++) {
      const next = choices[(from + step * n + choices.length * n) % choices.length];
      if (!next.unavailable) return onChange(next.value);
    }
  };
  return (
    <div role="radiogroup" aria-label={label} className="well flex rounded-xl p-1">
      {choices.map((c, i) => {
        const on = c.value === value;
        return (
          <button
            key={c.value}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            ref={(el) => {
              // Follow the selection when it moved by keyboard.
              if (on && el && el.parentElement?.contains(document.activeElement) && document.activeElement !== el) el.focus();
            }}
            disabled={!!c.unavailable}
            title={c.unavailable}
            onClick={() => onChange(c.value)}
            onKeyDown={(e) => {
              if (e.key === "ArrowRight" || e.key === "ArrowDown") { e.preventDefault(); move(i, 1); }
              if (e.key === "ArrowLeft" || e.key === "ArrowUp") { e.preventDefault(); move(i, -1); }
            }}
            className={`h-7 flex-1 rounded-lg px-3 text-[13px] whitespace-nowrap transition-colors duration-200 ${
              on
                ? "bg-white/[0.17] font-semibold text-white shadow-[inset_0_1px_0_rgb(255_255_255/0.2),0_2px_8px_rgb(0_0_0/0.25)]"
                : "text-soft hover:text-white disabled:text-white/25"
            }`}
          >
            {c.label}
          </button>
        );
      })}
    </div>
  );
}

export function Toggle(props: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  const { label, hint, checked, disabled, onChange } = props;
  const id = useId();
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-describedby={hint ? id : undefined}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="group flex w-full items-center gap-3 text-left disabled:opacity-45"
    >
      <span
        className={`relative h-[22px] w-[38px] shrink-0 rounded-full border transition-colors duration-200 ${
          checked ? "border-transparent bg-accent" : "border-white/15 bg-black/30 group-hover:bg-white/10"
        }`}
      >
        <span
          className={`absolute top-[2px] left-[2px] size-4 rounded-full transition-transform duration-200 ${
            checked ? "translate-x-4 bg-ink" : "bg-white/80"
          }`}
        />
      </span>
      <span className="min-w-0">
        <span className="block font-medium">{label}</span>
        {hint && <span id={id} className="block text-[12.5px] text-faint">{hint}</span>}
      </span>
    </button>
  );
}

export function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[88px_1fr] items-center gap-3">
      <span className="text-[13px] text-soft">{label}</span>
      {children}
    </div>
  );
}
