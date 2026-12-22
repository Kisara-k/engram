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
