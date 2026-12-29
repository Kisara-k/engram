// How one collection is arranged: kept per collection in the browser's storage, never in the brain.
import type { CollectionSpec, Column, Condition, Direction, PropValue } from "../../core/api";

/** Any other kind is the owner's and is arranged like ideas. */
const KNOWN = ["source", "idea", "concept", "question", "journal", "note", "board"];

export type Layout = "table" | "cards";
export type SortKey = CollectionSpec["sort"][number];

export interface Arrangement {
  layout: Layout;
  sort: SortKey[];
  group: CollectionSpec["group"];
  where: Condition[];
  /** Order and choice of columns; null is the kind's default. */
  columns: string[] | null;
  widths: Record<string, number>;
  wrap: string[];
  /** The quick filters that are on, by their id (`quick.ts`). */
  quick: string[];
  /** Ideas that a newer one replaced are shown too. */
  replaced: boolean;
}

/** Holds ideas: the ideas, one of the owner's kinds, or everything under a topic. */
export const holdsIdeas = (kind: string | null) => kind === null || kind === "idea" || !KNOWN.includes(kind);

const by = (property: string, direction: Direction): SortKey => ({ property, direction });

/** The defaults of docs/DESIGN.md "Sources, Ideas, Notes, Boards". */
export function defaults(spec: CollectionSpec): Arrangement {
  const base: Arrangement = {
    layout: spec.kind === "board" ? "cards" : "table",
    sort: [],
    group: null,
    where: [],
    columns: null,
    widths: {},
    wrap: [],
    quick: [],
    replaced: false,
  };
  // The group heading already says the kind.
  if (spec.kind === null) return { ...base, group: by("kind", "ASC"), columns: ["name", "tags", "changed"] };
  if (spec.kind === "source") return { ...base, sort: [by("created", "DESC")] };
  if (spec.kind === "idea" || !KNOWN.includes(spec.kind))
    return { ...base, sort: [by("importance", "ASC"), by("created", "DESC")] };
  // Notes before the journal.
  if (spec.kind === "note") return { ...base, group: by("kind", "DESC") };
  return base;
}

const keyOf = (spec: CollectionSpec) => `engram.collection.${spec.kind ?? "topic"}`;

export function load(spec: CollectionSpec): Arrangement {
  try {
    const kept = JSON.parse(localStorage.getItem(keyOf(spec)) ?? "null") as Partial<Arrangement> | null;
    return { ...defaults(spec), ...kept };
  } catch {
    return defaults(spec);
  }
}

export function keep(spec: CollectionSpec, arrangement: Arrangement) {
  try {
    localStorage.setItem(keyOf(spec), JSON.stringify(arrangement));
  } catch {
    // Without storage the arrangement lasts until the view is left.
  }
}

export type ValueType = "text" | "number" | "checkbox" | "date" | "datetime" | "list" | "tags";

const BUILT_IN: Record<string, ValueType> = {
  changed: "datetime",
  ideas: "number",
  connections: "number",
  independent_sources: "number",
  in_my_words: "checkbox",
};

export const typeOf = (column: Pick<Column, "id" | "type">): ValueType =>
  column.type === "built_in" ? (BUILT_IN[column.id] ?? "text") : column.type;

export type Op = Condition["op"];

export const OP_LABEL: Record<Op, string> = {
  contains: "contains",
  is: "is",
  is_not: "is not",
  gt: "is more than",
  lt: "is less than",
  before: "is before",
  after: "is after",
  empty: "is empty",
  not_empty: "is not empty",
};

export function opsFor(type: ValueType): Op[] {
  if (type === "number") return ["is", "gt", "lt", "empty", "not_empty"];
  if (type === "checkbox") return ["is", "empty", "not_empty"];
  if (type === "date" || type === "datetime") return ["before", "after", "is", "empty", "not_empty"];
  if (type === "list" || type === "tags") return ["contains", "empty", "not_empty"];
  return ["contains", "is", "is_not", "empty", "not_empty"];
}

export const needsValue = (op: Op) => op !== "empty" && op !== "not_empty";

export function valueFor(type: ValueType, text: string): PropValue {
  if (type === "number") return { type: "number", value: Number(text) };
  if (type === "checkbox") return { type: "checkbox", value: text === "true" };
  if (type === "date" || type === "datetime") return { type: "date", value: text };
  return { type: "text", value: type === "tags" ? text.replace(/^#/, "") : text };
}
