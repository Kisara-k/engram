// App start, errors and event subscription. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Settings } from "./settings";

export interface AppError {
  kind: string;
  message: string;
}

export function errorMessage(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as AppError).message);
  return String(e);
}

export function errorKind(e: unknown): string {
  return e && typeof e === "object" && "kind" in e ? String((e as AppError).kind) : "unknown";
}

export interface AppInfo {
  settings: Settings;
  ai_ready: boolean;
  /** The second brain; `null` until it is set up, or while its folder is not there. */
  brain: { root: string; notes: number } | null;
  /** The folder first run proposes. */
  proposed_location: string;
}

/** The Assistant or a connected agent asks the window to show something. */
export interface OpenInApp {
  what: "note" | "history" | "settings" | "request" | "review";
  path: string | null;
}

export const appApi = {
  start: () => invoke<AppInfo>("app_start"),
};

export const appEvents = {
  openInApp: (fn: (e: OpenInApp) => void): Promise<UnlistenFn> =>
    listen<OpenInApp>("open-in-app", (e) => fn(e.payload)),
};

/** Subscribes for the life of a component. */
export function subscribe(start: Promise<UnlistenFn>): () => void {
  let stop: UnlistenFn | undefined;
  let live = true;
  void start.then((unlisten) => {
    if (live) stop = unlisten;
    else unlisten();
  });
  return () => {
    live = false;
    stop?.();
  };
}
