// What "Find or ask" lists for the words typed: recent items when there are none; else the best
// matches by name, alias, heading and text, the rest by kind, the texts of sources, then places and
// actions, a new note and the question. Names are matched here, at once; texts come from the index.
import type { Listing, SearchHit } from "../core/api";
import type { Kind } from "../core/api/knowledge";
import { pluralOf } from "../core/kinds";
import { isBoard, kindLabel, type Place } from "../core/store";
import { titleOf } from "../core/text";
import { fit } from "./match";

export type FindAction =
  | { do: "open"; path: string }
  | { do: "topic"; topic: string }
  | { do: "go"; place: Place }
  | { do: "journal" | "settings" | "new_note" | "undo" | "shortcuts" }
  | { do: "create"; name: string }
  /** Shows everything again; the words typed stay. */
  | { do: "everything" }
  | { do: "passage"; path: string; anchor?: string }
  | { do: "ask"; text: string };

export interface FindRow {
  key: string;
  /** The heading the row stands under; "" for the rows at the end. */
  group: string;
  label: string;
  /** The label with the search marks around the words that matched. */
  marked?: string;
  /** Set for an item or a topic: its dot. */
  kind?: Kind;
  /** A quiet word at the end of the row: its kind, or the count of a topic. */
  hint?: string;
  /** Why it was found when the name does not say it, with the search marks. */
  why?: string;
  /** Where that stands: a heading, or "also" for an alias. */
  within?: string;
  replaced?: boolean;
  action: FindAction;
}

/** One kind the list can be narrowed to, by its chip or by typing its name and a colon. */
export interface Filter {
  id: string;
  label: string;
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
  text: "Source texts",
};

interface Command {
  label: string;
  action: FindAction;
  /** Other words it is found by. */
  words?: string[];
}

const PLACES: Command[] = [
  { label: "Home", action: { do: "go", place: { at: "home" } }, words: ["Start"] },
  { label: "Assistant", action: { do: "go", place: { at: "assistant" } }, words: ["Chat"] },
  { label: "Sources", action: { do: "go", place: { at: "collection", kind: "source" } }, words: ["Library"] },
  { label: "Ideas", action: { do: "go", place: { at: "collection", kind: "idea" } } },
  { label: "Topics", action: { do: "go", place: { at: "topics" } }, words: ["Tags"] },
  { label: "Action steps", action: { do: "go", place: { at: "actions" } }, words: ["Tasks", "To do"] },
  { label: "Decisions", action: { do: "go", place: { at: "decisions" } }, words: ["Decide"] },
  { label: "Notes", action: { do: "go", place: { at: "collection", kind: "note" } } },
  { label: "Boards", action: { do: "go", place: { at: "collection", kind: "board" } }, words: ["Canvas"] },
  { label: "Graph", action: { do: "go", place: { at: "graph" } }, words: ["Map"] },
  { label: "History", action: { do: "go", place: { at: "history" } }, words: ["Changes"] },
  { label: "Health", action: { do: "go", place: { at: "health" } }, words: ["Broken links"] },
  { label: "Settings", action: { do: "settings" }, words: ["Options", "Preferences"] },
];

const ACTIONS: Command[] = [
  {
    label: "Add a source",
    action: { do: "go", place: { at: "add_source" } },
    words: ["Import a file", "New source", "Upload"],
  },
  { label: "New note", action: { do: "new_note" }, words: ["Create a note", "Add a note", "Write a note"] },
  { label: "Today's journal entry", action: { do: "journal" }, words: ["Diary", "Daily note"] },
  { label: "Undo last change", action: { do: "undo" }, words: ["Take back", "Revert"] },
  { label: "Keyboard shortcuts", action: { do: "shortcuts" }, words: ["Keys", "Help"] },
];

const BEST = 6;
const PER_GROUP = 6;
const TEXTS = 4;
const OPENED = 20;
const CHANGED = 10;
/** The rows of one kind when only that kind is shown. */
const FILTERED = 60;

