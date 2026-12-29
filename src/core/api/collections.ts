// Collections: a structured query over the knowledge. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { ItemRef, Kind } from "./knowledge";
import type { PropType, PropValue } from "./properties";

/** A property name, or `name`, `kind`, `folder`, `changed`, `ideas`, `connections`,
 * `independent_sources`, `in_my_words`, `all_topics`. */
export type PropId = string;
export type Direction = "ASC" | "DESC";
export interface Condition {
  property: PropId;
  op: "is" | "is_not" | "contains" | "gt" | "lt" | "before" | "after" | "empty" | "not_empty";
  value: PropValue | null;
}
export interface CollectionSpec {
  /** At least one of `kind` and `topic` is set. */
  kind: Kind | null;
  topic: string | null;
  source: string | null;
  /** Joined by "and". */
  where: Condition[];
  sort: { property: PropId; direction: Direction }[];
  group: { property: PropId; direction: Direction } | null;
  /** Null: the kind's defaults. */
  columns: PropId[] | null;
  limit: number | null;
}
export interface CollectionResult {
  columns: Column[];
  groups: Group[];
  total: number;
}
export interface Column {
  id: PropId;
  label: string;
  type: PropType | "built_in";
  editable: boolean;
}
export interface Group {
  key: PropValue | null;
  label: string;
  count: number;
  rows: Row[];
}
export interface Row {
  item: ItemRef;
  /** `cells[i]` belongs to `columns[i]`; null is empty. */
  cells: (PropValue | null)[];
}

export const collectionsApi = {
  collectionQuery: (spec: CollectionSpec) => invoke<CollectionResult>("collection_query", { spec }),
};
