// Settings: appearance and the open vault, and the Models page.
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { FolderOpen, LogOut } from "lucide-react";
import { useCallback } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { Dialog } from "../../design/ui";
import { ModelsPanel } from "../models/ModelsPanel";
import { useSettingsPart } from "../models/state";

const DEFAULT_LOOK = { base_tint: "#1e3a30", accent: "#5fd3a8", solid: false };

export function SettingsDialog() {
  const info = useStore((s) => s.info)!;
  const part = useSettingsPart((s) => s.part);
  const { setInfo, fail } = useStore.getState();
  const look = info.settings.appearance;

  // Stable: the dialog moves focus to its first field again whenever this changes.
  const close = useCallback(() => {
    useSettingsPart.setState({ part: "general" });
    useStore.getState().set({ settingsOpen: false });
  }, []);

  const setLook = (change: Partial<typeof look>) =>
    api
      .settingsSet({ appearance: { ...look, ...change } })
      .then(setInfo)
      .catch(fail);

  return (
    <Dialog
      title="Settings"
      onClose={close}
      foot={
        <button type="button" className="quiet-button" onClick={close}>
          Close
        </button>
      }
    >
      <div className="segmented settings-parts" role="group" aria-label="Part of settings">
        {(["general", "models"] as const).map((id) => (
          <button
            key={id}
            type="button"
            aria-pressed={part === id}
            // Focus starts inside the dialog also while the Models page is still loading.
            data-autofocus={part === id ? true : undefined}
            onClick={() => useSettingsPart.setState({ part: id })}
          >
            {id === "general" ? "General" : "Models"}
          </button>
        ))}
      </div>

      {part === "models" && <ModelsPanel />}

      {part === "general" && (
        <>
          <div className="settings-group">
            <h3>Appearance</h3>
            <div className="row wrap" style={{ gap: 16 }}>
              <label className="field">
                Background tint
                <input
                  type="color"
                  value={look.base_tint}
                  onChange={(e) => void setLook({ base_tint: e.target.value })}
                />
              </label>
              <label className="field">
                Accent
                <input
                  type="color"
                  value={look.accent}
                  onChange={(e) => void setLook({ accent: e.target.value })}
                />
              </label>
              <label className="check-row">
                <input
                  type="checkbox"
                  checked={look.solid}
                  onChange={(e) => void setLook({ solid: e.target.checked })}
                />
                Solid panels (no transparency)
              </label>
              <span className="grow" />
              <button type="button" className="quiet-button small" onClick={() => void setLook(DEFAULT_LOOK)}>
                Reset
              </button>
            </div>
          </div>

          {info.vault && (
            <div className="settings-group">
              <h3>Vault</h3>
              <div className="row">
                <span className="grow ellipsis muted" title={info.vault.root}>
                  {info.vault.root}
                </span>
                <button
                  type="button"
                  className="soft-button small"
                  onClick={() => void revealItemInDir(info.vault!.root).catch(fail)}
                >
                  <FolderOpen aria-hidden /> Show in Explorer
                </button>
                <button
                  type="button"
                  className="soft-button small"
                  onClick={async () => {
                    await useStore.getState().flush?.();
                    api
                      .vaultClose()
                      .then((next) => {
                        close();
                        setInfo(next);
                      })
                      .catch(fail);
                  }}
                >
                  <LogOut aria-hidden /> Switch vault
                </button>
              </div>
              <p className="hint">
                The vault is a plain folder of Markdown files. It opens in Obsidian or any editor, and nothing
                in it depends on Engram.
              </p>
            </div>
          )}
        </>
      )}
    </Dialog>
  );
}
