// Writes connections with their reasons, and takes back what was settled.
import { api, type Relation, type Strength } from "../../core/api";
import { useStore } from "../../core/store";
import { takeBack } from "../history/actions";

export const RELATION_WORDS: Record<Relation, string> = {
  supports: "Supports",
  contradicts: "Contradicts",
  example_of: "Example of",
  applies_to: "Applies to",
};
export const RELATIONS = Object.keys(RELATION_WORDS) as Relation[];

/** Saves what is typed, then does `work`; says so and gives null when either fails. */
export async function written<T>(work: () => Promise<T>): Promise<T | null> {
  const { flushAll, fail } = useStore.getState();
  try {
    await flushAll();
    return await work();
  } catch (e) {
    fail(e);
    return null;
  }
}

export const connect = async (
  from: string,
  to: string,
  relation: Relation,
  strength: Strength = "medium",
  reason = "",
) =>
  (await written(async () => {
    await api.tieAdd(from, to, relation, strength, reason);
    return true;
  })) ?? false;

/** Says what was done, with a way to take it back. */
export function doneWithUndo(text: string, request: number) {
  const { toast, fail, showChanges } = useStore.getState();
  const undo = async () => {
    try {
      const rows = await api.historyChanges({ request });
      const outcome = await takeBack(() => api.historyUndoRequest(request), rows);
      if (!outcome) return;
      if (outcome.conflicts.length === 0) return toast("Undone.", "ok");
      toast("The note has changed since. Choose in History what to keep.");
      await showChanges([request]);
    } catch (e) {
      fail(e);
    }
  };
  toast(text, "ok", { label: "Undo", run: () => void undo() });
}
