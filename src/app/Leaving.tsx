// Closing the window and quitting: what is still being typed is written first. The first time the
// window is closed, the owner chooses whether Engram keeps running.
import { useCallback, useEffect, useState } from "react";
import { api, errorMessage, events, subscribe } from "../core/api";
import { useStore } from "../core/store";
import { ConfirmDialog, Dialog } from "../design/ui";

type State = { at: "idle" } | { at: "asking" } | { at: "unsaved"; reason: string };

export function Leaving() {
  const [state, setState] = useState<State>({ at: "idle" });
  const shortcut = useStore((s) => s.info?.settings.capture_shortcut);
  const idle = useCallback(() => setState({ at: "idle" }), []);

  const leave = useCallback(async (quit: boolean) => {
    const { fail, flushAll } = useStore.getState();
    try {
      await flushAll();
    } catch (e) {
      if (quit) setState({ at: "unsaved", reason: errorMessage(e) });
      else fail(e);
      return void api.leaveStay().catch(fail);
    }
    await api.leaveGo(quit).catch(fail);
  }, []);

  useEffect(
    () =>
      subscribe(
        events.leaving((way) => {
          void api.leaveHeard().catch(() => {});
          if (way === "ask") setState({ at: "asking" });
          else void leave(way === "quit");
        }),
      ),
    [leave],
  );

  const choose = async (keep: boolean) => {
    const { fail, setInfo } = useStore.getState();
    try {
      setInfo(await api.settingsSet({ keep_running: keep }));
    } catch (e) {
      fail(e);
      // Quitting does not depend on remembering the choice.
      if (keep) return;
    }
    idle();
    await leave(!keep);
  };

  if (state.at === "asking")
    return (
      <Dialog
        title="Keep Engram running?"
        narrow
        onClose={idle}
        foot={
          <>
            <button type="button" className="btn ghost" onClick={() => void choose(false)}>
              Quit Engram
            </button>
            <button type="button" className="btn primary" data-autofocus onClick={() => void choose(true)}>
              Keep running
            </button>
          </>
        }
      >
        <p>
          Engram can stay by the clock when its window is closed. {shortcut ?? "The shortcut"} then still
          opens Capture, and sources are read to the end. To end it, right-click its icon there and choose
          Quit.
        </p>
        <p className="hint">Engram does the same the next time. You can change this in Settings.</p>
      </Dialog>
    );
  if (state.at === "unsaved")
    return (
      <ConfirmDialog
        title="Some changes are not saved"
        action="Quit anyway"
        onConfirm={() => api.leaveGo(true).catch(useStore.getState().fail)}
        onClose={idle}
      >
        <p>{state.reason}</p>
        <p>If you quit now, these changes are lost.</p>
      </ConfirmDialog>
    );
  return null;
}
