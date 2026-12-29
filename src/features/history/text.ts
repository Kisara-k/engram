// How history rows read: who, when, and what they touched.
import type { ChangeOrigin, ChangeRow, Learned } from "../../core/api";

/** Who made a change; a connected agent by its name. */
export function who(origin: ChangeOrigin): string {
  if (origin === "user") return "You";
  if (origin === "app_ai") return "Engram's AI";
  return origin.slice("agent:".length) || "An agent";
}

const SETTINGS: Record<string, string> = {
  appearance: "Appearance",
  provider: "Model provider",
  location: "Location of the second brain",
  keep_running: "Keep running when the window is closed",
  notify_finished: "Tell me when work is finished",
  capture_shortcut: "Shortcut for Capture",
  vault_parent: "Default parent folder",
};

export function when(at: string): string {
  return new Date(at).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

const bare = (path: string) => path.replace(/\.md$/i, "").replace(/^(.*)\.canvas$/i, "board $1");

/** What a change touched, in words. */
export function subject(row: ChangeRow): string {
  const { kind, id } = row.target;
  if (kind === "setting") return SETTINGS[id] ?? id.replace(/_/g, " ");
  const name = kind === "folder" ? `folder ${id}` : bare(id);
  return row.moved_from === null ? name : `${bare(row.moved_from)} to ${name}`;
}

const noteName = (path: string) =>
  /\.canvas$/i.test(path) ? bare(path.split("/").pop()!) : bare(path).split("/").pop()!;

/** The name a change is told by: a note's without its folder. */
export function shortName(row: ChangeRow): string {
  return row.target.kind === "note" ? noteName(row.target.id) : subject(row);
}

/** A change in words, naming what it touched: "Deleted Sleep", "Undid: deleted Sleep". */
export function describe(row: ChangeRow): string {
  let label = row.label;
  let undos = 0;
  while (label.startsWith("Undo: ")) {
    label = label.slice("Undo: ".length);
    undos += 1;
  }
  // An undo does the opposite of what it names; undoing an undo does it again.
  const back = undos % 2 === 1;
  const created = back ? row.deleted : row.created;
  const deleted = back ? row.created : row.deleted;
  const name = shortName(row);
  let did: string;
  if (row.moved_from !== null) {
    const before = row.target.kind === "note" ? noteName(row.moved_from) : row.moved_from;
    did = back ? `Renamed ${name} to ${before}` : `Renamed ${before} to ${name}`;
  } else if (row.target.kind === "file") {
    const file = row.target.id.split("/").pop()!;
    did = deleted ? `Removed the original ${file}` : `Kept the original ${file}`;
  } else if (deleted) did = `Deleted ${name}`;
  else if (created) did = `Created ${name}`;
  else if (row.target.kind === "setting")
    did = row.target.id === "location" ? "Moved the second brain" : `Changed ${name}`;
  // A board's gesture says what it did: "Move card on board Map".
  else if (/\.canvas$/i.test(row.target.id) && !label.startsWith("Restore"))
    did = `${label || "Edited"} on ${name}`;
  else if (label.startsWith("Add to")) did = `Added to ${name}`;
  else if (label.startsWith("Link")) did = `Added a link in ${name}`;
  else if (label.startsWith("Restore")) did = `Restored ${name}`;
  else did = `Edited ${name}`;
  if (undos === 0) return did;
  return `${back ? "Undid" : "Redid"}: ${did[0].toLowerCase()}${did.slice(1)}`;
}

const isLink = (row: ChangeRow) =>
  row.target.kind === "note" &&
  row.label.startsWith("Link") &&
  !row.created &&
  !row.deleted &&
  row.moved_from === null &&
  !row.erased;

/** The changes of one request as its rows: links added to the same note are told once, with their
 * number, so that a large request does not repeat one line many times. Order is kept. */
export function rowsOf(changes: ChangeRow[]): ChangeRow[][] {
  const out: ChangeRow[][] = [];
  const links = new Map<string, ChangeRow[]>();
  for (const row of changes) {
    const key = `${row.target.id}|${row.undone_by === null}`;
    const group = isLink(row) ? links.get(key) : undefined;
    if (group) group.push(row);
    else {
      const started = [row];
      if (isLink(row)) links.set(key, started);
      out.push(started);
    }
  }
  return out;
}

/** A row in words: one change, or several links in one note. */
export function describeRow(rows: ChangeRow[]): string {
  return rows.length === 1 ? describe(rows[0]) : `Added ${rows.length} links in ${shortName(rows[0])}`;
}

/** Where the open note is after these changes are undone: a taken back move takes it along. */
export function followMoves(path: string, undone: ChangeRow[]): string {
  // Newest first, the order the journal undoes in.
  return [...undone]
    .sort((a, b) => Math.abs(b.id) - Math.abs(a.id))
    .reduce((current, row) => {
      const { kind, id } = row.target;
      if (row.moved_from === null) return current;
      if (kind === "note") return current === id ? row.moved_from : current;
      return current.startsWith(`${id}/`) ? row.moved_from + current.slice(id.length) : current;
    }, path);
}

export const many = (n: number, one: string, more = `${one}s`) => `${n} ${n === 1 ? one : more}`;

/** "5 new ideas, 2 added to existing notes, 7 connections": what a request added to the knowledge. */
export function learnedParts(entry: Learned): string {
  const parts = [
    entry.new_ideas > 0 && many(entry.new_ideas, "new idea"),
    entry.added_to.length > 0 && `${entry.added_to.length} added to existing notes`,
    entry.concepts > 0 && many(entry.concepts, "new concept"),
    entry.connections > 0 && many(entry.connections, "connection"),
  ].filter(Boolean);
  return parts.join(", ") || "Changed";
}
