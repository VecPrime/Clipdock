import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../lib/api";
import type { HistoryEntry } from "../lib/types";

export function useHistory(onError: (message: string) => void) {
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  // The newest list, so two downloads finishing together can't overwrite each other.
  const latest = useRef<HistoryEntry[]>([]);
  const ready = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    ready.current = api.loadHistory().then((saved) => {
      latest.current = saved;
      setEntries(saved);
    });
  }, []);

  const change = useCallback(
    (make: (old: HistoryEntry[]) => HistoryEntry[]) => {
      void ready.current.then(() => {
        latest.current = make(latest.current).slice(0, 500);
        setEntries(latest.current);
        api.saveHistory(latest.current).catch((e) => onError(String(e)));
      });
    },
    [onError],
  );

  return {
    entries,
    add: useCallback((e: HistoryEntry) => change((old) => [e, ...old]), [change]),
    remove: useCallback((id: string) => change((old) => old.filter((e) => e.id !== id)), [change]),
    clear: useCallback(() => change(() => []), [change]),
  };
}
