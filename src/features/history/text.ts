// How history rows read: who, when, and what they touched.
import type { ChangeOrigin, ChangeRow } from "../../core/api";

export const WHO: Record<ChangeOrigin, string> = {
  user: "You",
  app_ai: "Engram's AI",
  franziska: "Franziska",
};

const SETTINGS: Record<string, string> = {
  appearance: "Appearance",
  provider: "Model provider",
  vault_parent: "Folder for new vaults",
};

export function when(at: string): string {
  return new Date(at).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

const bare = (path: string) => path.replace(/\.md$/i, "");

/** What a change touched, in words. */
export function subject(row: ChangeRow): string {
  const { kind, id } = row.target;
  if (kind === "setting") return SETTINGS[id] ?? id.replace(/_/g, " ");
  const name = kind === "folder" ? `folder ${id}` : bare(id);
  return row.moved_from === null ? name : `${bare(row.moved_from)} to ${name}`;
}

const noteName = (path: string) => bare(path).split("/").pop()!;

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
  } else if (deleted) did = `Deleted ${name}`;
  else if (created) did = `Created ${name}`;
  else if (row.target.kind === "setting") did = `Changed ${name}`;
  else if (label.startsWith("Add to")) did = `Added to ${name}`;
  else if (label.startsWith("Link")) did = `Added a link in ${name}`;
  else if (label.startsWith("Restore")) did = `Restored ${name}`;
  else did = `Edited ${name}`;
  if (undos === 0) return did;
  return `${back ? "Undid" : "Redid"}: ${did[0].toLowerCase()}${did.slice(1)}`;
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
