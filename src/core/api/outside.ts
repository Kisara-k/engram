// Engram outside its main window: capture, closing and quitting, the tray and "Send to".
// Part of the typed client in ./index.ts; mirrors commands/{capture,leave,tray}.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppInfo } from "./app";

/** What closing the window or quitting asks of it. */
export type Leaving = "ask" | "hide" | "quit";

/** Files "Send to" handed over, or none when only Add a source was asked for. */
export interface Handed {
  files: string[];
  /** Things handed over that are no files. */
  left_out: number;
}

export const outsideApi = {
  /** The clipboard's text, to be offered; null when there is none or it is marked as private. */
  clipboardOffer: () => invoke<string | null>("clipboard_offer"),
  captureHide: () => invoke<void>("capture_hide"),
  /** Why the shortcut in the settings does not work; null when it does. */
  captureShortcutProblem: () => invoke<string | null>("capture_shortcut_problem"),
  captureShortcutSet: (shortcut: string) => invoke<AppInfo>("capture_shortcut_set", { shortcut }),
  /** Says that the window takes care of leaving; without it Engram does not wait. */
  leaveHeard: () => invoke<void>("leave_heard"),
  /** Everything is written: ends Engram, or hides the window. */
  leaveGo: (quit: boolean) => invoke<void>("leave_go", { quit }),
  leaveStay: () => invoke<void>("leave_stay"),
  sourceHanded: () => invoke<Handed | null>("source_handed"),
  sendToGet: () => invoke<boolean>("send_to_get"),
  sendToSet: (on: boolean) => invoke<boolean>("send_to_set", { on }),
};

export const outsideEvents = {
  captureShown: (fn: () => void): Promise<UnlistenFn> => listen("capture-shown", () => fn()),
  leaving: (fn: (way: Leaving) => void): Promise<UnlistenFn> =>
    listen<Leaving>("leaving", (e) => fn(e.payload)),
  sourceHanded: (fn: () => void): Promise<UnlistenFn> => listen("source-handed", () => fn()),
};
