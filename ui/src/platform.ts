// What the UI needs from the desktop: native pickers and dropped files.
// Thin glue over Tauri, excluded from coverage like main.ts; tests pass a fake.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";

/** Where a drag of files over the window is. */
export type Drag =
  { type: "enter" } | { type: "leave" } | { type: "drop"; paths: string[] };

export interface Platform {
  /** PDF files picked by the user; none if cancelled. */
  pickFiles(): Promise<string[]>;
  /** Folders picked by the user; none if cancelled. */
  pickFolders(): Promise<string[]>;
  /** Calls `handler` as files are dragged over the window; resolves to a
   * function that stops listening. */
  onDrag(handler: (drag: Drag) => void): Promise<() => void>;
}

function list(picked: string | string[] | null): string[] {
  if (picked === null) return [];
  return Array.isArray(picked) ? picked : [picked];
}

export const platform: Platform = {
  async pickFiles() {
    const filters = [{ name: "PDF documents", extensions: ["pdf"] }];
    return list(await open({ multiple: true, filters }));
  },
  async pickFolders() {
    return list(await open({ multiple: true, directory: true }));
  },
  onDrag(handler) {
    return getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "enter") handler({ type: "enter" });
      else if (payload.type === "leave") handler({ type: "leave" });
      else if (payload.type === "drop")
        handler({ type: "drop", paths: payload.paths });
    });
  },
};
