// Taking back all a request changed. Undo goes through the history, so it keeps what was written
// since and asks only where both touched the same passage.
import { useState } from "react";
import { api, type AssistantRequest, type UndoConflict } from "../../core/api";
import { useStore } from "../../core/store";
import { settle, takeBack } from "../history/actions";
import { ConflictDialog } from "../history/ConflictDialog";

export function UndoRequest(props: { request: AssistantRequest; onDone: () => void }) {
  const [conflicts, setConflicts] = useState<UndoConflict[]>([]);
  const [busy, setBusy] = useState(false);
  const { toast, fail } = useStore.getState();

  const undo = async () => {
    setBusy(true);
    const found: UndoConflict[] = [];
    let ok = true;
    for (const id of props.request.history_ids) {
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
    if (ok && found.length === 0) toast("Undone.", "ok");
    props.onDone();
  };

  const keep = async (choice: "current" | "wanted") => {
    try {
      await api.historyResolve(conflicts[0], choice);
      await settle();
      setConflicts((all) => all.slice(1));
      props.onDone();
    } catch (e) {
      setConflicts([]);
      fail(e);
    }
  };

  return (
    <>
      <button type="button" className="soft-button small" disabled={busy} onClick={() => void undo()}>
        Undo
      </button>
      {conflicts.length > 0 && (
        <ConflictDialog
          conflict={conflicts[0]}
          onKeep={(choice) => void keep(choice)}
          onClose={() => setConflicts([])}
        />
      )}
    </>
  );
}
