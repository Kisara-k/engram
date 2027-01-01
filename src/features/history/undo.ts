// Undo in a notification: takes back one request of the history, wherever the change was made.
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { toast, type Undo } from "../../theme-kit/ui/toast";
import { takeBack } from "./actions";

/** The `undo` of a notification about `request`; none when nothing was recorded. What was written since
 * stays: where both touched the same passage, the history asks which to keep. */
export function undoing(request: number | null): Undo | undefined {
  if (request === null) return undefined;
  return async () => {
    const left = (await api.historyChanges({ request })).filter((r) => r.undone_by === null);
    if (left.length === 0) return void toast("This is undone already.", "info");
    const outcome = await takeBack(() => api.historyUndoRequest(request), left);
    if (!outcome) return;
    if (outcome.conflicts.length === 0) return void toast("Undone");
    toast("It was changed again since then. Choose here what to keep.", "info");
    await useStore.getState().showChanges([request]);
  };
}

/** The `undo` of a change with a way back of its own. `work` answers false or null when it failed and
 * said so. */
export const undoWith =
  (work: () => Promise<unknown>): Undo =>
  async () => {
    const done = await work();
    if (done !== false && done !== null) toast("Undone");
  };
