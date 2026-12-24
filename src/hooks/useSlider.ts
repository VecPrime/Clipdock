import { useCallback, useLayoutEffect, useRef, useState, type CSSProperties } from "react";

/**
 * Tracks the selected child of a group, so one highlight can slide to it.
 * Put `ref` on a positioned container and `style` on an absolute child of it.
 */
export function useSlider<T extends HTMLElement>(selected: string) {
  const ref = useRef<T>(null);
  const [box, setBox] = useState<[number, number, number, number] | null>(null);
  // Off until the first position is on screen, so it doesn't fly in from a corner.
  const [moving, setMoving] = useState(false);

  const measure = useCallback(() => {
    const el = ref.current?.querySelector<HTMLElement>(selected);
    const next: typeof box = el && el.offsetWidth ? [el.offsetLeft, el.offsetTop, el.offsetWidth, el.offsetHeight] : null;
    setBox((old) => (String(old) === String(next) ? old : next));
  }, [selected]);

  useLayoutEffect(measure);
  useLayoutEffect(() => {
    const watch = new ResizeObserver(measure);
    if (ref.current) {
      watch.observe(ref.current);
      for (const child of ref.current.children) watch.observe(child);
    }
    return () => watch.disconnect();
  }, [measure]);
  useLayoutEffect(() => {
    if (!box) return setMoving(false);
    const frame = requestAnimationFrame(() => setMoving(true));
    return () => cancelAnimationFrame(frame);
  }, [box]);

  const style: CSSProperties = box
    ? { transform: `translate(${box[0]}px, ${box[1]}px)`, width: box[2], height: box[3] }
    : { opacity: 0 };
  return { ref, style, className: `pointer-events-none absolute top-0 left-0 ${moving ? "slide" : ""}` };
}
