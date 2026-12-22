// Saying where the second brain lives, once; and the way out when that folder is not there.
import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { api, errorMessage } from "../core/api";
import { useStore } from "../core/store";

export function FirstRun() {
  const info = useStore((s) => s.info)!;
  const set = info.settings.location;
  const [chosen, setChosen] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const location = chosen ?? info.proposed_location;

  const run = async (work: () => Promise<typeof info>) => {
    setBusy(true);
    setProblem(null);
    try {
      useStore.getState().setInfo(await work());
    } catch (e) {
      setProblem(errorMessage(e));
    }
    setBusy(false);
  };

  const pick = async (from: string) => {
    const dir = await pickFolder({ directory: true, defaultPath: from });
    return typeof dir === "string" ? dir : null;
  };

  const choose = async () => {
    const dir = await pick(location);
    if (dir) {
      setChosen(dir);
      setProblem(null);
    }
  };

  const chooseAgain = async (current: string) => {
    const dir = await pick(current);
    if (dir) await run(() => api.brainSetup(dir));
  };

  return (
    <main className="first-run">
      <div className="first-card glass">
        <h2>{set ? "Engram cannot open your second brain" : "Where should your second brain live?"}</h2>
        <p className="muted">
          {set
            ? "Its folder is not there or cannot be opened. If it is on a drive, connect it and try again."
            : "It is plain Markdown files in one folder, yours to open with any editor."}
        </p>
        <p className="first-path">{set ?? location}</p>
        {problem && (
          <p className="error-text" role="alert">
            {problem}
          </p>
        )}
        <div className="row wrap">
          {set ? (
            <>
              <button
                type="button"
                className="primary-button"
                disabled={busy}
                onClick={() => void run(() => api.start())}
              >
                Try again
              </button>
              <button
                type="button"
                className="quiet-button"
                disabled={busy}
                onClick={() => void chooseAgain(set)}
              >
                Choose the folder again
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                className="primary-button"
                autoFocus
                disabled={busy}
                onClick={() => void run(() => api.brainSetup(location))}
              >
                Start
              </button>
              <button type="button" className="quiet-button" disabled={busy} onClick={() => void choose()}>
                Choose another folder
              </button>
            </>
          )}
        </div>
      </div>
    </main>
  );
}
