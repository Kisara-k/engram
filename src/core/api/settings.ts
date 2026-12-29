// Settings and the connection for agents. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppInfo } from "./app";

export interface Settings {
  location: string | null;
  appearance: Appearance;
  agent_access: boolean;
  /** Whether closing the window leaves Engram in the tray; null until the owner was asked. */
  keep_running: boolean | null;
  /** Whether Windows tells of finished work while Engram is not in front. */
  notify_finished: boolean;
  /** Opens the capture window from any program. */
  capture_shortcut: string;
  graph_groups: GraphGroup[];
  /** The kinds of notes beside source, idea, concept, note and board. */
  kinds: KindDef[];
  source_types: SourceType[];
}
export interface KindDef {
  name: string;
  /** The name of its folder and list. */
  plural: string;
  /** What Engram looks for. */
  about: string;
}
export interface SourceType {
  name: string;
  /** How it is to be read. */
  about: string;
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
  settingsSet: (
    patch: Partial<
      Pick<Settings, "graph_groups" | "kinds" | "source_types" | "keep_running" | "notify_finished">
    >,
  ) => invoke<AppInfo>("settings_set", { patch }),
  /** Why a connected agent cannot reach Engram although it is allowed to (`link`). */
  agentStatus: () => invoke<string | null>("agent_status"),
  agentAccessSet: (allowed: boolean) => invoke<AppInfo>("agent_access_set", { allowed }),
};

export const settingsEvents = {
  settingsChanged: (fn: (e: SettingsChange) => void): Promise<UnlistenFn> =>
    listen<SettingsChange>("settings-changed", (e) => fn(e.payload)),
};
