// Settings and the connection to Franziska. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { withShim, type BrainInfo } from "./app";

export interface Settings {
  location: string | null;
  /** These two are filled by the shim in `app.ts`, for the screens that still read them. */
  recent_vaults: string[];
  vault_parent: string;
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
  settingsSet: (patch: Partial<Pick<Settings, "appearance" | "graph_groups">>) =>
    invoke<BrainInfo>("settings_set", { patch }).then(withShim),
  /** Why Franziska cannot reach Engram although she is allowed to (`link`). */
  franziskaStatus: () => invoke<string | null>("franziska_status"),
  franziskaAccessSet: (allowed: boolean) =>
    invoke<BrainInfo>("franziska_access_set", { allowed }).then(withShim),
};

export const settingsEvents = {
  settingsChanged: (fn: (e: SettingsChange) => void): Promise<UnlistenFn> =>
    listen<SettingsChange>("settings-changed", (e) => fn(e.payload)),
};
