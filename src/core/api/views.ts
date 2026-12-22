// Table views over `.base` files. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { ItemDoc } from "./items";
import type { PropType, PropValue } from "./properties";

/** `status`, `note.status`, `file.name`, `formula.x`. */
export type PropId = string;
export type Filter = string | { and: Filter[] } | { or: Filter[] } | { not: Filter[] };
export type Direction = "ASC" | "DESC";
export interface BaseDef {
  /** Of the whole file. */
  filters: Filter | null;
  properties: Record<PropId, { displayName?: string }>;
  views: ViewDef[];
  /** Top-level keys kept untouched, for display only. */
  kept: string[];
}
export interface ViewDef {
  /** Place in the file's `views` when read; -1 for a view not yet saved. */
  index: number;
  /** "table" or "cards"; anything else has `supported` false. */
  type: string;
  supported: boolean;
  name: string;
  filters: Filter | null;
  /** The columns, in order. */
  order: PropId[];
  sort: { property: PropId; direction: Direction }[];
  groupBy: { property: PropId; direction: Direction } | null;
  limit: number | null;
  columnSize: Record<PropId, number>;
}
export interface ViewResult {
  view: number;
  columns: Column[];
  groups: Group[];
  total: number;
  /** Expressions that cannot be evaluated; when not empty, `groups` is empty. */
  unsupported: string[];
}
export interface Column {
  id: PropId;
  label: string;
  type: PropType | "file" | "unsupported";
  editable: boolean;
  width: number | null;
}
export interface Group {
  key: PropValue | null;
  label: string;
  count: number;
  rows: Row[];
}
export interface Row {
  path: string;
  name: string;
  kind: string;
  /** `cells[i]` belongs to `columns[i]`; null is empty. */
  cells: (PropValue | null)[];
}
export type ViewSource = { tag: string } | { type: string } | { folder: string };

export const viewsApi = {
  viewDef: (path: string) => invoke<BaseDef>("view_def", { path }),
  viewQuery: (path: string, view: number, def: ViewDef | null = null) =>
    invoke<ViewResult>("view_query", { path, view, def }),
  viewSave: (path: string, def: BaseDef, baseHash: string | null) =>
    invoke<ItemDoc>("view_save", { path, def, baseHash }),
  viewCreateFrom: (source: ViewSource) => invoke<string>("view_create_from", { source }),
};
