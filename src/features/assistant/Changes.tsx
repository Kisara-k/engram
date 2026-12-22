// Taking back all a request changed.
import { type AssistantRequest } from "../../core/api";
import { ConflictDialog } from "../history/ConflictDialog";
import { useUndoRequests } from "../history/useUndoRequests";

export function UndoRequest(props: { request: AssistantRequest; onDone: () => void }) {
  const { undo, busy, conflict, keep, close } = useUndoRequests(props.onDone);
  return (
    <>
      <button
        type="button"
        className="soft-button small"
        disabled={busy}
        onClick={() => void undo(props.request.history_ids)}
      >
        Undo
      </button>
      {conflict && (
        <ConflictDialog conflict={conflict} onKeep={(choice) => void keep(choice)} onClose={close} />
      )}
    </>
  );
}
