// Carrying out one change to the selected items: one entry in the history, and one Undo in the
// message after it.
import { api, type BulkAction } from "../../../core/api";
import { useStore } from "../../../core/store";
import { useUndoRequests } from "../../history/useUndoRequests";

export const countOf = (n: number) => (n === 1 ? "1 item" : `${n} items`);

export type RunBulk = (
  paths: string[],
  action: BulkAction,
  /** The message, by how many items changed. */
  say: (items: string) => string,
) => Promise<void>;

export function useBulk() {
  const undo = useUndoRequests(() => void useStore.getState().refresh());
  /** Rejects when nothing was done. */
  const run: RunBulk = async (paths, action, say) => {
    const { flushAll, peek, set, refresh, toast } = useStore.getState();
    // What is typed is written first, so that no open editor saves the old text back.
    await flushAll();
    if (action.do === "trash" && peek && paths.includes(peek.path)) set({ peek: null });
    const done = await api.bulkChange(paths, action);
    await refresh();
    if (done.changed === 0) return toast("Nothing to change: the selected items are like this already.");
    const again = { label: "Undo", run: () => void undo.undo([done.request]) };
    if (done.stopped)
      toast(`${say(countOf(done.changed))} It stopped there: ${done.stopped}`, "error", again);
    else toast(say(countOf(done.changed)), "ok", again);
  };
  return { run, undo };
}
