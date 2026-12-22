// One note: title (rename), source editor or reading view, autosave with conflict detection.
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  ArrowLeft,
  Check,
  Eye,
  FolderOpen,
  History,
  LoaderCircle,
  PencilLine,
  Trash2,
  TriangleAlert,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorKind, errorMessage, type NoteDoc } from "../../core/api";
import { KIND_LABEL, useStore } from "../../core/store";
import { appendUnderHeading, parseFrontmatter, relativeTime } from "../../core/text";
import { Markdown } from "../../design/Markdown";
import { ConfirmDialog, ErrorState, KindDot, LoadingRows } from "../../design/ui";
import { EarlierVersions } from "../history/EarlierVersions";
import { Editor } from "./Editor";
import "./notes.css";

type SaveState = "saved" | "dirty" | "saving" | "conflict" | "error";

export function NoteView(props: { path: string; peek?: boolean; missing?: Set<string> }) {
  const { path, peek } = props;
  const listing = useStore((s) => s.listing);
  const external = useStore((s) => s.external);
  const trail = useStore((s) => s.trail);
  const brainRoot = useStore((s) => s.info?.brain?.root ?? "");
  const { openTarget, back, go, refresh, toast, fail, set } = useStore.getState();

  const [doc, setDoc] = useState<NoteDoc | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [docKey, setDocKey] = useState("");
  const [mode, setMode] = useState<"edit" | "read">("read");
  const [state, setState] = useState<SaveState>("saved");
  const [problem, setProblem] = useState("");
  const [title, setTitle] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [versionsOf, setVersionsOf] = useState<string | null>(null);
  const closeVersions = useCallback(() => setVersionsOf(null), []);

  // What the save routine needs, readable without re-creating it on every keystroke.
  const live = useRef({ text: "", hash: null as string | null, dirty: false, problem: "" });
  const timer = useRef<number | undefined>(undefined);
  const serial = useRef(0);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const [id] = useState(() => Symbol("note"));
  const box = useRef<HTMLElement>(null);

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

  const load = useCallback(
    async (keepMode = false) => {
      const ticket = ++serial.current;
      try {
        const loaded = await api.read(path);
        if (ticket !== serial.current) return;
        live.current = { text: loaded.content, hash: loaded.hash, dirty: false, problem: "" };
        setDoc(loaded);
        setLoadError(null);
        setText(loaded.content);
        setTitle(loaded.meta.name);
        // The ticket rebuilds the editor even when the text is the one it was first opened with.
        setDocKey(`${path}#${ticket}`);
        setState("saved");
        if (!keepMode) setMode(parseFrontmatter(loaded.content).body.trim() === "" ? "edit" : "read");
      } catch (e) {
        if (ticket !== serial.current) return;
        live.current = { text: "", hash: null, dirty: false, problem: "" };
        setDoc(null);
        setLoadError(errorMessage(e));
      }
    },
    [path],
  );

  useEffect(() => {
    void load();
  }, [load]);

  // Another surface saved this note: take its version in place.
  const apply = useCallback((content: string, hash: string) => {
    if (live.current.dirty) {
      setState("conflict");
      setProblem("This note was saved somewhere else while you were editing it.");
      return;
    }
    live.current = { text: content, hash, dirty: false, problem: "" };
    setText(content);
    setDoc((d) => d && { ...d, content, hash });
  }, []);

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
      void load(true);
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

  // Other parts add a link line to the page's note; the peek is not the page.
  useEffect(() => {
    if (peek) return;
    set({
      insertLink: (name, reason) => {
        const line = reason ? `- [[${name}]]: ${reason}` : `- [[${name}]]`;
        onChange(appendUnderHeading(live.current.text, "Related", line));
      },
    });
    return () => set({ insertLink: null });
  }, [peek, onChange, set]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      // The keys go to the surface in use: the peek when focus is in it, else the page.
      const at = document.activeElement;
      if (peek ? !box.current?.contains(at) : at?.closest(".ui-side-panel")) return;
      if (e.key.toLowerCase() === "e") {
        e.preventDefault();
        setMode((m) => (m === "edit" ? "read" : "edit"));
      } else if (e.key.toLowerCase() === "s") {
        e.preventDefault();
        void save();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [peek, save]);

  const names = useMemo(
    () => ({
      notes: listing.notes
        .filter((n) => n.kind !== "source-text")
        .map((n) => ({ name: n.name, detail: n.folder || KIND_LABEL[n.kind] || "" })),
      tags: listing.tags.map((tg) => tg.tag),
    }),
    [listing],
  );
  const front = useMemo(() => parseFrontmatter(text), [text]);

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

  return (
    <section ref={box} className={frame} aria-label="Note" tabIndex={-1}>
      <div className="note-head">
        {!peek && (
          <button
            type="button"
            className="icon-button"
            aria-label="Back"
            title="Back (Alt+Left)"
            disabled={trail.length === 0}
            onClick={() => void back()}
          >
            <ArrowLeft aria-hidden />
          </button>
        )}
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
          <button
            type="button"
            aria-pressed={mode === "read"}
            title="Reading view (Ctrl+E)"
            onClick={() => setMode("read")}
          >
            <Eye aria-hidden /> Read
          </button>
          <button
            type="button"
            aria-pressed={mode === "edit"}
            title="Edit the Markdown source (Ctrl+E)"
            onClick={() => setMode("edit")}
          >
            <PencilLine aria-hidden /> Edit
          </button>
        </div>
        <button
          type="button"
          className="icon-button"
          aria-label="Earlier versions"
          title="Earlier versions"
          onClick={() => void save().then(() => setVersionsOf(path))}
        >
          <History aria-hidden />
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label="Show in folder"
          title="Show in folder"
          onClick={() =>
            void revealItemInDir(`${brainRoot}\\${doc.meta.path.replace(/\//g, "\\")}`).catch(fail)
          }
        >
          <FolderOpen aria-hidden />
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label="Delete note"
          title="Delete note"
          onClick={() => setConfirmDelete(true)}
        >
          <Trash2 aria-hidden />
        </button>
      </div>
      <div className="note-meta">
        <span className="chip">
          <KindDot kind={doc.meta.kind} /> {KIND_LABEL[doc.meta.kind] ?? doc.meta.kind}
        </span>
        <span>{doc.meta.words.toLocaleString()} words</span>
        <span>Edited {relativeTime(doc.meta.mtime)}</span>
        {doc.meta.tags.map((tag) => (
          <button
            key={tag}
            type="button"
            className="chip pill"
            onClick={() => void go({ at: "topic", topic: tag })}
          >
            #{tag}
          </button>
        ))}
      </div>
      {(state === "conflict" || state === "error") && (
        <div className={`banner ${state === "error" ? "error" : ""}`} role="alert">
          <TriangleAlert aria-hidden />
          <span className="grow">{problem}</span>
          {state === "conflict" ? (
            <>
              <button type="button" className="soft-button small" onClick={() => void load(true)}>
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
      <div className="note-body">
        {mode === "edit" ? (
          <Editor
            docKey={docKey}
            value={text}
            names={names}
            onChange={onChange}
            onFollow={(target) => void openTarget(target, doc.meta.path)}
          />
        ) : (
          <div onDoubleClick={() => setMode("edit")}>
            {front.fields.length > 0 && (
              <div className="props">
                {front.fields
                  .filter(([key]) => key !== "tags" && key !== "type")
                  .map(([key, value]) => {
                    const shown = Array.isArray(value) ? value.join(", ") : value;
                    const link = /^\[\[([^\]|#]+).*\]\]$/.exec(shown);
                    return (
                      <span key={key} className="prop">
                        <b>{key}</b>
                        {link ? (
                          <a
                            href="#"
                            onClick={(e) => {
                              e.preventDefault();
                              void openTarget(link[1], doc.meta.path);
                            }}
                          >
                            {link[1].split("/").pop()}
                          </a>
                        ) : (
                          <span className="ellipsis">{shown}</span>
                        )}
                      </span>
                    );
                  })}
              </div>
            )}
            <div className="reader">
              {front.body.trim() === "" ? (
                <p className="muted">This note is empty. Double-click or press Ctrl+E to write.</p>
              ) : (
                <Markdown text={front.body} from={path} missing={props.missing} />
              )}
            </div>
          </div>
        )}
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
