// Taking back the last change from anywhere, without looking for it in the history.
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { takeBack } from "./actions";
import { describe } from "./text";
import { toast } from "../../theme-kit/ui/toast";

/** How far back a change that can still be undone is looked for. */
const LOOKED_AT = 200;

/** Undoes the latest change, or the whole request it belongs to, and says what that was. */
export async function undoLast(): Promise<void> {
  const { flushAll, go, fail, showChanges } = useStore.getState();
  try {
    // What is still being typed is the last change.
    await flushAll();
    const last = (await api.historyChanges({ limit: LOOKED_AT }))
      .filter((r) => r.undone_by === null && r.undoes === null && !r.erased)
      .sort((a, b) => b.at.localeCompare(a.at) || Math.abs(b.id) - Math.abs(a.id))
      .at(0);
    if (!last) return void toast("There is nothing to undo.", "info");
    const { request } = last;
    const together = request === null ? [last] : await api.historyChanges({ request });
    const rows = together.filter((r) => r.undone_by === null && !r.erased);
    const outcome = await takeBack(
      () =>
        request !== null && rows.length === together.length
          ? api.historyUndoRequest(request)
          : api.historyUndoSome(rows.map((r) => r.id)),
      rows,
    );
    if (!outcome) return;
    if (outcome.conflicts.length > 0) {
      toast("It was changed again since then. Undo it here to choose what to keep.", "error");
      return request === null ? await go({ at: "history" }) : await showChanges([request]);
    }
    const what = rows.length === 1 ? describe(rows[0]) : `${rows.length} changes made together`;
    toast(`Undone: ${what[0].toLowerCase()}${what.slice(1)}.`, "success", {
      action: { label: "Show", run: () => void showChanges([outcome.request]) },
    });
  } catch (e) {
    fail(e);
  }
}
