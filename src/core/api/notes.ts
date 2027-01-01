// Notes, folders and vault changes. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ItemMeta } from "./items";
import type { Property } from "./properties";

export interface NoteMeta {
  path: string;
  name: string;
  folder: string;
  kind: string;
  mtime: number;
  words: number;
  tags: string[];
  aliases: string[];
  excerpt: string;
  /** One of the user's own. False for what only serves another: a source's text and the ingest log. */
  item: boolean;
  /** A newer idea took its place (`superseded_by`). */
  replaced?: boolean;
}
export interface Listing {
  notes: NoteMeta[];
  folders: string[];
  tags: { tag: string; count: number }[];
  /** Canvases. Always sent by the core. */
  files: ItemMeta[];
}
export interface NoteDoc {
  meta: NoteMeta;
  content: string;
  hash: string;
  properties: Property[];
  /** The frontmatter is not valid YAML: shown as written, never rewritten. */
  frontmatter_broken: boolean;
}

/** A heading's section or a block. `line` is the file line it starts on. */
export interface NoteSection {
  text: string;
  line: number | null;
  found: boolean;
}

/** `source` is "app" for Engram's own writes and "disk" for changes seen by the file watcher. */
export interface VaultChange {
  paths: string[];
  full: boolean;
  source: "app" | "disk";
}

export const notesApi = {
  list: () => invoke<Listing>("notes_list"),
  read: (path: string) => invoke<NoteDoc>("note_read", { path }),
  save: (path: string, content: string, baseHash: string | null) =>
    invoke<NoteDoc>("note_save", { path, content, baseHash }),
  create: (folder: string, name: string, opts: { template?: string; content?: string } = {}) =>
    invoke<string>("note_create", { folder, name, template: opts.template, content: opts.content }),
  rename: (from: string, to: string) =>
    invoke<{ path: string; updated: string[] }>("note_rename", { from, to }),
  /** Changes a note's text outside its editor; `text` says it in the history. Like `remove`, gives the
   * number of the request, to undo it. */
  change: (path: string, content: string, baseHash: string, text: string) =>
    invoke<number | null>("note_change", { path, content, baseHash, text }),
  remove: (path: string) => invoke<number | null>("note_delete", { path }),
  append: (path: string, text: string) => invoke<void>("note_append", { path, text }),
  folderCreate: (path: string) => invoke<void>("folder_create", { path }),
  folderRename: (from: string, to: string) => invoke<void>("folder_rename", { from, to }),
  folderDelete: (path: string) => invoke<void>("folder_delete", { path }),
  /** `anchor` is `Heading`, `Heading#Sub` or `^id`; `limit` counts characters. */
  section: (path: string, anchor: string | null, limit: number) =>
    invoke<NoteSection>("note_section", { path, anchor, limit }),
  daily: () => invoke<string>("daily_note"),
};

export const notesEvents = {
  vaultChanged: (fn: (e: VaultChange) => void): Promise<UnlistenFn> =>
    listen<VaultChange>("vault-changed", (e) => fn(e.payload)),
};
