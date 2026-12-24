// Settings and the connection to Franziska. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppInfo } from "./app";

export interface Settings {
  location: string | null;
  appearance: Appearance;
  franziska_access: boolean;
  graph_groups: GraphGroup[];
}
/** Notes the graph shows in one colour: those with a tag or of a type. */
export interface GraphGroup {
  kind: "tag" | "type";
  value: string;
  color: string;
}
/** What the Assistant and Franziska see of the look; the window reads theme-kit's own state. */
export interface Appearance {
  base_tint: string;
  accent: string;
  solid: boolean;
}

export interface SettingsChange {
  fields: string[];
  source: "app";
}

export const settingsApi = {
  settingsSet: (patch: Partial<Pick<Settings, "graph_groups">>) => invoke<AppInfo>("settings_set", { patch }),
  /** Why Franziska cannot reach Engram although she is allowed to (`link`). */
  franziskaStatus: () => invoke<string | null>("franziska_status"),
  franziskaAccessSet: (allowed: boolean) => invoke<AppInfo>("franziska_access_set", { allowed }),
};

export const settingsEvents = {
  settingsChanged: (fn: (e: SettingsChange) => void): Promise<UnlistenFn> =>
    listen<SettingsChange>("settings-changed", (e) => fn(e.payload)),
};
