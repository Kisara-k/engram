// The one location: first-run setup and moving it. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppInfo } from "./app";

/** Files copied so far while the location moves. */
export interface BrainMoveProgress {
  done: number;
  total: number;
}

export const brainApi = {
  brainSetup: (path: string) => invoke<AppInfo>("brain_setup", { path }),
  brainMove: (path: string) => invoke<AppInfo>("brain_move", { path }),
};

export const brainEvents = {
  brainMove: (fn: (e: BrainMoveProgress) => void): Promise<UnlistenFn> =>
    listen<BrainMoveProgress>("brain-move", (e) => fn(e.payload)),
};
