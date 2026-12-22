// Title bar: the app's own window chrome, Find or ask and the two panel switches.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BrainCircuit, Copy, Minus, PanelLeft, PanelRight, Search, Square, X } from "lucide-react";
import { useEffect, useState } from "react";
import { isBoard, useStore } from "../core/store";
import { IconButton } from "../design/ui";

export function TopBar() {
  const ready = useStore((s) => Boolean(s.info?.brain));
  const panels = useStore((s) => s.panels);
  const hasRight = useStore((s) => s.place.at === "item" && !isBoard(s.place.path));
  const { set, togglePanel } = useStore.getState();
  const [maximized, setMaximized] = useState(false);
  const win = getCurrentWindow();

  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    const sync = () => void win.isMaximized().then((m) => live && setMaximized(m));
    sync();
    void win.onResized(sync).then((unlisten) => (live ? (stop = unlisten) : unlisten()));
    return () => {
      live = false;
      stop?.();
    };
  }, [win]);

  return (
    <header className="topbar" data-tauri-drag-region>
      {ready && (
        <IconButton
          label="Navigation (Ctrl+Alt+Left)"
          icon={<PanelLeft aria-hidden />}
          pressed={panels.rail}
          onClick={() => togglePanel("rail")}
        />
      )}
      <div className="brand" data-tauri-drag-region>
        <span className="brand-icon" aria-hidden>
          <BrainCircuit />
        </span>
        <h1 data-tauri-drag-region>Engram</h1>
      </div>
      <span className="grow topbar-drag" data-tauri-drag-region />
      {ready && (
        <>
          <button
            type="button"
            className="jump"
            aria-label="Find or ask"
            title="Find or ask (Ctrl+K)"
            onClick={() => set({ paletteOpen: true })}
          >
            <Search aria-hidden />
            <span>Find or ask</span>
            <span className="kbd">Ctrl K</span>
          </button>
          <span className="grow topbar-drag" data-tauri-drag-region />
          <IconButton
            label="Connections (Ctrl+Alt+Right)"
            icon={<PanelRight aria-hidden />}
            pressed={hasRight && panels.right}
            disabled={!hasRight}
            onClick={() => togglePanel("right")}
          />
        </>
      )}
      <div className="window-controls">
        <button type="button" aria-label="Minimize" onClick={() => void win.minimize()}>
          <Minus aria-hidden />
        </button>
        <button
          type="button"
          aria-label={maximized ? "Restore" : "Maximize"}
          onClick={() => void win.toggleMaximize()}
        >
          {maximized ? <Copy aria-hidden /> : <Square aria-hidden />}
        </button>
        <button type="button" className="close" aria-label="Close" onClick={() => void win.close()}>
          <X aria-hidden />
        </button>
      </div>
    </header>
  );
}
