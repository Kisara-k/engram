// Settings: the connection for agents, the location of the second brain, its kinds, how the window looks and
// the Models page.
import { useCallback, useEffect, useState } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { Dialog } from "../../design/ui";
import { AppearanceSettings } from "../../theme-kit/ui/AppearanceSettings";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import { ModelsPanel } from "../models/ModelsPanel";
import { type SettingsPart, useSettingsPart } from "../models/state";
import { Kinds } from "./Kinds";
import { Location } from "./Location";
import { Outside } from "./Outside";
import "./settings.css";

const PARTS: { value: SettingsPart; label: string }[] = [
  { value: "general", label: "General" },
  { value: "kinds", label: "Kinds" },
  { value: "appearance", label: "Appearance" },
  { value: "models", label: "Models" },
];

function General() {
  const allowed = useStore((s) => s.info!.settings.agent_access);
  const { setInfo, fail } = useStore.getState();
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    api.agentStatus().then(setFailure).catch(fail);
  }, [allowed, fail]);
  return (
    <>
      <div className="settings-group">
        <h3>Connected agents</h3>
        <label className="check">
          <input
            type="checkbox"
            role="switch"
            className="switch"
            checked={allowed}
            onChange={(e) => void api.agentAccessSet(e.target.checked).then(setInfo).catch(fail)}
          />
          Connected agents can use Engram
        </label>
        <p className="hint">
          They can read your notes and ask Engram to make changes. Changes are in History and can be undone.
        </p>
        {allowed && failure && (
          <p className="hint" role="alert">
            The connection is not running: {failure}
          </p>
        )}
      </div>
      <Outside />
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
      {part === "kinds" && <Kinds />}
      {part === "appearance" && <AppearanceSettings />}
      {part === "models" && <ModelsPanel />}
    </Dialog>
  );
}
