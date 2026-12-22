// Undo and restore from the UI: pending edits reach the disk first, so that the open note can
// reload without a conflict, and the open note follows a rename that was taken back.
import { api, type ChangeRow, type UndoOutcome } from "../../core/api";
import { useStore } from "../../core/store";
import { followMoves } from "./text";

/** Runs an undo or restore; `rows` are the changes it takes back. */
export async function takeBack(
  work: () => Promise<UndoOutcome>,
  rows: ChangeRow[],
): Promise<UndoOutcome | null> {
  const { flushAll, currentPath, moved, fail } = useStore.getState();
  const current = currentPath();
  try {
    await flushAll();
    const outcome = await work();
    await settle();
    const next = current && followMoves(current, rows);
    if (current && next && next !== current && outcome.conflicts.length === 0) moved(current, next);
    return outcome;
  } catch (e) {
    await settle();
    fail(e);
    return null;
  }
}

/** Shows what an undo left behind: the note list, and the settings it may have changed. */
export async function settle(): Promise<void> {
  const { refresh, setInfo, fail } = useStore.getState();
  await refresh();
  try {
    setInfo(await api.start());
  } catch (e) {
    fail(e);
  }
}
