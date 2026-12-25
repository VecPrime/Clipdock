import { useCallback, useEffect, useRef, useState } from "react";
import { api, CANCELLED } from "../lib/api";
import { buildTask } from "../lib/options";
import type { DownloadOutcome, QueueItem } from "../lib/types";

export type NewItem = Pick<QueueItem, "url" | "platform" | "info" | "image" | "options" | "settings">;

const FRESH = {
  status: "queued",
  detail: "",
  percent: null,
  speed: null,
  eta: null,
  error: null,
  outcome: null,
} as const;

const isActive = (i: QueueItem) => i.status === "downloading" || i.status === "processing";
export const isFinished = (i: QueueItem) => ["done", "error", "cancelled"].includes(i.status);

export function useQueue(maxParallel: number, onDone: (item: QueueItem, outcome: DownloadOutcome) => void) {
  const [items, setItems] = useState<QueueItem[]>([]);
  const running = useRef(new Set<string>());
  const cancelled = useRef(new Set<string>());

  const patch = useCallback((id: string, change: Partial<QueueItem>) => {
    setItems((all) => all.map((i) => (i.id === id ? { ...i, ...change } : i)));
  }, []);

  useEffect(() => {
    const unlisten = api.onProgress(({ id, ...change }) => {
      // A late event must not revive an item that has already ended.
      setItems((all) => all.map((i) => (i.id === id && isActive(i) ? { ...i, ...change } : i)));
    });
    return () => void unlisten.then((stop) => stop());
  }, []);

  const work = useCallback(
    async (item: QueueItem) => {
      const { id } = item;
      try {
        patch(id, { status: "downloading", detail: "Reading the link" });
        let info = item.info;
        if (!info) {
          info = await api.fetchMetadata(item.url);
          patch(id, { info });
          if (info.thumbnail) {
            api.fetchThumbnail(info.thumbnail).then((image) => patch(id, { image }), () => {});
          }
        }
        if (cancelled.current.has(id)) throw CANCELLED;
        const outcome = await api.startDownload(buildTask(item, info));
        patch(id, { status: "done", percent: 100, speed: null, eta: null, detail: "", outcome });
        onDone({ ...item, info }, outcome);
      } catch (e) {
        const stopped = e === CANCELLED || cancelled.current.has(id);
        patch(id, {
          status: stopped ? "cancelled" : "error",
          error: stopped ? null : String(e),
          percent: null,
          speed: null,
          eta: null,
          detail: "",
        });
      } finally {
        running.current.delete(id);
        cancelled.current.delete(id);
        // Wake the scheduler below, now that a slot is free.
        setItems((all) => [...all]);
      }
    },
    [patch, onDone],
  );

  useEffect(() => {
    for (const item of items) {
      if (running.current.size >= maxParallel) break;
      if (item.status === "queued" && !running.current.has(item.id)) {
        running.current.add(item.id);
        void work(item);
      }
    }
  }, [items, maxParallel, work]);

  const add = useCallback((entries: NewItem[]) => {
    setItems((all) => [...all, ...entries.map((e) => ({ ...e, ...FRESH, id: crypto.randomUUID() }))]);
  }, []);

  const cancel = useCallback(
    (id: string) => {
      if (running.current.has(id)) {
        cancelled.current.add(id);
        patch(id, { detail: "Cancelling", percent: null, speed: null, eta: null });
        void api.cancelDownload(id);
      } else {
        patch(id, { status: "cancelled" });
      }
    },
    [patch],
  );

  const retry = useCallback((id: string) => patch(id, FRESH), [patch]);
  const remove = useCallback((id: string) => setItems((all) => all.filter((i) => i.id !== id)), []);
  const clearFinished = useCallback(() => setItems((all) => all.filter((i) => !isFinished(i))), []);

  return { items, add, cancel, retry, remove, clearFinished };
}
