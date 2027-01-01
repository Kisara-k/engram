// Taking back whole requests, from wherever the account of one is shown. Undo goes through the
// history, so it keeps what was written since and asks only where both touched the same passage.
import { useState } from "react";
import { api, type UndoConflict } from "../../core/api";
import { useStore } from "../../core/store";
import { settle, takeBack } from "./actions";
import { toast } from "../../theme-kit/ui/toast";

export function useUndoRequests(onDone: (ok: boolean) => void) {
  const [conflicts, setConflicts] = useState<UndoConflict[]>([]);
  const [busy, setBusy] = useState(false);
  const { fail } = useStore.getState();

  const undo = async (ids: number[]) => {
    setBusy(true);
    const found: UndoConflict[] = [];
    let ok = true;
    for (const id of ids) {
      try {
        const rows = await api.historyChanges({ request: id });
        const left = rows.filter((r) => r.undone_by === null);
        if (left.length === 0) continue;
        // Erased changes cannot be undone; the others still can.
        const outcome = await takeBack(
          left.some((r) => r.erased)
            ? () => api.historyUndoSome(left.filter((r) => !r.erased).map((r) => r.id))
            : () => api.historyUndoRequest(id),
          left,
        );
        if (outcome) found.push(...outcome.conflicts);
        else ok = false;
      } catch (e) {
        ok = false;
        fail(e);
      }
    }
    setBusy(false);
    setConflicts(found);
    if (ok && found.length === 0) toast("Undone", "success");
    onDone(ok && found.length === 0);
  };

  const keep = async (choice: "current" | "wanted") => {
    try {
      await api.historyResolve(conflicts[0], choice);
      await settle();
      setConflicts((all) => all.slice(1));
      onDone(true);
    } catch (e) {
      setConflicts([]);
      fail(e);
    }
  };

  return { undo, busy, conflict: conflicts[0] ?? null, keep, close: () => setConflicts([]) };
}
