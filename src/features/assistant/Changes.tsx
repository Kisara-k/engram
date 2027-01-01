// Taking back all a request changed.
import { type AssistantRequest } from "../../core/api";
import { ConflictDialog } from "../history/ConflictDialog";
import { useUndoRequests } from "../history/useUndoRequests";
import { UndoButton } from "../../theme-kit/ui/UndoButton";

export function UndoRequest(props: { request: AssistantRequest; onDone: () => void }) {
  const { undo, busy, conflict, keep, close } = useUndoRequests(props.onDone);
  return (
    <>
      <UndoButton disabled={busy} onClick={() => void undo(props.request.history_ids)} />
      {conflict && (
        <ConflictDialog conflict={conflict} onKeep={(choice) => void keep(choice)} onClose={close} />
      )}
    </>
  );
}
