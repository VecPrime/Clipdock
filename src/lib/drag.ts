import { startDrag } from "@crabnebula/tauri-plugin-drag";
import type { DragEvent } from "react";
import icon from "../../src-tauri/icons/32x32.png?inline";

/** Props that let a finished file be dragged into an editor or a folder. */
export function draggableFile(path: string, onError: (message: string) => void) {
  return {
    draggable: true,
    title: "Drag into your editor or a folder",
    onDragStart: (e: DragEvent) => {
      // Replace the webview's own drag with a real file drag.
      e.preventDefault();
      startDrag({ item: [path], icon }).catch(() => onError("That file has been moved or deleted."));
    },
  };
}