/** Added to the rank of what was found only through a typing error, or with only some of the words. */
const NEAR = 10;
const SOME = 20;
const FROM_TEXT = { title: 2.5, alias: 3.5, heading: 4, text: 5 };

export interface Item {
  path: string;
  name: string;
  /** The name as the app shows it. */
  title: string;
  kind: Kind;
  aliases: string[];
  changed: number;
  /** A newer idea took its place. */
  replaced: boolean;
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
      replaced: n.replaced === true,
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
      replaced: false,
    })),
];

/** How well an item answers to the words typed, lower is better; `alias` is set when it was one. */
export function matchItem(
  q: string,
  item: Item,
  near = false,
): { rank: number; marked: string; alias?: string } | null {
  const title = fit(q, item.title, near);
  // A journal day is found by its written date and by its file name.
  const name = title || item.name === item.title ? null : fit(q, item.name, near);
  // Shorter names first among equals; an alias after every title.
  const place = (rank: number, text: string) => rank / 4 + Math.min(text.length, 200) / 1000;
  if (title) {
    const rank = title.rank < 2 ? title.rank : 2;
    return { rank: rank + place(title.rank === 3 ? 1 : 0, item.title), marked: title.marked };
  }
  if (name) return { rank: Math.min(name.rank, 2) + place(0, item.name), marked: item.title };
  const aliases = item.aliases.flatMap((a) => {
    const found = fit(q, a, near);
    return found ? [{ rank: 3 + place(found.rank, a) / 2, alias: found.marked }] : [];
  });
  const best = aliases.sort((a, b) => a.rank - b.rank).at(0);
  return best ? { ...best, marked: item.title } : null;
}

