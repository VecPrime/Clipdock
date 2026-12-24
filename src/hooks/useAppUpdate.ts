import { useCallback, useEffect, useState } from "react";
import { api } from "../lib/api";

const FOUR_HOURS = 4 * 60 * 60 * 1000;

/** Checks at launch and every few hours, downloading any update quietly. */
export function useAppUpdate() {
  const [ready, setReady] = useState<string | null>(null);

  const check = useCallback(async () => {
    const version = await api.prepareAppUpdate();
    setReady(version);
    return version;
  }, []);

  useEffect(() => {
    // Being offline isn't worth interrupting anyone; the next check will do.
    const quietly = () => void check().catch(() => {});
    // The wait lets the window settle, and skips StrictMode's extra mount.
    const first = setTimeout(quietly, 3000);
    const repeat = setInterval(quietly, FOUR_HOURS);
    return () => {
      clearTimeout(first);
      clearInterval(repeat);
    };
  }, [check]);

  return { ready, check };
}
