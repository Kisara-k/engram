// Title bar: the app's own window chrome, Find or ask and the two panel switches.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { PanelLeft, PanelRight, Search } from "lucide-react";
import { useState } from "react";
import { isBoard, useStore } from "../core/store";
import { IconButton } from "../design/ui";
import { WindowControls } from "../theme-kit/ui/WindowControls";

export function TopBar() {
  const ready = useStore((s) => Boolean(s.info?.brain));
  const panels = useStore((s) => s.panels);
  const hasRight = useStore((s) => s.place.at === "item" && !isBoard(s.place.path));
  const { set, togglePanel } = useStore.getState();
  // One object for as long as the bar is there; each call makes a new one.
  const [win] = useState(getCurrentWindow);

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
          {/* The card box of the app's icon (src-tauri/icon.svg). */}
          <svg
            viewBox="84 114 344 344"
            width="24"
            height="24"
            fill="none"
            stroke="currentColor"
            strokeWidth="28"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M112 250h80a20 20 0 0 1 18 12l6 14a20 20 0 0 0 18 12h44a20 20 0 0 0 18-12l6-14a20 20 0 0 1 18-12h80v116a34 34 0 0 1-34 34H146a34 34 0 0 1-34-34zM136 250v-54a24 24 0 0 1 24-24h192a24 24 0 0 1 24 24v54" />
          </svg>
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
            <kbd>Ctrl K</kbd>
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
      <WindowControls win={win} />
    </header>
  );
}
