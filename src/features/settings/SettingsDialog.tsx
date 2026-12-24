// Settings: the connection to Franziska, the location of the second brain, how the window looks and
// the Models page.
import { useCallback, useEffect, useState } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { Dialog } from "../../design/ui";
import { AppearanceSettings } from "../../theme-kit/ui/AppearanceSettings";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { ModelsPanel } from "../models/ModelsPanel";
import { type SettingsPart, useSettingsPart } from "../models/state";
import { Location } from "./Location";
import "./settings.css";

const PARTS: { value: SettingsPart; label: string }[] = [
  { value: "general", label: "General" },
  { value: "appearance", label: "Appearance" },
  { value: "models", label: "Models" },
];

function General() {
  const allowed = useStore((s) => s.info!.settings.franziska_access);
  const { setInfo, fail } = useStore.getState();
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    api.franziskaStatus().then(setFailure).catch(fail);
  }, [allowed, fail]);
  return (
    <>
      <div className="settings-group">
        <h3>Franziska</h3>
        <label className="check">
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={allowed}
            onChange={(e) => void api.franziskaAccessSet(e.target.checked).then(setInfo).catch(fail)}
          />
          Franziska can use Engram
        </label>
        <p className="hint">
          She can read your notes and ask Engram to make changes. Changes are in History and can be undone.
        </p>
        {allowed && failure && (
          <p className="hint" role="alert">
            The connection is not running: {failure}
          </p>
        )}
      </div>
      <Location />
    </>
  );
}

export function SettingsDialog() {
  const part = useSettingsPart((s) => s.part);

  // Stable: the dialog moves focus to its first field again whenever this changes.
  const close = useCallback(() => {
    useSettingsPart.setState({ part: "general" });
    useStore.getState().set({ settingsOpen: false });
  }, []);

  return (
    <Dialog
      title="Settings"
      onClose={close}
      foot={
        <button type="button" className="btn ghost" onClick={close}>
          Close
        </button>
      }
    >
      {/* Focus starts here also while a part is still loading. */}
      <div data-autofocus>
        <ToggleBar
          aria-label="Part of settings"
          options={PARTS}
          value={part}
          onChange={(next) => useSettingsPart.setState({ part: next })}
        />
      </div>
      {part === "general" && <General />}
      {part === "appearance" && <AppearanceSettings />}
      {part === "models" && <ModelsPanel />}
    </Dialog>
  );
}
