// An undo that met a later edit of the same passage: the two texts, and which one to keep.
import type { UndoConflict } from "../../core/api";
import { Dialog } from "../../design/ui";
import "./history.css";

export function ConflictDialog(props: {
  conflict: UndoConflict;
  onKeep: (keep: "current" | "wanted") => void;
  onClose: () => void;
}) {
  const { conflict } = props;
  return (
    <Dialog
      title="This was changed again later"
      onClose={props.onClose}
      foot={
        <>
          <button type="button" className="quiet-button" onClick={props.onClose}>
            Decide later
          </button>
          <button type="button" className="soft-button" onClick={() => props.onKeep("wanted")}>
            Use the earlier text
          </button>
          <button
            type="button"
            className="primary-button"
            data-autofocus
            onClick={() => props.onKeep("current")}
          >
            Keep what is there now
          </button>
        </>
      }
    >
      <p className="muted">
        Undoing would overwrite a later edit of {conflict.target.id}. Nothing there has been changed.
      </p>
      <div className="history-sides">
        <Side title="There now" text={conflict.current} />
        <Side title="Earlier" text={conflict.wanted} />
      </div>
    </Dialog>
  );
}

function Side(props: { title: string; text: string | null }) {
  return (
    <div>
      <h3>{props.title}</h3>
      <pre className="history-text" tabIndex={0}>
        {props.text ?? "(it does not exist)"}
      </pre>
    </div>
  );
}
