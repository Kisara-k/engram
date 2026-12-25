// Change history and undo. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type ChangeOrigin = "user" | "app_ai" | AgentOrigin;
/** A connected agent, by the name it gave; `agent` when it gave none. */
export type AgentOrigin = "agent" | `agent:${string}`;
export interface ChangeTarget {
  kind: string;
  id: string;
}
/** Ids of settings changes and their requests are negative. */
export interface ChangeRow {
  id: number;
  request: number | null;
  at: string;
  origin: ChangeOrigin;
  target: ChangeTarget;
  label: string;
  created: boolean;
  deleted: boolean;
  moved_from: string | null;
  undoes: number | null;
  undone_by: number | null;
  depends_on: number | null;
  erased: boolean;
}
export interface RequestRow {
  id: number;
  at: string;
  origin: ChangeOrigin;
  text: string;
  state: { state: "open" | "done" | "stopped"; reason?: string };
  changes: number;
  undone: number;
}
export interface NoteVersion {
  change: number;
  at: string;
  origin: ChangeOrigin;
  label: string;
  content: string | null;
  erased: boolean;
  found: boolean;
}
/** Both sides edited the same passage; `null` means the item does not exist on that side. */
export interface UndoConflict {
  change: number;
  target: ChangeTarget;
  current: string | null;
  wanted: string | null;
}
export interface UndoOutcome {
  request: number;
  undone: number[];
  conflicts: UndoConflict[];
}
export interface HistoryQuery {
  request?: number;
  target?: ChangeTarget;
  before?: number;
  limit?: number;
}

export const historyApi = {
  historyRequests: (limit: number) => invoke<RequestRow[]>("history_requests", { limit }),
  historyChanges: (query: HistoryQuery) => invoke<ChangeRow[]>("history_changes", { query }),
  historyVersions: (path: string) => invoke<NoteVersion[]>("history_versions", { path }),
  historyUndoChange: (id: number) => invoke<UndoOutcome>("history_undo_change", { id }),
  historyUndoRequest: (id: number) => invoke<UndoOutcome>("history_undo_request", { id }),
  historyUndoSome: (ids: number[]) => invoke<UndoOutcome>("history_undo_some", { ids }),
  historyRestore: (path: string, changeId: number) =>
    invoke<UndoOutcome>("history_restore", { path, changeId }),
  historyResolve: (conflict: UndoConflict, keep: "current" | "wanted") =>
    invoke<void>("history_resolve", { conflict, keep }),
  historyErase: (changeId: number, confirmed: boolean) =>
    invoke<void>("history_erase", { changeId, confirmed }),
};

export const historyEvents = {
  historyChanged: (fn: () => void): Promise<UnlistenFn> => listen("history-changed", () => fn()),
};
