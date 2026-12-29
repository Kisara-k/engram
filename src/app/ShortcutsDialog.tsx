// The list of all shortcuts, opened with "?" or from Find or ask.
import { useState } from "react";
import { useStore } from "../core/store";
import { Dialog } from "../design/ui";
import { byPlace, SHORTCUTS } from "./shortcuts";

export function ShortcutsDialog() {
  const [close] = useState(() => () => useStore.getState().set({ shortcutsOpen: false }));
  return (
    <Dialog title="Keyboard shortcuts" onClose={close}>
      {/* Takes the keyboard, so that the arrows scroll the list. */}
      <div className="shortcuts" tabIndex={0} data-autofocus role="group" aria-label="Shortcuts">
        {byPlace(SHORTCUTS).map(([where, all]) => (
          <section key={where} aria-label={where}>
            <h3>{where}</h3>
            <dl>
              {all.map((one) => (
                <div key={one.does}>
                  <dt>{one.does}</dt>
                  <dd>
                    {one.keys.map((keys) => (
                      <kbd key={keys} className="kbd">
                        {keys.replace(/\+(?=.)/g, " ")}
                      </kbd>
                    ))}
                  </dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </Dialog>
  );
}
