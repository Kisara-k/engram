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

/** What the core answers. */
export interface BrainInfo {
  settings: Settings;
  ai_ready: boolean;
  /** The second brain; `null` until it is set up, or while its folder is not there. */
  brain: { root: string; notes: number } | null;
  /** The folder first run proposes. */
  proposed_location: string;
}

/** With what the screens from before the one location read. Goes when the new shell lands. */
export interface AppInfo extends BrainInfo {
  vault: { root: string; name: string; notes: number } | null;
}

export function withShim(info: BrainInfo): AppInfo {
  const { brain } = info;
  return {
    ...info,
    settings: {
      ...info.settings,
      recent_vaults: [],
      vault_parent: info.proposed_location.replace(/[\\/][^\\/]*$/, ""),
    },
    vault: brain && { ...brain, name: brain.root.split(/[\\/]/).pop() || brain.root },
  };
}

/** The Assistant or Franziska asks the window to show something. */
export interface OpenInApp {
  what: "note" | "history" | "settings" | "request" | "review";
  path: string | null;
}

const setUp = (path: string) => invoke<BrainInfo>("brain_setup", { path }).then(withShim);

export const appApi = {
  start: () => invoke<BrainInfo>("app_start").then(withShim),
  // The old first screen and "Switch vault", until the new shell replaces them.
  vaultOpen: setUp,
  vaultCreate: setUp,
  vaultClose: (): Promise<AppInfo> =>
    Promise.reject<AppInfo>({
      kind: "invalid",
      message: "There is one second brain. Its location is moved, not closed.",
    }),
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
