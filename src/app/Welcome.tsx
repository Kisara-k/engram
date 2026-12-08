// First screen when no vault is open: create one, open an existing folder, or pick a recent one.
import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { BrainCircuit, FolderOpen, LoaderCircle, Plus } from "lucide-react";
import { useState } from "react";
import { api } from "../core/api";
import { useStore } from "../core/store";

export function Welcome() {
  const info = useStore((s) => s.info);
  const { setInfo, fail } = useStore.getState();
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const parent = (info?.settings.vault_parent ?? "C:\\Knowledge").replace(/[\\/]+$/, "");
  const clean = name.trim();
  const target = `${parent}\\${clean || "My Vault"}`;

  const run = async (work: Promise<Parameters<typeof setInfo>[0]>) => {
    setBusy(true);
    try {
      setInfo(await work);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  const openFolder = async () => {
    const dir = await pickFolder({ directory: true, defaultPath: parent });
    if (typeof dir === "string") await run(api.vaultOpen(dir));
  };

  return (
    <div className="welcome">
      <div className="welcome-card glass">
        <div className="row">
          <span className="brand-icon" aria-hidden>
            <BrainCircuit />
          </span>
          <div>
            <h2>Engram</h2>
            <p className="muted">A place for the ideas you take from books, talks and your own thinking.</p>
          </div>
        </div>

        <div className="stack">
          <label className="field">
            Name of a new vault
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && clean && !busy && void run(api.vaultCreate(target))}
              placeholder="My Vault"
              spellCheck={false}
              autoFocus
            />
            <span className="hint">Created as a folder of Markdown files at {target}</span>
          </label>
          <div className="row">
            <button
              type="button"
              className="primary-button"
              disabled={!clean || busy}
              onClick={() => void run(api.vaultCreate(target))}
            >
              {busy ? <LoaderCircle className="spin" aria-hidden /> : <Plus aria-hidden />}
              Create vault
            </button>
            <button type="button" className="soft-button" disabled={busy} onClick={() => void openFolder()}>
              <FolderOpen aria-hidden /> Open a folder
            </button>
          </div>
          <p className="hint">
            An existing Obsidian vault can be opened as it is. Engram adds nothing to it until you write.
          </p>
        </div>

        {info && info.settings.recent_vaults.length > 0 && (
          <div>
            <div className="section-label" style={{ paddingTop: 0 }}>
              Recent
            </div>
            <div className="recent">
              {info.settings.recent_vaults.slice(0, 6).map((path) => (
                <button
                  key={path}
                  type="button"
                  disabled={busy}
                  onClick={() => void run(api.vaultOpen(path))}
                >
                  <FolderOpen aria-hidden style={{ width: 15, height: 15, color: "var(--muted)" }} />
                  <b>{path.split(/[\\/]/).filter(Boolean).pop()}</b>
                  <small>{path}</small>
                </button>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
