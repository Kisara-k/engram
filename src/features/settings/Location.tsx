// Where the second brain lives: show it in the file manager, or move it to another folder.
import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { FolderInput, FolderOpen } from "lucide-react";
import { useState } from "react";
import { api, errorMessage, events, subscribe } from "../../core/api";
import { useStore } from "../../core/store";

type Move =
  | { at: "idle" }
  | { at: "moving"; done: number; total: number }
  | { at: "moved"; from: string }
  | { at: "failed"; reason: string };

export function Location() {
  const root = useStore((s) => s.info?.brain?.root);
  const [move, setMove] = useState<Move>({ at: "idle" });
  if (!root) return null;

  const start = async () => {
    const { fail, flushAll, setInfo } = useStore.getState();
    const chosen = await pickFolder({ directory: true, title: "Choose an empty folder" }).catch(fail);
    if (typeof chosen !== "string") return;
    setMove({ at: "moving", done: 0, total: 0 });
    const stop = subscribe(events.brainMove(({ done, total }) => setMove({ at: "moving", done, total })));
    try {
      // What is still being typed goes to the old place first, and is copied with the rest.
      await flushAll();
      setInfo(await api.brainMove(chosen));
      setMove({ at: "moved", from: root });
    } catch (e) {
      setMove({ at: "failed", reason: errorMessage(e) });
    } finally {
      stop();
    }
  };

  const moving = move.at === "moving";
  return (
    <div className="settings-group">
      <h3>Location</h3>
      <div className="row">
        <span className="grow location-path secondary">{root}</span>
        <button
          type="button"
          className="btn ghost small"
          onClick={() => void revealItemInDir(root).catch(useStore.getState().fail)}
        >
          <FolderOpen aria-hidden /> Show in folder
        </button>
        <button type="button" className="btn ghost small" disabled={moving} onClick={() => void start()}>
          <FolderInput aria-hidden /> Move
        </button>
      </div>
      {move.at === "moving" && (
        <div role="status" className="move-state">
          <span
            className="progress-bar"
            role="progressbar"
            aria-label="Copying"
            aria-valuemax={move.total || undefined}
            aria-valuenow={move.total ? move.done : undefined}
          >
            <span style={{ width: `${move.total ? (100 * move.done) / move.total : 0}%` }} />
          </span>
          <p className="hint">
            {move.total ? `Copying ${move.done} of ${move.total} files.` : "Preparing to copy."}
          </p>
        </div>
      )}
      {move.at === "moved" && (
        <p className="hint" role="status">
          Moved. The old folder, {move.from}, still holds its copy; delete it yourself when you no longer want
          it.
        </p>
      )}
      {move.at === "failed" && (
        <p className="error-text" role="alert">
          {move.reason}
        </p>
      )}
      <p className="hint">
        Your second brain is a plain folder of Markdown files. It opens in Obsidian or any editor, and nothing
        in it depends on Engram.
      </p>
    </div>
  );
}
