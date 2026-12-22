// The shell: window chrome, the rail, the routed view, overlays and global shortcuts.
import { type CSSProperties, useEffect } from "react";
import { api, events, subscribe } from "../core/api";
import { useStore } from "../core/store";
import { LinkPreviewCard } from "../design/LinkPreviewCard";
import { SettingsDialog } from "../features/settings/SettingsDialog";
import { FirstRun } from "./FirstRun";
import { NewNote } from "./NewNote";
import { Palette } from "./Palette";
import { Rail } from "./Rail";
import { Stage } from "./Stage";
import { Toasts } from "./Toasts";
import { TopBar } from "./TopBar";

/** Below this width the rail shows icons only and the right panel lies over the content; the same
 * number as the media queries of shell.css. */
const WIDE_FROM = 1100;
const NARROW = `(max-width: ${WIDE_FROM - 1}px)`;

/** The shortcuts that work everywhere once the second brain is open. */
export function shortcut(e: KeyboardEvent): void {
  const s = useStore.getState();
  if (!s.info?.brain) return;
  const mod = e.ctrlKey || e.metaKey;
  const key = e.key.toLowerCase();
  if (mod && e.altKey && !e.shiftKey && (key === "arrowleft" || key === "arrowright")) {
    s.togglePanel(key === "arrowleft" ? "rail" : "right");
  } else if (mod && !e.shiftKey && !e.altKey && key === "k") {
    s.set({ paletteOpen: !s.paletteOpen });
  } else if (mod && !e.shiftKey && !e.altKey && key === "n") {
    s.set({ newNoteOpen: true });
  } else if (mod && !e.shiftKey && !e.altKey && key === "d") {
    void s.openJournal();
  } else if (!mod && e.altKey && key === "arrowleft") {
    void s.back();
  } else return;
  e.preventDefault();
}

export function App() {
  const info = useStore((s) => s.info);
  const booted = useStore((s) => s.booted);
  const rail = useStore((s) => s.panels.rail);
  const paletteOpen = useStore((s) => s.paletteOpen);
  const settingsOpen = useStore((s) => s.settingsOpen);
  const newNoteOpen = useStore((s) => s.newNoteOpen);
  const ready = Boolean(info?.brain);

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
          if (e.what === "note" && e.path) void s.open(e.path);
          else if (e.what === "history") void s.go({ at: "history" });
          else if (e.what === "settings") s.set({ settingsOpen: true });
          else if (e.what === "request") void s.go({ at: "assistant" });
          else if (e.what === "review" && e.path && Number.isFinite(Number(e.path)))
            void s.openReview(Number(e.path));
        }),
      ),
    ];
    return () => stops.forEach((stop) => stop());
  }, []);

  useEffect(() => {
    const media = window.matchMedia(NARROW);
    const sync = () => useStore.getState().setNarrow(media.matches);
    sync();
    media.addEventListener("change", sync);
    // Ahead of the editor, which has its own meaning for some arrow keys.
    const panels = (e: KeyboardEvent) => {
      if (e.altKey && (e.ctrlKey || e.metaKey) && e.key.startsWith("Arrow")) shortcut(e);
    };
    const others = (e: KeyboardEvent) => {
      if (!(e.altKey && (e.ctrlKey || e.metaKey))) shortcut(e);
    };
    window.addEventListener("keydown", panels, true);
    window.addEventListener("keydown", others);
    return () => {
      media.removeEventListener("change", sync);
      window.removeEventListener("keydown", panels, true);
      window.removeEventListener("keydown", others);
    };
  }, []);

  const look = info?.settings.appearance;
  const style = look
    ? ({ "--base-tint": look.base_tint, "--accent-choice": look.accent } as CSSProperties)
    : undefined;

  return (
    <div className="workspace" style={style} data-solid={look?.solid ? "true" : undefined}>
      <TopBar />
      {!booted || !info ? (
        <div className="main single" />
      ) : !ready ? (
        <FirstRun />
      ) : (
        <div className="shell">
          {rail && <Rail />}
          <Stage />
        </div>
      )}
      {ready && paletteOpen && <Palette />}
      {ready && newNoteOpen && <NewNote />}
      {info && settingsOpen && <SettingsDialog />}
      <LinkPreviewCard />
      <Toasts />
    </div>
  );
}
