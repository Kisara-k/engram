// What one request changed, and taking it all back. Undo goes through the history, so it keeps what
// was written since and asks only where both touched the same passage.
import { useEffect, useState } from "react";
import { api, type AssistantRequest, type ChangeRow, type UndoConflict } from "../../core/api";
import { useStore } from "../../core/store";
import { settle, takeBack } from "../history/actions";
import { ConflictDialog } from "../history/ConflictDialog";
import { subject, WHO } from "../history/text";

async function changesOf(ids: number[]): Promise<ChangeRow[]> {
  const rows = await Promise.all(ids.map((request) => api.historyChanges({ request })));
  return rows.flat();
}

export function ChangeList(props: { request: AssistantRequest }) {
  const [rows, setRows] = useState<ChangeRow[] | null>(null);
  const { history_ids, changes, undone } = props.request;
  const key = history_ids.join(",");
  useEffect(() => {
    let live = true;
    changesOf(key ? key.split(",").map(Number) : [])
      .then((all) => live && setRows(all))
      .catch(useStore.getState().fail);
    return () => {
      live = false;
    };
  }, [key, changes, undone]);

  if (!rows) return null;
  return (
    <ul className="assistant-changes" aria-label="Changes of this request">
      {rows.map((row) => (
        <li key={row.id} className={row.undone_by === null ? undefined : "undone"}>
          {row.label}: <b>{subject(row)}</b>
          <span className="count">
            {" "}
            {WHO[row.origin]}
            {row.undone_by !== null && ", undone"}
            {row.erased && ", erased"}
          </span>
        </li>
      ))}
    </ul>
  );
}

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
