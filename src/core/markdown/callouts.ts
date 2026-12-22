// Obsidian callouts: `> [!type]+ Title`. Thirteen types and their aliases; an unknown name is drawn
// as a note.

export const CALLOUT_TYPES = [
  "note",
  "abstract",
  "info",
  "todo",
  "tip",
  "success",
  "question",
  "warning",
  "failure",
  "danger",
  "bug",
  "example",
  "quote",
] as const;

export type CalloutType = (typeof CALLOUT_TYPES)[number];

export const CALLOUT_ALIASES: Readonly<Record<string, CalloutType>> = {
  summary: "abstract",
  tldr: "abstract",
  hint: "tip",
  important: "tip",
  check: "success",
  done: "success",
  help: "question",
  faq: "question",
  caution: "warning",
  attention: "warning",
  fail: "failure",
  missing: "failure",
  error: "danger",
  cite: "quote",
};

export function calloutType(name: string): CalloutType {
  const lower = name.trim().toLowerCase();
  if ((CALLOUT_TYPES as readonly string[]).includes(lower)) return lower as CalloutType;
  return CALLOUT_ALIASES[lower] ?? "note";
}

export interface CalloutHeader {
  type: CalloutType;
  /** The type as written. */
  name: string;
  /** Null for a callout that cannot be folded; "closed" for `-`. */
  fold: "open" | "closed" | null;
  /** The title as written (Markdown), or the type's name capitalised when none is written. */
  title: string;
  ownTitle: boolean;
  /** Length of `[!type]` with its fold mark. */
  markerLength: number;
}

export const CALLOUT_MARKER = /^\[!([^\]\n]+)\]([+-]?)/;

/** `line` is the first line of a quote with the `>` markers removed. */
export function parseCalloutHeader(line: string): CalloutHeader | null {
  const found = CALLOUT_MARKER.exec(line);
  if (!found) return null;
  const [marker, name, sign] = found;
  const written = line.slice(marker.length).trim();
  return {
    type: calloutType(name),
    name,
    fold: sign === "+" ? "open" : sign === "-" ? "closed" : null,
    title: written || name.charAt(0).toUpperCase() + name.slice(1).toLowerCase(),
    ownTitle: written !== "",
    markerLength: marker.length,
  };
}
