// A source's text cut into its paragraphs, so that each can be drawn, found and marked on its own.
// The paragraphs carry their ids as `^p12`, at the end or on a line of their own (library.rs).

export interface Piece {
  /** The paragraph's id without the mark; null for a heading or a paragraph without one. */
  block: string | null;
  /** The Markdown of it, without the id. */
  text: string;
  /** 1 to 6 for a heading. */
  level: number;
}

const ID = /(?:^|\s)\^([A-Za-z0-9-]+)\s*$/;
const HEADING = /^\s{0,3}(#{1,6})\s+\S/;
const FENCE = /^\s*(```|~~~)/;
const PAGE = /^%%p\. \d+%%$/;
const FOOTNOTE = /^\[\^([^\]\s]+)\]:\s*/;
const REFERENCE = /^\[[^\]^][^\]]*\]:\s+\S+/;

export function splitText(body: string): Piece[] {
  const pieces: Piece[] = [];
  let lines: string[] = [];
  let fence = "";
  const push = (block: string | null, level = 0) => {
    const text = lines.join("\n").trimEnd();
    lines = [];
    if (text.trim()) pieces.push({ block, text: text.replace(/^\n+/, ""), level });
  };
  /** What stands before the last empty line is a paragraph without an id. */
  const cut = () => {
    const at = lines.map((l) => l.trim() === "").lastIndexOf(true);
    if (!lines.slice(0, at + 1).some((l) => l.trim())) return;
    const own = lines.splice(at + 1);
    push(null);
    lines = own;
  };
  for (const line of body.split(/\r?\n/)) {
    const mark = FENCE.exec(line)?.[1];
    if (fence || mark) {
      lines.push(line);
      fence = fence ? (mark === fence ? "" : fence) : mark!;
      continue;
    }
    const level = HEADING.exec(line)?.[1].length ?? 0;
    const id = ID.exec(line);
    if (level > 0 || PAGE.test(line.trim())) {
      push(null);
      if (level > 0) {
        lines.push(id ? line.slice(0, id.index) : line);
        push(id?.[1] ?? null, level);
      }
    } else if (id) {
      const own = line.slice(0, id.index);
      if (own.trim()) {
        cut();
        lines.push(own);
      }
      if (lines.some((l) => l.trim())) push(id[1]);
      else if (pieces.length > 0) pieces[pieces.length - 1].block ??= id[1];
    } else lines.push(line);
  }
  push(null);
  return withNotes(pieces);
}

/**
 * A footnote and what names it are in different pieces: the mark becomes a link to the paragraph
 * that holds the note. Link definitions go with every paragraph that may use them.
 */
function withNotes(pieces: Piece[]): Piece[] {
  const notes = new Map<string, string>();
  const references: string[] = [];
  for (const p of pieces) {
    const note = FOOTNOTE.exec(p.text);
    if (note && p.block) notes.set(note[1], p.block);
    for (const line of p.text.split("\n")) if (REFERENCE.test(line)) references.push(line);
  }
  if (notes.size === 0 && references.length === 0) return pieces;
  return pieces.map((p) => {
    if (FENCE.test(p.text)) return p;
    let text = p.text;
    const note = FOOTNOTE.exec(text);
    if (note && notes.has(note[1])) text = `(${note[1]}) ${text.slice(note[0].length)}`;
    text = text.replace(/\[\^([^\]\s]+)\]/g, (all, id: string) =>
      notes.has(id) ? `[[#^${notes.get(id)}|${id}]]` : all,
    );
    if (references.length > 0 && text.includes("][")) text += `\n\n${references.join("\n")}`;
    return { ...p, text };
  });
}

/** Pieces drawn together: about a screen of text, a new one at a heading once it holds enough. */
export function groupPieces(pieces: Piece[], size = 3000): Piece[][] {
  const groups: Piece[][] = [];
  let length = Infinity;
  for (const piece of pieces) {
    if (length >= size || (piece.level > 0 && length >= size / 3)) {
      groups.push([]);
      length = 0;
    }
    groups[groups.length - 1].push(piece);
    length += piece.text.length;
  }
  return groups;
}

/** About how many lines a group takes in the column, for the room it holds until it is drawn. */
export const linesOf = (group: Piece[]) =>
  group.reduce(
    (sum, p) => sum + 1 + p.text.split("\n").reduce((n, l) => n + Math.max(1, Math.ceil(l.length / 85)), 0),
    0,
  );
