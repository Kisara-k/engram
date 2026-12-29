// What "Find or ask" lists for the words typed: recent items when there are none; else items by name,
// alias and text grouped by kind, with topics among them, then places, a new note and the question.
import type { Listing, SearchHit } from "../core/api";
import type { Kind } from "../core/api/knowledge";
import { pluralOf } from "../core/kinds";
import { isBoard, type Place } from "../core/store";
import { fuzzyRank, titleOf } from "../core/text";

export type FindAction =
  | { do: "open"; path: string }
  | { do: "topic"; topic: string }
  | { do: "go"; place: Place }
  | { do: "journal" }
  | { do: "settings" }
  | { do: "create"; name: string }
  /** Switches between everything and the library's texts; the words typed stay. */
  | { do: "scope"; library: boolean }
  | { do: "passage"; path: string; anchor?: string }
  | { do: "ask"; text: string };

export interface FindRow {
  key: string;
  /** The heading the row stands under; "" for the rows at the end. */
  group: string;
  label: string;
  /** Set for an item or a topic: its dot. */
  kind?: Kind;
  /** A quiet note beside the name: the alias that matched, or the count of a topic. */
  hint?: string;
  /** Text around a match, with the search marks. */
  snippet?: string;
  action: FindAction;
}

const GROUPS: Record<string, string> = {
  idea: "Ideas",
  source: "Sources",
  concept: "Concepts",
  question: "Questions",
  note: "Notes",
  journal: "Journal",
  board: "Boards",
  topic: "Topics",
};

const PLACES: [string, FindAction][] = [
  ["Home", { do: "go", place: { at: "home" } }],
  ["Assistant", { do: "go", place: { at: "assistant" } }],
  ["Sources", { do: "go", place: { at: "collection", kind: "source" } }],
  ["Ideas", { do: "go", place: { at: "collection", kind: "idea" } }],
  ["Topics", { do: "go", place: { at: "topics" } }],
  ["Action steps", { do: "go", place: { at: "actions" } }],
  ["Notes", { do: "go", place: { at: "collection", kind: "note" } }],
  ["Boards", { do: "go", place: { at: "collection", kind: "board" } }],
  ["Graph", { do: "go", place: { at: "graph" } }],
  ["Add a source", { do: "go", place: { at: "add_source" } }],
  ["History", { do: "go", place: { at: "history" } }],
  ["Health", { do: "go", place: { at: "health" } }],
  ["Settings", { do: "settings" }],
  ["Today's journal entry", { do: "journal" }],
];

const PER_GROUP = 6;
const RECENT = 8;
/** Below every match of a name: found in the text only. */
const IN_TEXT = 6;

interface Candidate {
  row: FindRow;
  rank: number;
  changed: number;
}

export interface Item {
  path: string;
  name: string;
  /** The name as the app shows it. */
  title: string;
  kind: Kind;
  aliases: string[];
  changed: number;
}

/** The user's notes, as they can be picked by name. */
export const noteItems = (listing: Listing): Item[] =>
  listing.notes
    .filter((n) => n.item)
    .map((n) => ({
      path: n.path,
      name: n.name,
      title: titleOf(n.name, n.kind),
      kind: n.kind as Kind,
      aliases: n.aliases,
      changed: n.mtime,
    }));

/** Everything that can be opened by name: the notes and the boards. */
const items = (listing: Listing): Item[] => [
  ...noteItems(listing),
  ...listing.files
    .filter((f) => isBoard(f.path))
    .map((f) => ({
      path: f.path,
      name: f.name,
      title: f.name,
      kind: "board" as const,
      aliases: [],
      changed: f.mtime,
    })),
];

/** How well an item answers to the words typed, lower is better; `hint` names the alias that did. */
export function matchItem(q: string, item: Item): { rank: number; hint?: string } | null {
  const byName = fuzzyRank(q, item.name) ?? Infinity;
  // A written-out date or an alias counts when the words stand in it, not letter by letter.
  const inside = (text: string) => {
    const rank = fuzzyRank(q, text) ?? Infinity;
    return rank < 5 ? rank : Infinity;
  };
  const own = Math.min(byName, inside(item.title));
  const alias = item.aliases
    .map((a) => ({ a, rank: inside(a) }))
    .sort((a, b) => a.rank - b.rank)
    .at(0);
  if (alias && alias.rank < own) return { rank: alias.rank, hint: `also ${alias.a}` };
  return own === Infinity ? null : { rank: own };
}

const rowOf = (item: Item, own: readonly string[]): FindRow => ({
  key: item.path,
  group: GROUPS[item.kind] ?? (own.includes(item.kind) ? pluralOf(item.kind) : "Notes"),
  label: item.title,
  kind: item.kind,
  action: { do: "open", path: item.path },
});

