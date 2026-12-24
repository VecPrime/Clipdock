import { useCallback, useEffect, useRef, type ReactNode } from "react";

/** Matches the closing animation in index.css. */
const CLOSE_MS = 220;

/** A dialog that fades in over a blurred window, and fades back out. */
export function Modal(props: { label: string; className: string; onClose: () => void; children: (close: () => void) => ReactNode }) {
  const { label, className, onClose, children } = props;
  const dialog = useRef<HTMLDialogElement>(null);
  const timer = useRef(0);

  useEffect(() => {
    if (!dialog.current?.open) dialog.current?.showModal();
    return () => clearTimeout(timer.current);
  }, []);

  const close = useCallback(() => {
    const el = dialog.current;
    if (!el || el.dataset.closing) return;
    el.dataset.closing = "true";
    timer.current = window.setTimeout(onClose, CLOSE_MS);
  }, [onClose]);

  return (
    <dialog
      ref={dialog}
      aria-label={label}
      onCancel={(e) => { e.preventDefault(); close(); }}
      onClose={onClose}
      onClick={(e) => e.target === dialog.current && close()}
      className={`modal glass m-auto rounded-[26px] !bg-[#191e2df5] p-0 text-white ${className}`}
    >
      {children(close)}
    </dialog>
  );
}
