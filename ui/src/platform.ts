// What the UI needs from the desktop: native pickers and dropped files.
// Thin glue over Tauri, excluded from coverage like main.ts; tests pass a fake.
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";

/** Where a drag of files over the window is, in CSS pixels from the
 * window's top left corner. */
export type Drag =
  | { type: "over"; x: number; y: number }
  | { type: "leave" }
  | { type: "drop"; x: number; y: number; paths: string[] };

export interface Platform {
  /** PDF files picked by the user; none if cancelled. */
  pickFiles(): Promise<string[]>;
  /** Folders picked by the user; none if cancelled. */
  pickFolders(): Promise<string[]>;
  /** Calls `handler` as files are dragged over the window; resolves to a
   * function that stops listening. */
  onDrag(handler: (drag: Drag) => void): Promise<() => void>;
  /** Puts the window in full screen, or out of it. */
  toggleFullscreen(): Promise<void>;
  /** Takes the window out of full screen, if it is in. */
  leaveFullscreen(): Promise<void>;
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
      if (payload.type === "leave") return handler({ type: "leave" });
      // Tauri gives physical pixels; the page lays out in CSS pixels.
      const { x, y } = payload.position.toLogical(window.devicePixelRatio);
      if (payload.type === "drop")
        handler({ type: "drop", x, y, paths: payload.paths });
      else handler({ type: "over", x, y });
    });
  },
  async toggleFullscreen() {
    const window = getCurrentWindow();
    await window.setFullscreen(!(await window.isFullscreen()));
  },
  async leaveFullscreen() {
    await getCurrentWindow().setFullscreen(false);
  },
};
