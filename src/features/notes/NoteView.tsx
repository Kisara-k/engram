// The open note: title (rename), source editor or reading view, autosave with conflict detection.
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
import { ConfirmDialog, Empty, KindDot } from "../../design/ui";
import { EarlierVersions } from "../history/EarlierVersions";
import { Editor } from "./Editor";

type SaveState = "saved" | "dirty" | "saving" | "conflict" | "error";

export function NoteView(props: { missing: Set<string> }) {
  const current = useStore((s) => s.current);
  const listing = useStore((s) => s.listing);
  const external = useStore((s) => s.external);
  const trail = useStore((s) => s.trail);
  const vaultRoot = useStore((s) => s.info?.vault?.root ?? "");
  const { openTarget, back, refresh, toast, fail, set } = useStore.getState();

  const [doc, setDoc] = useState<NoteDoc | null>(null);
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
  const live = useRef({ path: null as string | null, text: "", hash: null as string | null, dirty: false });
  const timer = useRef<number | undefined>(undefined);
  const serial = useRef(0);

  const save = useCallback(async (force = false) => {
    window.clearTimeout(timer.current);
    const { path, text: content, hash, dirty } = live.current;
    if (!path || !dirty) return;
    setState("saving");
    try {
      const saved = await api.save(path, content, force ? null : hash);
      if (live.current.path !== path) return;
      live.current.hash = saved.hash;
      if (live.current.text === content) {
        live.current.dirty = false;
        setState("saved");
      } else {
        setState("dirty");
      }
      setDoc(saved);
      void useStore.getState().refresh();
    } catch (e) {
      if (live.current.path !== path) return;
      setState(errorKind(e) === "conflict" ? "conflict" : "error");
      setProblem(errorMessage(e));
    }
  }, []);

  const load = useCallback(async (path: string, keepMode = false) => {
    const ticket = ++serial.current;
    try {
      const loaded = await api.read(path);
      if (ticket !== serial.current) return;
      live.current = { path, text: loaded.content, hash: loaded.hash, dirty: false };
      setDoc(loaded);
      setText(loaded.content);
      setTitle(loaded.meta.name);
      // The ticket rebuilds the editor even when the text is the one it was first opened with.
      setDocKey(`${path}#${ticket}`);
      setState("saved");
      if (!keepMode) setMode(parseFrontmatter(loaded.content).body.trim() === "" ? "edit" : "read");
    } catch (e) {
      if (ticket !== serial.current) return;
      setDoc(null);
      live.current = { path: null, text: "", hash: null, dirty: false };
      useStore.getState().fail(e);
    }
  }, []);

  // Another note was chosen: write what is pending for the old one, then load the new one.
  useEffect(() => {
    let alive = true;
    void (async () => {
      await save();
      if (!alive) return;
      if (current) await load(current);
      else {
        live.current = { path: null, text: "", hash: null, dirty: false };
        setDoc(null);
      }
    })();
    return () => {
      alive = false;
    };
  }, [current, load, save]);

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
    const path = live.current.path;
    if (!path || external.revision === 0) return;
    if (!external.full && !external.paths.includes(path)) return;
    // Removed or renamed: the choice of the open note follows, there is nothing to reload.
    if (!useStore.getState().listing.notes.some((n) => n.path === path)) return;
    if (live.current.dirty) {
      setState("conflict");
      setProblem("This note was changed outside Engram while you were editing it.");
    } else {
      void load(path, true);
    }
  }, [external, load]);

  const onChange = useCallback(
    (next: string) => {
      live.current.text = next;
      live.current.dirty = true;
      setText(next);
      setState((s) => (s === "conflict" ? s : "dirty"));
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => void save(), 700);
    },
    [save],
  );

  // Hooks other parts use: flush before an action that reads the file, and add a link line.
  useEffect(() => {
    set({
      flush: () => save(),
      insertLink: (name, reason) => {
        const line = reason ? `- [[${name}]]: ${reason}` : `- [[${name}]]`;
        onChange(appendUnderHeading(live.current.text, "Related", line));
      },
    });
    return () => set({ flush: null, insertLink: null });
  }, [save, onChange, set]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || useStore.getState().view !== "notes") return;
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
  }, [save]);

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

  if (!current || !doc) {
    return (
      <section className="panel glass">
        <Empty icon={<PencilLine aria-hidden />} title="No note open">
          <p>Pick a note on the left, or press Ctrl+K to open or create one by name.</p>
        </Empty>
      </section>
    );
  }

  const rename = async () => {
    const wanted = title.trim();
    if (!wanted || wanted === doc.meta.name) return setTitle(doc.meta.name);
    try {
      await save();
      const to = doc.meta.folder ? `${doc.meta.folder}/${wanted}.md` : `${wanted}.md`;
      const report = await api.rename(doc.meta.path, to);
      live.current.path = null;
      set({ current: report.path });
      await refresh();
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
      live.current.dirty = false;
      await api.remove(doc.meta.path);
      toast(`Moved "${doc.meta.name}" to the vault's .trash folder.`, "ok");
      set({ current: null });
      await refresh();
    } catch (e) {
      fail(e);
    }
  };

  return (
    <section className="panel glass" aria-label="Note">
      <div className="note-head">
        <button
          type="button"
          className="icon-button"
          aria-label="Back"
          title="Back (Alt+Left)"
          disabled={trail.length === 0}
          onClick={back}
        >
          <ArrowLeft aria-hidden />
        </button>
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
          onClick={() => void save().then(() => setVersionsOf(doc.meta.path))}
        >
          <History aria-hidden />
        </button>
        <button
          type="button"
          className="icon-button"
          aria-label="Show in Explorer"
          title="Show in Explorer"
          onClick={() =>
            void revealItemInDir(`${vaultRoot}\\${doc.meta.path.replace(/\//g, "\\")}`).catch(fail)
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
        {doc.meta.folder && <span>{doc.meta.folder}</span>}
        <span>{doc.meta.words.toLocaleString()} words</span>
        <span>Edited {relativeTime(doc.meta.mtime)}</span>
        {doc.meta.tags.map((tag) => (
          <button key={tag} type="button" className="chip pill" onClick={() => set({ tagFilter: tag })}>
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
              <button
                type="button"
                className="soft-button small"
                onClick={() => void load(doc.meta.path, true)}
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
                <Markdown text={front.body} from={doc.meta.path} missing={props.missing} />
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
          "{doc.meta.name}" moves to the vault's .trash folder, where it can be recovered. Links to it stay as
          written.
        </ConfirmDialog>
      )}
    </section>
  );
}
