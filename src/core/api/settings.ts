// Settings and the connection for agents. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppInfo } from "./app";

export interface Settings {
  location: string | null;
  appearance: Appearance;
  agent_access: boolean;
  graph_groups: GraphGroup[];
}
/** Notes the graph shows in one colour: those with a tag or of a type. */
export interface GraphGroup {
  kind: "tag" | "type";
  value: string;
  color: string;
}
/** What the Assistant and a connected agent see of the look; the window reads theme-kit's own state. */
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
  /** Why a connected agent cannot reach Engram although it is allowed to (`link`). */
  agentStatus: () => invoke<string | null>("agent_status"),
  agentAccessSet: (allowed: boolean) => invoke<AppInfo>("agent_access_set", { allowed }),
};

export const settingsEvents = {
  settingsChanged: (fn: (e: SettingsChange) => void): Promise<UnlistenFn> =>
    listen<SettingsChange>("settings-changed", (e) => fn(e.payload)),
};