/** An excerpt as words: the marks of the Markdown around them are left out. */
export const plain = (snippet: string) =>
  snippet
    .replace(/(^|\s)\^[\w-]+\s*$/, "")
    .replace(/\[\[(?:[^\]|]*\|)?([^\]]*)\]\]/g, "$1")
    .replace(/(^|\s)(?:#{1,6}|>|-)(?=\s)/g, "$1")
    .replace(/\*\*|__|==|%%|`/g, "")
    .replace(/\s+/g, " ")
    .trim();

/** The kinds that can be shown alone: those there is something of, ideas first. */
export function filtersOf(listing: Listing, own: readonly string[]): Filter[] {
  const present = new Set<string>(items(listing).map((i) => i.kind));
  if (listing.tags.length > 0) present.add("topic");
  if (listing.notes.some((n) => n.kind === "source-text")) present.add("text");
  return ["idea", ...own, "source", "concept", "question", "note", "journal", "topic", "board", "text"]
    .filter((id) => present.has(id))
    .map((id) => ({ id, label: GROUPS[id] ?? pluralOf(id) }));
}

/** Reads "idea: sleep" as the words "sleep" among the ideas. */
export function readFilter(typed: string, filters: readonly Filter[]): { filter: string | null; q: string } {
  const [, name, rest] = /^\s*([^:]+?)\s*:(.*)$/s.exec(typed) ?? [];
  const wanted = name?.toLowerCase();
  const found = filters.find(({ id, label }) => id === wanted || label.toLowerCase() === wanted);
  return found ? { filter: found.id, q: rest.trim() } : { filter: null, q: typed.trim() };
}

const askRow = (q: string): FindRow => ({
  key: "ask",
  group: "",
  label: q ? `Ask Engram: ${q}` : "Ask Engram",
  action: { do: "ask", text: q },
});

const commandRow = (group: string, { label, action }: Command, marked?: string): FindRow => ({
  key: `go:${label}`,
  group,
  label,
  marked,
  action,
});

interface Candidate {
  row: FindRow;
  /** What the filter knows it by. */
  of: string;
  rank: number;
  tie: number;
}

export interface Asked {
  /** The words, without a filter typed before them. */
  q: string;
  filter: string | null;
  listing: Listing;
  recent: readonly string[];
  /** Matches in the notes, and in the texts of the sources. */
  hits: readonly SearchHit[];
  texts: readonly SearchHit[];
  /** The owner's kinds. */
  own?: readonly string[];
}

const counted = (n: number) => (n === 1 ? "1 note" : `${n} notes`);

export function findRows({ q, filter, listing, recent, hits, texts, own = [] }: Asked): FindRow[] {
  const all = items(listing);
  const byPath = new Map(all.map((i) => [i.path, i]));
  const groupOf = (kind: string) => GROUPS[kind] ?? (own.includes(kind) ? pluralOf(kind) : "Notes");
  const kindOf = (kind: string) => (GROUPS[kind] || own.includes(kind) ? kind : "note");
  const itemRow = (item: Item, more: Partial<FindRow> = {}): FindRow => ({
    key: item.path,
    group: groupOf(item.kind),
    label: item.title,
    kind: item.kind,
    replaced: item.replaced || undefined,
    action: { do: "open", path: item.path },
    ...more,
  });
  const topicRow = (tag: string, count: number, marked?: string): FindRow => ({
    key: `#${tag}`,
    group: GROUPS.topic,
    label: tag,
    marked,
    kind: "topic",
    hint: counted(count),
    action: { do: "topic", topic: tag },
  });
  const textRow = (hit: SearchHit): FindRow => ({
    key: hit.path,
    group: GROUPS.text,
    label: hit.name,
    marked: fit(q, hit.name, hit.near)?.marked,
    why: plain(hit.snippet),
    within: hit.section,
    action: { do: "passage", path: hit.path, anchor: hit.block ? `^${hit.block}` : undefined },
  });
  const latest = (some: Item[]) => [...some].sort((a, b) => b.changed - a.changed);

  if (!q) {
    if (filter === "topic")
      return [...listing.tags]
        .sort((a, b) => b.count - a.count)
        .slice(0, FILTERED)
        .map(({ tag, count }) => topicRow(tag, count));
    if (filter === "text")
      return listing.notes
        .filter((n) => n.kind === "source-text")
        .sort((a, b) => b.mtime - a.mtime)
        .slice(0, FILTERED)
        .map((n) => ({
          key: n.path,
          group: GROUPS.text,
          label: n.name,
          action: { do: "passage", path: n.path },
        }));
    if (filter)
      return latest(all.filter((i) => kindOf(i.kind) === filter))
        .slice(0, FILTERED)
        .map((i) => itemRow(i));
    const opened = recent.flatMap((path) => byPath.get(path) ?? []).slice(0, OPENED);
    const changed = latest(all.filter((i) => !opened.includes(i))).slice(0, CHANGED);
    return [
      ...opened.map((i) => itemRow(i, { group: "Opened lately", hint: kindLabel(i.kind) })),
      ...changed.map((i) => itemRow(i, { group: "Changed lately", hint: kindLabel(i.kind) })),
      ...ACTIONS.map((c) => commandRow("Actions", c)),
      askRow(""),
    ];
  }

  const found = new Map<string, Candidate>();
  const commands: { row: FindRow; rank: number }[] = [];
  const words = q.replace(/^#/, "");
  const byName = (near: boolean) => {
    const more = near ? NEAR : 0;
    for (const item of all) {
      const match = matchItem(q, item, near);
      if (!match || found.has(item.path)) continue;
      const row = itemRow(item, { marked: match.marked });
      if (match.alias) [row.why, row.within] = [match.alias, "also"];
      found.set(item.path, { row, of: kindOf(item.kind), rank: match.rank + more, tie: item.changed });
    }
    for (const { tag, count } of listing.tags) {
      const from = tag.lastIndexOf("/") + 1;
      const leaf = fit(words, tag.slice(from), near);
      const whole = leaf ?? fit(words, tag, near);
      if (!whole) continue;
      const marked = leaf ? tag.slice(0, from) + leaf.marked : whole.marked;
      const rank = Math.min(whole.rank, 2) + (leaf ? 0.3 : 0.9) + more;
      found.set(`#${tag}`, { row: topicRow(tag, count, marked), of: "topic", rank, tie: count });
    }
    const lists = own.map((kind): Command => ({
      label: pluralOf(kind),
      action: { do: "go", place: { at: "collection", kind } },
    }));
    for (const command of [...ACTIONS, ...PLACES, ...lists]) {
      const label = fit(q, command.label, near);
      const other = label ? null : command.words?.map((w) => fit(q, w, near)).find((f) => f && f.rank < 3);
      const match = label && label.rank < 3 ? label : other;
      if (match)
        commands.push({
          row: commandRow("Go to", command, label ? match.marked : undefined),
          rank: match.rank + more,
        });
    }
  };
  byName(false);
  // Typing errors are looked for only when nothing answers to the words as they are.
  const exact = (hit: SearchHit) => hit.all_words && !hit.near;
  if (found.size + commands.length === 0 && !hits.some(exact) && !texts.some(exact)) byName(true);

  hits.forEach((hit, i) => {
    const item = byPath.get(hit.path);
    if (!item) return;
    const rank = (hit.all_words ? FROM_TEXT[hit.matched] + (hit.near ? NEAR : 0) : SOME) + i / 1000;
    const known = found.get(hit.path);
    if (known && known.rank <= rank) return;
    // The index knows more forms of a word than the names are compared by.
    const said = hit.matched === "title" && hit.all_words;
    const row = itemRow(item, {
      marked: fit(q, item.title, true)?.marked,
      why: said ? undefined : plain(hit.snippet),
      within: said ? undefined : hit.section,
    });
    found.set(hit.path, { row, of: kindOf(item.kind), rank, tie: 0 });
  });

  const ranked = [...found.values()]
    .filter((c) => filter === null || c.of === filter)
    .sort((a, b) => a.rank - b.rank || b.tie - a.tie);
  const current = ranked.filter((c) => !c.row.replaced);
  const replaced = ranked.filter((c) => c.row.replaced);

  if (filter) {
    const rows =
      filter === "text" ? texts.map(textRow) : [...current, ...replaced].slice(0, FILTERED).map((c) => c.row);
    const none: FindRow = {
      key: "everything",
      group: `Nothing found in ${groupOf(filter)}`,
      label: "Look in everything",
      action: { do: "everything" },
    };
    return [...(rows.length > 0 ? rows : [none]), askRow(q)];
  }

  const out: FindRow[] = current.slice(0, BEST).map(({ row }) => ({
    ...row,
    group: "Best matches",
    hint: row.hint ?? kindLabel(row.kind ?? "note"),
  }));
  const groups = new Map<string, FindRow[]>();
  for (const { row } of current.slice(BEST)) {
    const rows = groups.get(row.group) ?? [];
    if (rows.length < PER_GROUP) groups.set(row.group, [...rows, row]);
  }
  out.push(...[...groups.values()].flat());
  out.push(
    ...texts
      .filter((t) => t.all_words)
      .slice(0, TEXTS)
      .map(textRow),
  );
  out.push(...replaced.slice(0, PER_GROUP).map(({ row }) => ({ ...row, group: "Replaced" })));

  commands.sort((a, b) => a.rank - b.rank);
  const places = commands.map((c) => c.row);
  // A place or an action typed by its name comes first, unless something of the owner's is called so.
  const named = q.length >= 3 && commands.length > 0 && commands[0].rank < 2;
  if (named && !(current[0]?.rank < 2)) out.unshift(...places);
  else out.push(...places);

  const lower = q.toLowerCase();
  const taken = all.some(
    (i) => i.name.toLowerCase() === lower || i.aliases.some((a) => a.toLowerCase() === lower),
  );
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
