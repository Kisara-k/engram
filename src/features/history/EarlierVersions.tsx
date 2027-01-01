// The texts a note has had: pick one to read it, and bring it back.
import { useEffect, useRef, useState } from "react";
import { api, type NoteVersion } from "../../core/api";
import { useStore } from "../../core/store";
import { Dialog } from "../../design/ui";
import { takeBack } from "./actions";
import { when, who } from "./text";
import "./history.css";
import { toast } from "../../theme-kit/ui/toast";
import { undoing } from "./undo";

export function EarlierVersions(props: { path: string; current: string; onClose: () => void }) {
  const { path, current, onClose } = props;
  const [versions, setVersions] = useState<NoteVersion[] | null>(null);
  const [picked, setPicked] = useState<number | null>(null);
  // Only chooses the first preview.
  const opened = useRef(current);

  useEffect(() => {
    api
      .historyVersions(path)
      .then((all) => {
        setVersions(all);
        setPicked((all.find((v) => v.content !== opened.current) ?? all[0])?.change ?? null);
      })
      .catch((e) => {
        useStore.getState().fail(e);
        setVersions([]);
      });
  }, [path]);

  const version = versions?.find((v) => v.change === picked);
  const restore = async () => {
    if (!version) return;
    const outcome = await takeBack(() => api.historyRestore(path, version.change), []);
    if (outcome) {
      toast("Earlier version restored", "success", { undo: undoing(outcome.request) });
      onClose();
    }
  };

  // Mounted once there is something to focus.
  if (!versions) return null;
  return (
    <Dialog
      title="Earlier versions"
      onClose={onClose}
      foot={
        <>
          <button type="button" className="btn ghost" onClick={onClose}>
            Close
          </button>
          <button
            type="button"
            className="btn primary"
            disabled={!version || version.content === null || version.content === current}
            onClick={() => void restore()}
          >
            Restore this version
          </button>
        </>
      }
    >
      {versions.length === 0 ? (
        <p className="secondary">No earlier versions of this note are recorded yet.</p>
      ) : (
        <div className="history-versions">
          <div className="history-list" role="group" aria-label="Versions">
            {versions.map((v) => (
              <button
                key={v.change}
                type="button"
                className="hit"
                aria-pressed={v.change === picked}
                data-autofocus={v.change === picked || undefined}
                onClick={() => setPicked(v.change)}
              >
                <span className="hit-title">{when(v.at)}</span>
                <span className="hit-snippet">
                  {v.found ? "As it was before a change" : `${who(v.origin)}: ${v.label}`}
                  {v.content === current && " (as it is now)"}
                </span>
              </button>
            ))}
          </div>
          <pre className="history-text" tabIndex={0} aria-label="Preview">
            {version && (version.erased ? "This text was erased for good." : version.content)}
          </pre>
        </div>
      )}
    </Dialog>
  );
}
