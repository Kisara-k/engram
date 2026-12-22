// Typed client for the Rust core. Mirrors src-tauri/src/commands/; nothing else calls invoke.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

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

export interface Settings {
  recent_vaults: string[];
  last_vault: string | null;
  vault_parent: string;
  appearance: Appearance;
  franziska_access: boolean;
}
export interface Appearance {
  base_tint: string;
  accent: string;
  solid: boolean;
}
export interface AppInfo {
  settings: Settings;
  ai_ready: boolean;
  vault: { root: string; name: string; notes: number } | null;
}

export interface NoteMeta {
  path: string;
  name: string;
  folder: string;
  kind: string;
  mtime: number;
  words: number;
  tags: string[];
  excerpt: string;
}
export interface Listing {
  notes: NoteMeta[];
  folders: string[];
  tags: { tag: string; count: number }[];
}
export interface NoteDoc {
  meta: NoteMeta;
  content: string;
  hash: string;
}
export interface LinkRef {
  path: string;
  name: string;
  kind: string;
  line: number;
  context: string;
}
export interface Outgoing {
  target: string;
  path: string | null;
  name: string;
  kind: string | null;
}
export interface Related {
  path: string;
  name: string;
  kind: string;
  score: number;
  reasons: string[];
  linked: boolean;
}
export interface Heading {
  level: number;
  text: string;
  line: number;
}
export interface Connections {
  backlinks: LinkRef[];
  outgoing: Outgoing[];
  mentions: LinkRef[];
  related: Related[];
  headings: Heading[];
}
export interface SearchHit {
  path: string;
  name: string;
  kind: string;
  snippet: string;
}
export interface GraphNode {
  id: string;
  name: string;
  kind: string;
  tags: string[];
  degree: number;
  missing: boolean;
}
export interface Graph {
  nodes: GraphNode[];
  edges: [string, string][];
}
export interface Health {
  unresolved: { target: string; sources: LinkRef[] }[];
  orphans: NoteMeta[];
  empty: NoteMeta[];
  untagged: NoteMeta[];
  stats: { notes: number; links: number; words: number; tags: number };
}
export type Importance = "high" | "low";
export type Relation = "supports" | "contradicts" | "example_of" | "applies_to";
export type Strength = "strong" | "medium" | "weak";
/** Where an idea goes; `note` is the path of an existing note. */
export type Place = { kind: "new" } | { kind: "add_to" | "covered"; note: string };
export interface ReviewLink {
  note: string;
  relation: Relation;
  strength: Strength;
  ticked: boolean;
}
export interface ReviewIdea {
  id: number;
  section: string;
  title: string;
  body: string;
  examples: string[];
  actions: string[];
  quote: string | null;
  tags: string[];
  concepts: string[];
  importance: Importance;
  rank: number;
  reason: string;
  place: Place;
  links: ReviewLink[];
  ticked: boolean;
  /** Paths of the notes close to this idea: the choices offered for its place. */
  candidates: string[];
}
export interface ReviewReport {
  source: string;
  new_notes: string[];
  added_to: string[];
  concepts_created: string[];
  links: number;
}
/** What was found in a source, named by the id of its request. */
export interface Review {
  id: number;
  request_state: RequestState;
  title: string;
  author: string | null;
  kind: string;
  instruction: string;
  sections: { title: string; summary: string; error: string | null }[];
  ideas: ReviewIdea[];
  status: "open" | "applied" | "discarded";
  report: ReviewReport | null;
  counts: { ideas: number; high: number; ticked: number; links: number };
}
export interface IdeaPatch {
  id: number;
  ticked?: boolean;
  importance?: Importance;
  title?: string;
  body?: string;
  examples?: string[];
  actions?: string[];
  place?: Place;
  links?: ReviewLink[];
}
export interface ReviewPatch {
  ideas?: IdeaPatch[];
  tick_all?: boolean;
}
export interface Answer {
  answer: string;
  sources: { path: string; name: string; kind: string }[];
}
export interface Suggestion {
  path: string;
  name: string;
  reason: string;
}

export type RequestState =
  "waiting" | "running" | "needs_answer" | "needs_review" | "done" | "failed" | "cancelled";
export interface RequestOptions {
  review?: "auto" | "ask" | "skip";
  preset?: string;
}
export interface Question {
  id: string;
  text: string;
  kind: "fact" | "choice" | "approval";
  options: string[];
  answer: string | null;
}
/** A request to the Assistant. */
export interface AssistantRequest {
  id: number;
  text: string;
  user_words: string;
  origin: "user" | "franziska";
  files: string[];
  options: { review: "auto" | "ask" | "skip"; preset: string | null };
  state: RequestState;
  progress: string[];
  steps_done: number;
  answer: string | null;
  notes_used: string[];
  summary: string | null;
  /** The history requests that hold its changes: the settings' and the vault's. */
  history_ids: number[];
  changes: number;
  undone: number;
  question: Question | null;
  review_ref: string | null;
  error: AppError | null;
  created: string;
  updated: string;
}

