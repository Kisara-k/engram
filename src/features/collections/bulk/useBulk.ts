// Carrying out one change to the selected items: one entry in the history, and one Undo in the
// message after it.
import { useState } from "react";
import { api, type BulkAction } from "../../../core/api";
import { useStore } from "../../../core/store";
import { useUndoRequests } from "../../history/useUndoRequests";
import { toast } from "../../../theme-kit/ui/toast";

export const countOf = (n: number) => (n === 1 ? "1 item" : `${n} items`);

export type RunBulk = (
  paths: string[],
  action: BulkAction,
  /** The message, by how many items changed. */
  say: (items: string) => string,
) => Promise<void>;

export function useBulk() {
  const [busy, setBusy] = useState(false);
  const undo = useUndoRequests(() => void useStore.getState().refresh());
  /** Rejects when nothing was done. */
  const run: RunBulk = async (paths, action, say) => {
    const { flushAll, peek, set, refresh } = useStore.getState();
    // What is typed is written first, so that no open editor saves the old text back.
    await flushAll();
    if (action.do === "trash" && peek && paths.includes(peek.path)) set({ peek: null });
    setBusy(true);
    let done;
    try {
      done = await api.bulkChange(paths, action);
      await refresh();
    } finally {
      setBusy(false);
    }
    if (done.changed === 0)
      return void toast("Nothing to change: the selected items are like this already.", "info");
    const again = { undo: () => undo.undo([done.request]) };
    if (done.stopped)
      toast(`${say(countOf(done.changed))} It stopped there: ${done.stopped}`, "error", again);
    else toast(say(countOf(done.changed)), "success", again);
  };
  return { run, undo, busy: busy || undo.busy };
}