/** An excerpt as words: the marks of the Markdown around them are left out. */
export const plain = (snippet: string) =>
  snippet
    .replace(/\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/g, "$1")
    .replace(/(^|\s)(?:#{1,6}|>|-)(?=\s)/g, "$1")
    .replace(/\*\*|__|==|%%|`/g, "")
    .replace(/\s+/g, " ")
    .trim();

const scopeRow = (library: boolean): FindRow => ({
  key: "scope",
  group: "",
  label: library ? "Search the library" : "Search notes and ideas",
  action: { do: "scope", library },
});

/** The library's scope: the reading copies of the sources, each match at its passage. */
export function libraryRows(query: string, hits: readonly SearchHit[]): FindRow[] {
  const rows: FindRow[] = hits.map((hit) => ({
    key: hit.path,
    group: "Library",
    label: hit.name,
    snippet: plain(hit.snippet),
    action: { do: "passage", path: hit.path, anchor: hit.block ? `^${hit.block}` : undefined },
  }));
  return query.trim() && rows.length === 0
    ? [{ ...scopeRow(false), group: "Library" }]
    : [...rows, scopeRow(false)];
}

const askRow = (q: string): FindRow => ({
  key: "ask",
  group: "",
  label: q ? `Ask Engram: ${q}` : "Ask Engram",
  action: { do: "ask", text: q },
});

export function findRows(
  query: string,
  listing: Listing,
  recent: readonly string[],
  hits: readonly SearchHit[],
  /** The owner's kinds. */
  own: readonly string[] = [],
): FindRow[] {
  const itemRow = (item: Item) => rowOf(item, own);
  const q = query.trim();
  const all = items(listing);
  const byPath = new Map(all.map((i) => [i.path, i]));
  if (!q) {
    const opened = recent.flatMap((path) => byPath.get(path) ?? []);
    const shown = (opened.length > 0 ? opened : [...all].sort((a, b) => b.changed - a.changed)).slice(
      0,
      RECENT,
    );
    return [...shown.map((i) => ({ ...itemRow(i), group: "Recent" })), askRow("")];
  }

  const found: Candidate[] = [];
  const named = new Set<string>();
  for (const item of all) {
    const match = matchItem(q, item);
    if (!match) continue;
    named.add(item.path);
    found.push({ row: { ...itemRow(item), hint: match.hint }, rank: match.rank, changed: item.changed });
  }
  for (const { tag, count } of listing.tags) {
    const leaf = tag.slice(tag.lastIndexOf("/") + 1);
    const words = q.replace(/^#/, "");
    const rank = Math.min(fuzzyRank(words, tag) ?? Infinity, fuzzyRank(words, leaf) ?? Infinity);
    if (rank >= 5) continue;
    found.push({
      row: {
        key: `#${tag}`,
        group: GROUPS.topic,
        label: tag,
        kind: "topic",
        hint: count === 1 ? "1 note" : `${count} notes`,
        action: { do: "topic", topic: tag },
      },
      rank,
      changed: count,
    });
  }
  hits.forEach((hit, i) => {
    const item = byPath.get(hit.path);
    if (!item || named.has(hit.path)) return;
    const row = { ...itemRow(item), snippet: plain(hit.snippet) };
    found.push({ row, rank: IN_TEXT + i / 100, changed: 0 });
  });

  found.sort((a, b) => a.rank - b.rank || b.changed - a.changed);
  // The group with the best match comes first, so that the first row is the best one.
  const groups = new Map<string, FindRow[]>();
  for (const { row } of found) {
    const rows = groups.get(row.group) ?? [];
    if (rows.length < PER_GROUP) groups.set(row.group, [...rows, row]);
  }
  const out = [...groups.values()].flat();
  const lists = own.map((kind): [string, FindAction] => [
    pluralOf(kind),
    { do: "go", place: { at: "collection", kind } },
  ]);
  for (const [label, action] of [...PLACES, ...lists]) {
    const rank = fuzzyRank(q, label);
    if (rank !== null && rank < 5) out.push({ key: `go:${label}`, group: "Go to", label, action });
  }
  const lower = q.toLowerCase();
  const taken = all.some(
    (i) => i.name.toLowerCase() === lower || i.aliases.some((a) => a.toLowerCase() === lower),
  );
  out.push(scopeRow(true));
  // A briefing answers a question, not a single name.
  if (/\s/.test(q))
    out.push({
      key: "briefing",
      group: "",
      label: `Brief me on: ${q}`,
      action: { do: "go", place: { at: "briefing", question: q } },
    });
  if (!taken)
    out.push({ key: "create", group: "", label: `New note "${q}"`, action: { do: "create", name: q } });
  out.push(askRow(q));
  return out;
}
