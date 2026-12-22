// The one location: first-run setup and moving it. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { withShim, type BrainInfo } from "./app";

/** Files copied so far while the location moves. */
export interface BrainMoveProgress {
  done: number;
  total: number;
}

export const brainApi = {
  brainSetup: (path: string) => invoke<BrainInfo>("brain_setup", { path }).then(withShim),
  brainMove: (path: string) => invoke<BrainInfo>("brain_move", { path }).then(withShim),
};

export const brainEvents = {
  brainMove: (fn: (e: BrainMoveProgress) => void): Promise<UnlistenFn> =>
    listen<BrainMoveProgress>("brain-move", (e) => fn(e.payload)),
};
