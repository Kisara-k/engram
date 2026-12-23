// One note: the title, the text in the readable column in one of three modes, and the slots a page
// fills with its details and sections. Saves by itself and never drops typed text.
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { ArrowLeft, Check, FolderOpen, History, LoaderCircle, Trash2, TriangleAlert } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorKind, errorMessage, type NoteDoc } from "../../core/api";
import { drawnLines } from "../../core/markdown";
import { KIND_LABEL, useStore } from "../../core/store";
import { parseFrontmatter } from "../../core/text";
import { Markdown } from "../../design/Markdown";
import { ConfirmDialog, ErrorState, IconButton, KindDot, LoadingRows } from "../../design/ui";
import { EarlierVersions } from "../history/EarlierVersions";
import { type EditorMode, NoteEditor, type NoteEditorHandle } from "./editor";
import "./notes.css";

type SaveState = "saved" | "dirty" | "saving" | "conflict" | "error";
export type NoteMode = EditorMode | "read";

const MODES: { mode: NoteMode; label: string; title: string }[] = [
  { mode: "live", label: "Write", title: "Live preview" },
  { mode: "source", label: "Source", title: "Markdown as typed" },
  { mode: "read", label: "Read", title: "Reading" },
];

/** `Journal/2026-10-14.md` reads as its date written out. */
export function journalTitle(name: string): string | null {
  const found = /^(\d{4})-(\d\d)-(\d\d)$/.exec(name);
  if (!found) return null;
  const date = new Date(Number(found[1]), Number(found[2]) - 1, Number(found[3]));
  return date.toLocaleDateString(undefined, { dateStyle: "full" });
}

/** The file text with the task box on `line` (from 1) switched. */
export function toggleTask(text: string, line: number): string {
  const lines = text.split("\n");
  const at = line - 1;
  if (lines[at] === undefined) return text;
  lines[at] = lines[at].replace(/\[([ xX])\]/, (_, box: string) => (box === " " ? "[x]" : "[ ]"));
  return lines.join("\n");
}

