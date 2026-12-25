import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

export interface Menu {
  x: number;
  y: number;
  items: { label: string; run: () => void }[];
}

export function ContextMenu({ menu, onClose }: { menu: Menu; onClose: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState({ left: menu.x, top: menu.y });

  // Keep the whole menu inside the window.
  useLayoutEffect(() => {
    const el = box.current!;
    setAt({ left: Math.min(menu.x, innerWidth - el.offsetWidth - 8), top: Math.min(menu.y, innerHeight - el.offsetHeight - 8) });
    el.querySelector("button")?.focus();
  }, [menu]);

  useEffect(() => {
    const away = (e: Event) => !box.current?.contains(e.target as Node) && onClose();
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    addEventListener("pointerdown", away);
    addEventListener("wheel", away);
    addEventListener("keydown", key);
    addEventListener("blur", onClose);
    return () => {
      removeEventListener("pointerdown", away);
      removeEventListener("wheel", away);
      removeEventListener("keydown", key);
      removeEventListener("blur", onClose);
    };
  }, [onClose]);

  // Outside the glass panel, whose blur would otherwise trap a fixed element.
  return createPortal(
    <div ref={box} role="menu" style={at} className="modal glass fixed z-50 grid min-w-60 rounded-xl !bg-[#1a1f2ef7] p-1">
      {menu.items.map((item) => (
        <button key={item.label} type="button" role="menuitem" className="rounded-lg px-3 py-1.5 text-left text-[13px] transition-colors hover:bg-white/10 focus-visible:bg-white/10" onClick={() => { onClose(); item.run(); }}>
          {item.label}
        </button>
      ))}
    </div>,
    document.body,
  );
}
