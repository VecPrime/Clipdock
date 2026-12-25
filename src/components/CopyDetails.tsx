import { useState } from "react";
import { api } from "../lib/api";

export function CopyDetails(props: { url: string; message: string; settings: string; onError: (message: string) => void }) {
  const [state, setState] = useState<"idle" | "busy" | "done">("idle");
  const copy = async () => {
    setState("busy");
    try {
      await api.copyErrorReport(props.url, props.message, props.settings);
      setState("done");
      setTimeout(() => setState("idle"), 2500);
    } catch (e) {
      setState("idle");
      props.onError(String(e));
    }
  };
  return (
    <button type="button" className="chip shrink-0" disabled={state === "busy"} onClick={copy}>
      {state === "done" ? "Copied" : "Copy error details"}
    </button>
  );
}