export function NoteSurface(props: {
  path: string;
  peek?: boolean;
  missing?: Set<string>;
  /** Between the title and the text. */
  header?: (doc: NoteDoc) => ReactNode;
  /** After the text. */
  below?: (doc: NoteDoc) => ReactNode;
  /** More buttons of the page's head. */
  actions?: (doc: NoteDoc) => ReactNode;
}) {
  const { path, peek } = props;
  const external = useStore((s) => s.external);
  const trail = useStore((s) => s.trail);
  const place = useStore((s) => s.place);
  const brainRoot = useStore((s) => s.info?.brain?.root ?? "");
  const { back, go, refresh, toast, fail, set } = useStore.getState();

  const [doc, setDoc] = useState<NoteDoc | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [mode, setMode] = useState<NoteMode>("live");
  const [state, setState] = useState<SaveState>("saved");
  const [problem, setProblem] = useState("");
  const [title, setTitle] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [versionsOf, setVersionsOf] = useState<string | null>(null);
  const closeVersions = useCallback(() => setVersionsOf(null), []);

  // A reading copy from the library opens to be read; the next note gets the mode used before.
  const before = useRef<NoteMode | null>(null);
  const copy = doc?.meta.kind === "source-text";
  const openedPath = doc?.meta.path;
  useEffect(() => {
    if (openedPath === undefined) return;
    setMode((current) => {
      if (copy) {
        before.current ??= current;
        return "read";
      }
      const restore = before.current;
      before.current = null;
      return restore ?? current;
    });
  }, [copy, openedPath]);

  // What the save routine needs, readable without re-creating it on every keystroke.
  const live = useRef({ text: "", hash: null as string | null, dirty: false, problem: "" });
  const timer = useRef<number | undefined>(undefined);
  const serial = useRef(0);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const [id] = useState(() => Symbol("note"));
  const box = useRef<HTMLElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const editor = useRef<NoteEditorHandle>(null);

  const write = useCallback(
    async (force: boolean) => {
      const { text: content, hash, dirty } = live.current;
      if (!dirty) return;
      setState("saving");
      try {
        const saved = await api.save(path, content, force ? null : hash);
        live.current.hash = saved.hash;
        live.current.problem = "";
        if (live.current.text === content) {
          live.current.dirty = false;
          setState("saved");
        } else {
          setState("dirty");
        }
        setDoc(saved);
        useStore.getState().saved(path, saved.content, saved.hash, id);
        void useStore.getState().refresh();
      } catch (e) {
        live.current.problem = errorMessage(e);
        setState(errorKind(e) === "conflict" ? "conflict" : "error");
        setProblem(errorMessage(e));
      }
    },
    [path, id],
  );

  // One write at a time: a second one would be made on the version the first is replacing.
  const save = useCallback(
    (force = false) => {
      window.clearTimeout(timer.current);
      queue.current = queue.current.then(() => write(force));
      return queue.current;
    },
    [write],
  );

  const flush = useCallback(async () => {
    await save();
    if (live.current.dirty && !live.current.problem) await save();
    if (live.current.dirty)
      throw new Error(`Your latest changes are not saved yet. ${live.current.problem}`.trim());
  }, [save]);

  /** Shows a version of the file that is already on disk. */
  const take = useCallback((loaded: NoteDoc) => {
    live.current = { text: loaded.content, hash: loaded.hash, dirty: false, problem: "" };
    setDoc(loaded);
    setText(loaded.content);
    editor.current?.applyText(loaded.content, loaded.hash);
    setState("saved");
  }, []);

  const load = useCallback(async () => {
    const ticket = ++serial.current;
    try {
      const loaded = await api.read(path);
      if (ticket !== serial.current) return;
      take(loaded);
      setTitle(loaded.meta.name);
      setLoadError(null);
    } catch (e) {
      if (ticket !== serial.current) return;
      live.current = { text: "", hash: null, dirty: false, problem: "" };
      setDoc(null);
      setLoadError(errorMessage(e));
    }
  }, [path, take]);

  useEffect(() => {
    void load();
  }, [load]);

  // Another surface or a property change saved this note: take its version in place.
  const apply = useCallback(
    (content: string, hash: string) => {
      if (live.current.dirty) {
        setState("conflict");
        setProblem("This note was saved somewhere else while you were editing it.");
        return;
      }
      live.current = { text: content, hash, dirty: false, problem: "" };
      setText(content);
      editor.current?.applyText(content, hash);
      // The properties and the rest of what is known about it changed with the text.
      void load();
    },
    [load],
  );

  useEffect(
    () =>
      useStore.getState().register({
        id,
        path,
        flush,
        apply,
        focus: () => box.current?.focus(),
      }),
    [id, path, flush, apply],
  );

  // Leaving the app or the view must not lose the last keystrokes.
  useEffect(() => {
    const onHide = () => void save();
    window.addEventListener("blur", onHide);
    return () => {
      window.removeEventListener("blur", onHide);
      void save();
    };
  }, [save]);

  // The note changed on disk (Obsidian, another editor): reload, unless there are unsaved edits.
  useEffect(() => {
    if (external.revision === 0) return;
    if (!external.full && !external.paths.includes(path)) return;
    if (live.current.dirty) {
      setState("conflict");
      setProblem("This note was changed outside Engram while you were editing it.");
    } else {
      void load();
    }
  }, [external, load, path]);

  const onChange = useCallback(
    (next: string) => {
      // The editor reports a version that was applied to it; that is not an edit.
      if (next === live.current.text) return;
      live.current.text = next;
      live.current.dirty = true;
      setText(next);
      setState((s) => (s === "conflict" ? s : "dirty"));
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => void save(), 700);
    },
    [save],
  );

  /** An edit made outside the editor (a ticked box, a link added from the panel). */
  const edit = useCallback(
    (next: string) => {
      onChange(next);
      editor.current?.applyText(next, live.current.hash ?? "");
    },
    [onChange],
  );
  const toggle = useCallback((line: number) => edit(toggleTask(live.current.text, line)), [edit]);

  const gotoLine = useCallback(
    (line: number, focus = false) => {
      if (mode !== "read") return editor.current?.gotoLine(line, focus);
      const own = body.current?.querySelector(".md-read");
      let found: Element | null = null;
      for (const el of own?.querySelectorAll("[data-line]") ?? [])
        if (el.closest(".md-read") === own && Number(el.getAttribute("data-line")) <= line) found = el;
      found?.scrollIntoView({ block: "start" });
    },
    [mode],
  );

  // Scrolling to a link's place must not repeat when only the mode changes.
  const reveal = useRef(gotoLine);
  reveal.current = gotoLine;

  // A link to a heading or a block opens the note at that place.
  const anchor = !peek && place.at === "item" && place.path === path ? place.anchor : undefined;
  const loaded = doc !== null;
  useEffect(() => {
    if (!anchor || !loaded) return;
    let alive = true;
    void api
      .section(path, anchor, 0)
      .then((found) => {
        if (alive && found.line !== null) requestAnimationFrame(() => reveal.current(found.line!));
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
    // `place` is a new object on every navigation, so the same link scrolls again.
  }, [place, anchor, loaded, path]);

  // The outline of the side panel.
  useEffect(() => {
    if (peek) return;
    const goto = (e: Event) => gotoLine((e as CustomEvent<number>).detail, true);
    window.addEventListener("engram:goto-line", goto);
    return () => window.removeEventListener("engram:goto-line", goto);
  }, [peek, gotoLine]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      // The keys go to the surface in use: the peek when focus is in it, else the page.
      const at = document.activeElement;
      if (peek ? !box.current?.contains(at) : at?.closest(".ui-side-panel")) return;
      if (e.key.toLowerCase() === "e") {
        e.preventDefault();
        setMode((m) => MODES[(MODES.findIndex((o) => o.mode === m) + 1) % MODES.length].mode);
      } else if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        void save();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [peek, save]);

  const front = useMemo(() => parseFrontmatter(text), [text]);
  // Reading leaves out what the page draws below, keeping the line numbers.
  const kind = doc?.meta.kind ?? "";
  const read = useMemo(() => {
    const lines = front.body.split("\n");
    for (const [first, last] of drawnLines(front.body, kind)) lines.fill("", first - 1, last);
    return lines.join("\n");
  }, [front.body, kind]);

  const frame = peek ? "note-peek" : "panel glass";
  const away = peek
    ? { label: "Close", onClick: () => void useStore.getState().closePeek() }
    : { label: "Back", onClick: () => void (trail.length ? back() : go({ at: "home" })) };

  if (!doc) {
    return (
      <section ref={box} className={frame} aria-label="Note" tabIndex={-1}>
        {loadError ? (
          <ErrorState
            title="This note cannot be shown."
            reason={loadError}
            actions={[{ label: "Try again", onClick: () => void load() }, away]}
          />
        ) : (
          <LoadingRows shape="text" />
        )}
      </section>
    );
  }

  const rename = async () => {
    const wanted = title.trim();
    if (!wanted || wanted === doc.meta.name) return setTitle(doc.meta.name);
    try {
      await useStore.getState().flushAll();
      const to = doc.meta.folder ? `${doc.meta.folder}/${wanted}.md` : `${wanted}.md`;
      const report = await api.rename(path, to);
      live.current.dirty = false;
      await refresh();
      useStore.getState().moved(path, report.path);
      if (report.updated.length > 0)
        toast(
          `Renamed. Links updated in ${report.updated.length} ${report.updated.length === 1 ? "note" : "notes"}.`,
          "ok",
        );
    } catch (e) {
      setTitle(doc.meta.name);
      fail(e);
    }
  };

  const remove = async () => {
    try {
      await useStore.getState().flushAll();
      await api.remove(path);
      live.current.dirty = false;
      toast(`Moved "${doc.meta.name}" to the trash folder.`, "ok");
      await refresh();
      if (peek) return void set({ peek: null });
      await back();
      // Nothing to step back to.
      if (useStore.getState().currentPath() === path) await go({ at: "collection", kind: "note" });
    } catch (e) {
      fail(e);
    }
  };

  const written = doc.meta.kind === "journal" ? journalTitle(doc.meta.name) : null;

  return (
    <section ref={box} className={frame} aria-label="Note" tabIndex={-1}>
      <div className="note-head">
        {!peek && (
          <IconButton
            className="note-back"
            label="Back (Alt+Left)"
            icon={<ArrowLeft aria-hidden />}
            disabled={trail.length === 0}
            onClick={() => void back()}
          />
        )}
        <span className="save-state" role="status">
          {state === "saving" && (
            <>
              <LoaderCircle className="spin" aria-hidden /> Saving
            </>
          )}
          {state === "saved" && (
            <>
              <Check aria-hidden /> Saved
            </>
          )}
          {state === "dirty" && "Edited"}
        </span>
        <div className="segmented" role="group" aria-label="View">
          {MODES.map((o) => (
            <button
              key={o.mode}
              type="button"
              aria-pressed={mode === o.mode}
              title={`${o.title} (Ctrl+E)`}
              onClick={() => setMode(o.mode)}
            >
              {o.label}
            </button>
          ))}
        </div>
        <IconButton
          label="Earlier versions"
          icon={<History aria-hidden />}
          onClick={() => void save().then(() => setVersionsOf(path))}
        />
        {props.actions?.(doc)}
        <IconButton
          label="Show in folder"
          icon={<FolderOpen aria-hidden />}
          onClick={() =>
            void revealItemInDir(`${brainRoot}\\${doc.meta.path.replace(/\//g, "\\")}`).catch(fail)
          }
        />
        <IconButton
          label="Delete note"
          icon={<Trash2 aria-hidden />}
          onClick={() => setConfirmDelete(true)}
        />
      </div>
      {(state === "conflict" || state === "error") && (
        <div className={`banner ${state === "error" ? "error" : ""}`} role="alert">
          <TriangleAlert aria-hidden />
          <span className="grow">{problem}</span>
          {state === "conflict" ? (
            <>
              <button
                type="button"
                className="soft-button small"
                onClick={() => {
                  live.current.dirty = false;
                  void load();
                }}
              >
                Load the version on disk
              </button>
              <button type="button" className="soft-button small" onClick={() => void save(true)}>
                Keep mine
              </button>
            </>
          ) : (
            <button type="button" className="soft-button small" onClick={() => void save()}>
              Try again
            </button>
          )}
        </div>
      )}
      <div ref={body} className="note-body">
        <div className="note-column">
          <div className="note-eyebrow">
            <KindDot kind={doc.meta.kind} /> {KIND_LABEL[doc.meta.kind] ?? doc.meta.kind}
          </div>
          {written ? (
            <h1 className="note-title">{written}</h1>
          ) : (
            <input
              className="note-title"
              aria-label="Note name"
              value={title}
              spellCheck={false}
              onChange={(e) => setTitle(e.target.value)}
              onBlur={rename}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
                if (e.key === "Escape") {
                  setTitle(doc.meta.name);
                  e.currentTarget.blur();
                }
              }}
            />
          )}
          {props.header?.(doc)}
        </div>
        <div hidden={mode === "read"}>
          <NoteEditor
            ref={editor}
            path={path}
            text={doc.content}
            hash={doc.hash}
            mode={mode === "source" ? "source" : "live"}
            drawn={doc.meta.kind}
            onChange={onChange}
            onSaved={() => {}}
          />
        </div>
        {mode === "read" && (
          <div className="reader">
            {read.trim() === "" ? (
              <p className="muted">This note is empty. Press Ctrl+E to write.</p>
            ) : (
              <Markdown
                text={read}
                from={path}
                missing={props.missing}
                lineOffset={front.lines}
                onToggle={toggle}
              />
            )}
          </div>
        )}
        {props.below && <div className="note-column note-below">{props.below(doc)}</div>}
      </div>
      {versionsOf === doc.meta.path && (
        <EarlierVersions path={versionsOf} current={text} onClose={closeVersions} />
      )}
      {confirmDelete && (
        <ConfirmDialog
          title="Delete this note?"
          action="Move to trash"
          onConfirm={remove}
          onClose={() => setConfirmDelete(false)}
        >
          "{doc.meta.name}" moves to the trash folder, where it can be recovered. Links to it stay as written.
        </ConfirmDialog>
      )}
    </section>
  );
}