export type ChangeOrigin = "user" | "app_ai" | "franziska";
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

/** `source` is "app" for Engram's own writes and "disk" for changes seen by the file watcher. */
export interface VaultChange {
  paths: string[];
  full: boolean;
  source: "app" | "disk";
}
export interface SettingsChange {
  fields: string[];
  source: "app";
}
/** The Assistant or Franziska asks the window to show something. */
export interface OpenInApp {
  what: "note" | "history" | "settings" | "request" | "review";
  path: string | null;
}

export const api = {
  start: () => invoke<AppInfo>("app_start"),
  vaultOpen: (path: string) => invoke<AppInfo>("vault_open", { path }),
  vaultCreate: (path: string) => invoke<AppInfo>("vault_create", { path }),
  vaultClose: () => invoke<AppInfo>("vault_close"),
  list: () => invoke<Listing>("notes_list"),
  read: (path: string) => invoke<NoteDoc>("note_read", { path }),
  save: (path: string, content: string, baseHash: string | null) =>
    invoke<NoteDoc>("note_save", { path, content, baseHash }),
  create: (folder: string, name: string, opts: { template?: string; content?: string } = {}) =>
    invoke<string>("note_create", { folder, name, template: opts.template, content: opts.content }),
  rename: (from: string, to: string) =>
    invoke<{ path: string; updated: string[] }>("note_rename", { from, to }),
  remove: (path: string) => invoke<string>("note_delete", { path }),
  append: (path: string, text: string) => invoke<void>("note_append", { path, text }),
  folderCreate: (path: string) => invoke<void>("folder_create", { path }),
  folderRename: (from: string, to: string) => invoke<void>("folder_rename", { from, to }),
  folderDelete: (path: string) => invoke<void>("folder_delete", { path }),
  daily: () => invoke<string>("daily_note"),
  search: (query: string, limit = 30) => invoke<SearchHit[]>("search", { query, limit }),
  connections: (path: string) => invoke<Connections>("connections", { path }),
  graph: () => invoke<Graph>("graph"),
  health: () => invoke<Health>("health"),
  resolve: (target: string, from: string) => invoke<string | null>("resolve_link", { target, from }),
  settingsSet: (patch: Partial<Pick<Settings, "appearance" | "vault_parent">>) =>
    invoke<AppInfo>("settings_set", { patch }),
  /** Why Franziska cannot reach Engram although she is allowed to (`link`). */
  franziskaStatus: () => invoke<string | null>("franziska_status"),
  franziskaAccessSet: (allowed: boolean) => invoke<AppInfo>("franziska_access_set", { allowed }),
  modelsUi: (cmd: string, args: object) => invoke<unknown>("models_ui", { cmd, args }),
  attachText: (title: string, text: string) => invoke<string>("attach_text", { title, text }),
  reviewGet: (id: number) => invoke<Review>("review_get", { id }),
  reviewUpdate: (id: number, patch: ReviewPatch) => invoke<Review>("review_update", { id, patch }),
  reviewApply: (id: number) => invoke<Review>("review_apply", { id }),
  reviewDiscard: (id: number) => invoke<Review>("review_discard", { id }),
  ask: (id: string, question: string, history: [string, string][]) =>
    invoke<Answer>("ask", { id, question, history }),
  askCancel: (id: string) => invoke<void>("ask_cancel", { id }),
  suggest: (path: string) => invoke<Suggestion[]>("suggest_connections", { path }),
  supportedSources: () => invoke<string[]>("supported_sources"),
  requestSubmit: (text: string, files: string[] = [], options: RequestOptions = {}) =>
    invoke<AssistantRequest>("request_submit", { text, files, options }),
  requestsList: (limit: number) => invoke<AssistantRequest[]>("requests_list", { limit }),
  requestGet: (id: number) => invoke<AssistantRequest>("request_get", { id }),
  requestAnswer: (id: number, questionId: string, answer: string) =>
    invoke<AssistantRequest>("request_answer", { id, questionId, answer }),
  requestCancel: (id: number) => invoke<AssistantRequest>("request_cancel", { id }),
  requestRetry: (id: number) => invoke<AssistantRequest>("request_retry", { id }),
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

export const events = {
  vaultChanged: (fn: (e: VaultChange) => void): Promise<UnlistenFn> =>
    listen<VaultChange>("vault-changed", (e) => fn(e.payload)),
  settingsChanged: (fn: (e: SettingsChange) => void): Promise<UnlistenFn> =>
    listen<SettingsChange>("settings-changed", (e) => fn(e.payload)),
  askDelta: (fn: (e: { id: string; text: string }) => void): Promise<UnlistenFn> =>
    listen<{ id: string; text: string }>("ask-delta", (e) => fn(e.payload)),
  historyChanged: (fn: () => void): Promise<UnlistenFn> => listen("history-changed", () => fn()),
  requestsChanged: (fn: () => void): Promise<UnlistenFn> => listen("requests-changed", () => fn()),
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
