// The shell: window chrome, the current view, overlays and global shortcuts.
import { type CSSProperties, useEffect, useState } from "react";
import { api, events, subscribe } from "../core/api";
import { useStore } from "../core/store";
import { AssistantView } from "../features/assistant/AssistantView";
import { GraphView } from "../features/graph/GraphView";
import { HealthView } from "../features/health/HealthView";
import { HistoryView } from "../features/history/HistoryView";
import { AddSourceView } from "../features/ingest/AddSourceView";
import { NotesView } from "../features/notes/NotesView";
import { NewNoteDialog } from "../features/notes/Sidebar";
import { ReviewView } from "../features/review/ReviewView";
import { SettingsDialog } from "../features/settings/SettingsDialog";
import { Palette } from "./Palette";
import { Toasts } from "./Toasts";
import { TopBar } from "./TopBar";
import { Welcome } from "./Welcome";

export function App() {
  const info = useStore((s) => s.info);
  const booted = useStore((s) => s.booted);
  const view = useStore((s) => s.view);
  const paletteOpen = useStore((s) => s.paletteOpen);
  const settingsOpen = useStore((s) => s.settingsOpen);
  const folders = useStore((s) => s.listing.folders);
  const [creating, setCreating] = useState(false);
  const hasVault = Boolean(info?.vault);

  useEffect(() => {
    void useStore.getState().boot();
    const stops = [
      subscribe(events.vaultChanged((e) => void useStore.getState().externalChange(e.paths, e.full))),
      // Settings can also change from the Assistant or an undo.
      subscribe(
        events.settingsChanged(() => {
          const { setInfo, fail } = useStore.getState();
          api.start().then(setInfo).catch(fail);
        }),
      ),
      subscribe(
        events.openInApp((e) => {
          const s = useStore.getState();
          if (e.what === "note" && e.path) s.open(e.path);
          else if (e.what === "history") s.go("history");
          else if (e.what === "settings") s.set({ settingsOpen: true });
          else if (e.what === "request") s.go("assistant");
          else if (e.what === "review" && e.path && Number.isFinite(Number(e.path)))
            s.openReview(Number(e.path));
        }),
      ),
    ];
    return () => stops.forEach((stop) => stop());
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = useStore.getState();
      if (!s.info?.vault) return;
      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (mod && !e.shiftKey && !e.altKey && key === "k") {
        e.preventDefault();
        s.set({ paletteOpen: !s.paletteOpen });
      } else if (mod && !e.shiftKey && !e.altKey && key === "n") {
        e.preventDefault();
        setCreating(true);
      } else if (mod && !e.shiftKey && !e.altKey && key === "d") {
        e.preventDefault();
        api
          .daily()
          .then(async (path) => {
            await s.refresh();
            s.open(path);
          })
          .catch(s.fail);
      } else if (e.altKey && e.key === "ArrowLeft") {
        e.preventDefault();
        s.back();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const look = info?.settings.appearance;
  const style = look
    ? ({ "--base-tint": look.base_tint, "--accent-choice": look.accent } as CSSProperties)
    : undefined;

  return (
    <div className="workspace" style={style} data-solid={look?.solid ? "true" : undefined}>
      <TopBar />
      {!booted ? (
        <div className="main single" />
      ) : !hasVault ? (
        <Welcome />
      ) : (
        <>
          <NotesView hidden={view !== "notes"} />
          {view === "graph" && <GraphView />}
          {view === "ingest" && <AddSourceView />}
          {view === "review" && <ReviewView />}
          {view === "assistant" && <AssistantView />}
          {view === "health" && <HealthView />}
          {view === "history" && <HistoryView />}
        </>
      )}
      {hasVault && paletteOpen && <Palette />}
      {hasVault && creating && (
        <NewNoteDialog
          folder=""
          folders={folders}
          onCreate={useStore.getState().createNote}
          onClose={() => setCreating(false)}
        />
      )}
      {info && settingsOpen && <SettingsDialog />}
      <Toasts />
    </div>
  );
}
