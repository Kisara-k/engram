// Pure text helpers shared by the features. No DOM, no Tauri: covered by text.test.ts.
import type { Graph } from "./api";

export const MARK_OPEN = "";
export const MARK_CLOSE = "";

/** Splits a search excerpt into plain and highlighted runs. */
export function splitMarks(snippet: string): { text: string; hit: boolean }[] {
  const out: { text: string; hit: boolean }[] = [];
  for (const part of snippet.split(MARK_OPEN)) {
    const [hit, rest] = part.includes(MARK_CLOSE) ? part.split(MARK_CLOSE) : ["", part];
    if (hit) out.push({ text: hit, hit: true });
    if (rest) out.push({ text: rest, hit: false });
  }
  return out;
}

export type Inline =
  | { type: "text"; value: string }
  | { type: "link"; target: string; heading: string | null; label: string }
  | { type: "tag"; tag: string };

const INLINE = /(!?\[\[([^[\]\n]+?)\]\])|((?<=^|[\s(])#([\p{L}\p{N}_/-]*[\p{L}_/-][\p{L}\p{N}_/-]*))/gu;

/** Finds `[[wikilinks]]` and `#tags` in a run of prose. */
export function inlineParts(text: string): Inline[] {
  const out: Inline[] = [];
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    const at = m.index ?? 0;
    if (at > last) out.push({ type: "text", value: text.slice(last, at) });
    if (m[2] !== undefined) {
      const [targetPart, alias] = m[2].split("|", 2);
      const [target, heading] = targetPart.split("#", 2);
      if (target.trim()) {
        const shown = alias?.trim() || (heading ? `${target.trim()} › ${heading.trim()}` : target.trim());
        out.push({ type: "link", target: target.trim(), heading: heading?.trim() ?? null, label: shown });
      } else {
        out.push({ type: "text", value: alias?.trim() || heading?.trim() || m[0] });
      }
    } else {
      out.push({ type: "tag", tag: m[4] });
    }
    last = at + m[0].length;
  }
  if (last < text.length) out.push({ type: "text", value: text.slice(last) });
  return out;
}

export interface Frontmatter {
  fields: [string, string | string[]][];
  body: string;
  /** Number of lines the frontmatter block takes, including its fences. */
  lines: number;
}

const unquote = (s: string) => {
  const t = s.trim();
  return t.length >= 2 && ((t.startsWith('"') && t.endsWith('"')) || (t.startsWith("'") && t.endsWith("'")))
    ? t.slice(1, -1)
    : t;
};

/** Reads the simple YAML that note frontmatter uses, for display only. */
export function parseFrontmatter(src: string): Frontmatter {
  const text = src.charCodeAt(0) === 0xfeff ? src.slice(1) : src;
  const lines = text.split(/\r?\n/);
  if (lines[0]?.trimEnd() !== "---") return { fields: [], body: src, lines: 0 };
  const end = lines.findIndex((l, i) => i > 0 && (l.trimEnd() === "---" || l.trimEnd() === "..."));
  if (end < 0) return { fields: [], body: src, lines: 0 };
  const fields: [string, string | string[]][] = [];
  for (const line of lines.slice(1, end)) {
    const item = /^\s*-\s+(.*)$/.exec(line);
    const lastField = fields[fields.length - 1];
    if (item && lastField) {
      const current = lastField[1];
      lastField[1] = Array.isArray(current) ? [...current, unquote(item[1])] : [unquote(item[1])];
      continue;
    }
    const pair = /^([^\s:#][^:]*):\s*(.*)$/.exec(line);
    if (!pair) continue;
    const value = pair[2].trim();
    if (value.startsWith("[") && value.endsWith("]")) {
      fields.push([
        pair[1].trim(),
        value
          .slice(1, -1)
          .split(",")
          .map(unquote)
          .filter((v) => v !== ""),
      ]);
    } else {
      fields.push([pair[1].trim(), unquote(value)]);
    }
  }
  return { fields, body: lines.slice(end + 1).join("\n"), lines: end + 1 };
}

/** Rank of a name for a typed query: lower is better, null means no match. */
export function fuzzyRank(query: string, name: string): number | null {
  const q = query.trim().toLowerCase();
  const n = name.toLowerCase();
  if (!q) return 0;
  if (n === q) return 0;
  if (n.startsWith(q)) return 1;
  const word = n.indexOf(" " + q);
  if (word >= 0) return 2 + word / 1000;
  const inside = n.indexOf(q);
  if (inside >= 0) return 3 + inside / 1000;
  // Letters in order, as in "dpw" for "Deep Work".
  let at = 0;
  for (const ch of q.replace(/\s+/g, "")) {
    at = n.indexOf(ch, at);
    if (at < 0) return null;
    at += 1;
  }
  return 5 + n.length / 1000;
}

/** Adds a line at the end of the section under `## heading`, creating the section when missing. */
export function appendUnderHeading(content: string, heading: string, line: string): string {
  const lines = content.replace(/\s+$/, "").split("\n");
  const isHeading = (l: string) => /^\s*#{1,6}\s/.test(l);
  const start = lines.findIndex(
    (l) =>
      isHeading(l) &&
      l
        .replace(/^\s*#+\s*/, "")
        .trim()
        .toLowerCase() === heading.toLowerCase(),
  );
  if (start < 0) return [...lines, "", `## ${heading}`, line, ""].join("\n");
  let end = lines.findIndex((l, i) => i > start && isHeading(l));
  if (end < 0) end = lines.length;
  while (end > start + 1 && lines[end - 1].trim() === "") end--;
  lines.splice(end, 0, line);
  return lines.join("\n") + "\n";
}

/** Turns the first plain mention of `name` into a wikilink. Returns null when there is none to link. */
export function linkMention(content: string, name: string): string | null {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const pattern = new RegExp(
    `(\\[\\[[^\\]]*\\]\\]|\`[^\`]*\`)|(?<![\\p{L}\\p{N}])(${escaped})(?![\\p{L}\\p{N}])`,
    "giu",
  );
  const fm = parseFrontmatter(content);
  const offset = content.length - fm.body.length;
  let done = false;
  const body = fm.body.replace(pattern, (match, skip: string | undefined, hit: string | undefined) => {
    if (skip || done || !hit) return match;
    done = true;
    return hit === name ? `[[${name}]]` : `[[${name}|${hit}]]`;
  });
  return done ? content.slice(0, offset) + body : null;
}

/** The part of the graph within `depth` links of `focus`. */
export function localGraph(graph: Graph, focus: string, depth: number): Graph {
  const near = new Map<string, string[]>();
  for (const [a, b] of graph.edges) {
    near.set(a, [...(near.get(a) ?? []), b]);
    near.set(b, [...(near.get(b) ?? []), a]);
  }
  const keep = new Set([focus]);
  let frontier = [focus];
  for (let d = 0; d < depth; d++) {
    const next: string[] = [];
    for (const id of frontier) {
      for (const other of near.get(id) ?? []) {
        if (!keep.has(other)) {
          keep.add(other);
          next.push(other);
        }
      }
    }
    frontier = next;
  }
  return {
    nodes: graph.nodes.filter((n) => keep.has(n.id)),
    edges: graph.edges.filter(([a, b]) => keep.has(a) && keep.has(b)),
  };
}

export function relativeTime(ms: number, now = Date.now()): string {
  const minutes = Math.round((now - ms) / 60000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.round(hours / 24);
  if (days < 30) return `${days} d ago`;
  return new Date(ms).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

/** A journal entry is named by its date, written out; every other item by its file name. */
export function titleOf(name: string, kind: string): string {
  const day = kind === "journal" ? /^(\d{4})-(\d\d)-(\d\d)$/.exec(name) : null;
  if (!day) return name;
  const date = new Date(Number(day[1]), Number(day[2]) - 1, Number(day[3]));
  return date.toLocaleDateString(undefined, { dateStyle: "medium" });
}

/** The label of a wikilink's inside: its alias, else the note's name, else the heading. */
const linkWords = (inner: string) => {
  const [target, alias] = inner.split("|", 2);
  const [name, heading] = target.split("#", 2);
  return alias?.trim() || name.trim() || (heading ?? "").replace(/^\^/, "").trim();
};

const TIE_LINE = /^(source|concepts|supports|contradicts|example of|applies to):\s*(.*)$/i;

/**
 * The line around a link as a reader would see it: no list, link or emphasis syntax and no block
 * id. `self` is the page it is shown on, whose own name says nothing there: a line that is only that
 * name is empty, and a typed line keeps its relation and strength.
 */
export function contextText(context: string, self = ""): string {
  const text = context
    .trim()
    .replace(/^(?:>\s*)+/, "")
    .replace(/^(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?/, "")
    .replace(/^#{1,6}\s+/, "")
    .replace(/(^|\s)\^[\w-]+\s*$/, "")
    .replace(/!?\[\[([^[\]]+)\]\]/g, (_, inner: string) => linkWords(inner))
    .replace(/!?\[([^[\]]*)\]\([^()]*\)/g, "$1")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/(\*\*|__|~~|==|%%)/g, "")
    .replace(/(^|[\s(])([*_])(?=\S)([^*_]*?\S)\2(?=$|[\s).,;:!?])/g, "$1$3")
    .trim();
  const own = self.trim().toLowerCase();
  if (!own) return text;
  if (text.replace(/[.]$/, "").toLowerCase() === own) return "";
  const tie = TIE_LINE.exec(text);
  if (tie && tie[2].toLowerCase().startsWith(own)) {
    const rest = tie[2].slice(own.length).trim();
    if (rest === "" || /^\([^()]*\)$/.test(rest)) return rest ? `${tie[1]} ${rest}` : tie[1];
  }
  return text;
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
