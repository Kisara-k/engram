// Title bar: the app's own window chrome, the view switcher, quick find and settings.
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  BookOpenText,
  BrainCircuit,
  Copy,
  HeartPulse,
  History,
  MessagesSquare,
  Minus,
  Network,
  NotebookText,
  Search,
  Settings as SettingsIcon,
  Square,
  X,
} from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useStore, type View } from "../core/store";

const VIEWS: { id: View; label: string; icon: ReactNode }[] = [
  { id: "assistant", label: "Assistant", icon: <MessagesSquare aria-hidden /> },
  { id: "notes", label: "Notes", icon: <NotebookText aria-hidden /> },
  { id: "graph", label: "Graph", icon: <Network aria-hidden /> },
  { id: "ingest", label: "Add a source", icon: <BookOpenText aria-hidden /> },
  { id: "health", label: "Health", icon: <HeartPulse aria-hidden /> },
  { id: "history", label: "History", icon: <History aria-hidden /> },
];

export function TopBar() {
  const view = useStore((s) => s.view);
  const vault = useStore((s) => s.info?.vault);
  const { go, set } = useStore.getState();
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
      <div className="brand" data-tauri-drag-region>
        <span className="brand-icon" aria-hidden>
          <BrainCircuit />
        </span>
        <h1 data-tauri-drag-region>Engram</h1>
        {vault && (
          <span className="vault-name ellipsis" title={vault.root} data-tauri-drag-region>
            {vault.name}
          </span>
        )}
      </div>
      {vault && (
        <nav className="nav" aria-label="Views">
          {VIEWS.map((v) => (
            <button
              key={v.id}
              type="button"
              aria-current={view === v.id || (view === "review" && v.id === "assistant") ? "page" : undefined}
              onClick={() => go(v.id)}
            >
              {v.icon}
              {v.label}
            </button>
          ))}
        </nav>
      )}
      <span className="grow topbar-drag" data-tauri-drag-region />
      {vault && (
        <button
          type="button"
          className="jump"
          aria-label="Find or create a note"
          title="Find or create a note (Ctrl+K)"
          onClick={() => set({ paletteOpen: true })}
        >
          <Search aria-hidden />
          <span>Find or create a note</span>
          <span className="kbd">Ctrl K</span>
        </button>
      )}
      <button
        type="button"
        className="icon-button"
        aria-label="Settings"
        title="Settings"
        onClick={() => set({ settingsOpen: true })}
      >
        <SettingsIcon aria-hidden />
      </button>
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
