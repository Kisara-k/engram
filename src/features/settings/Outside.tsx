// Settings for Engram outside its main window: the capture shortcut, the tray, the notification and
// Explorer's "Send to" menu.
import { type KeyboardEvent, useEffect, useState } from "react";
import { api, errorMessage } from "../../core/api";
import { useStore } from "../../core/store";
import { keysOf } from "./keys";

function Shortcut() {
  const shortcut = useStore((s) => s.info!.settings.capture_shortcut);
  const { setInfo, fail } = useStore.getState();
  const [listening, setListening] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    api.captureShortcutProblem().then(setProblem).catch(fail);
  }, [shortcut, fail]);

  const take = async (e: KeyboardEvent) => {
    if (!listening || e.key === "Tab") return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return setListening(false);
    const keys = keysOf(e.nativeEvent);
    if (!keys) return;
    setListening(false);
    try {
      setInfo(await api.captureShortcutSet(keys));
      setProblem(null);
    } catch (error) {
      setProblem(errorMessage(error));
    }
  };

  return (
    <>
      <div className="line">
        <span className="grow">Shortcut for Capture</span>
        <button
          type="button"
          className="btn small"
          aria-label={listening ? "Press the new shortcut" : `Change the shortcut, now ${shortcut}`}
          onClick={() => setListening(true)}
          onBlur={() => setListening(false)}
          onKeyDown={(e) => void take(e)}
        >
          {listening ? "Press the new shortcut" : shortcut}
        </button>
      </div>
      {problem && (
        <p className="error-text" role="alert">
          {problem}
        </p>
      )}
      <p className="hint">
        It opens a small window over any program, for a thought or a source. On a keyboard with AltGr, a
        shortcut with Ctrl+Alt takes the place of the sign AltGr types with that key.
      </p>
    </>
  );
}

function Switch(props: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <label className="check">
      <input
        type="checkbox"
        role="switch"
        className="switch"
        checked={props.checked}
        disabled={props.disabled}
        onChange={(e) => props.onChange(e.target.checked)}
      />
      {props.label}
    </label>
  );
}

export function Outside() {
  const settings = useStore((s) => s.info!.settings);
  const { setInfo, fail } = useStore.getState();
  const [sendTo, setSendTo] = useState<boolean | null>(null);
  useEffect(() => {
    api.sendToGet().then(setSendTo).catch(fail);
  }, [fail]);
  const set = (patch: { keep_running?: boolean; notify_finished?: boolean }) =>
    void api.settingsSet(patch).then(setInfo).catch(fail);

  return (
    <div className="settings-group">
      <h3>While you work elsewhere</h3>
      <Shortcut />
      <Switch
        label="Keep running when the window is closed"
        checked={settings.keep_running ?? true}
        onChange={(keep_running) => set({ keep_running })}
      />
      <Switch
        label="Tell me when a source or a long request is finished"
        checked={settings.notify_finished}
        onChange={(notify_finished) => set({ notify_finished })}
      />
      <Switch
        label="Show Engram in the Send to menu of Explorer"
        checked={sendTo ?? false}
        disabled={sendTo === null}
        onChange={(on) => void api.sendToSet(on).then(setSendTo).catch(fail)}
      />
      <p className="hint">Files sent to Engram open in Add a source. Nothing is added until you say so.</p>
    </div>
  );
}
