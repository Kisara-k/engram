// The note editor: live preview (formatted in place) and source mode over one CodeMirror document.
// It reads and writes no files; whoever mounts it saves what `onChange` reports.
import { openUrl } from "@tauri-apps/plugin-opener";
import { EditorView } from "@codemirror/view";
import { Compartment } from "@codemirror/state";
import { type Ref, useEffect, useImperativeHandle, useMemo, useRef } from "react";
import { KIND_LABEL, useStore } from "../../../core/store";
import { noteCompletion, type EditorNames } from "./completion.ts";
import { type FileShape, toEditorText, toFileText } from "./document.ts";
import { followLinks, targetResolver, type LinkTarget } from "./links.ts";
import { linkExists } from "./preview.ts";
import {
  createEditorState,
  type EditorMode,
  external,
  modeCompartment,
  modeExtension,
  replaceDocument,
} from "./setup.ts";
import "./editor.css";

export interface NoteEditorHandle {
  /**
   * A new saved version of the file (a property change, a save from another surface, a change on
   * disk). The cursor, the scroll place and the undo history are kept. Unsaved edits are replaced,
   * so the caller settles a conflict first.
   */
  applyText(text: string, hash: string): void;
}

export interface NoteEditorProps {
  path: string;
  /** The file's text when `path` is opened. Later versions arrive through `applyText`. */
  text: string;
  /** The hash of the version `text` is. */
  hash: string;
  mode: EditorMode;
  /** The user changed the text. `baseHash` is the version the edits were made on. */
  onChange: (text: string, baseHash: string) => void;
  /** The text shown is the saved version `hash`: nothing is left to save. */
  onSaved: (hash: string) => void;
  ref?: Ref<NoteEditorHandle>;
}

interface Session {
  view: EditorView;
  shape: FileShape;
  hash: string;
}

export function NoteEditor(props: NoteEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const session = useRef<Session | null>(null);
  const resolver = useRef(new Compartment());
  const listing = useStore((s) => s.listing);
  const names = useMemo<EditorNames>(
    () => ({
      notes: listing.notes
        .filter((n) => n.kind !== "source-text")
        .map((n) => ({ name: n.name, detail: n.folder || KIND_LABEL[n.kind] || "" })),
      tags: listing.tags.map((tag) => tag.tag),
    }),
    [listing],
  );
  const exists = useMemo(() => targetResolver(listing.notes), [listing]);
  const shownMode = useRef(props.mode);
  const live = useRef({ props, names, exists });
  live.current = { props, names, exists };

  useEffect(() => {
    const parent = host.current;
    if (!parent) return;
    const { text, hash, mode, path } = live.current.props;
    const { doc, shape } = toEditorText(text);
    const follow = (link: LinkTarget) => {
      if ("web" in link) void openUrl(link.web).catch(useStore.getState().fail);
      else void useStore.getState().openTarget(link.note, path);
    };
    const view = new EditorView({
      parent,
      state: createEditorState(doc, mode, [
        resolver.current.of(linkExists.of(live.current.exists)),
        noteCompletion(() => live.current.names),
        followLinks(follow),
        EditorView.updateListener.of((update) => {
          const current = session.current;
          if (!current || !update.docChanged) return;
          if (update.transactions.every((tr) => !tr.docChanged || tr.annotation(external))) return;
          live.current.props.onChange(toFileText(update.state.doc.toString(), current.shape), current.hash);
        }),
      ]),
    });
    session.current = { view, shape, hash };
    shownMode.current = mode;
    const goto = (e: Event) => {
      const line = Math.min((e as CustomEvent<number>).detail, view.state.doc.lines);
      const at = view.state.doc.line(Math.max(1, line)).from;
      view.dispatch({
        selection: { anchor: at },
        effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 24 }),
      });
      view.focus();
    };
    window.addEventListener("engram:goto-line", goto);
    return () => {
      window.removeEventListener("engram:goto-line", goto);
      session.current = null;
      view.destroy();
    };
    // Only another note rebuilds the editor; its text, mode and names change in place below.
  }, [props.path]);

  useEffect(() => {
    const view = session.current?.view;
    if (!view || shownMode.current === props.mode) return;
    shownMode.current = props.mode;
    view.dispatch({ effects: modeCompartment.reconfigure(modeExtension(props.mode)) });
    // Lets live preview move a cursor that was inside the YAML block out of it.
    view.dispatch({ selection: view.state.selection, scrollIntoView: true });
  }, [props.mode]);

  useEffect(() => {
    session.current?.view.dispatch({ effects: resolver.current.reconfigure(linkExists.of(exists)) });
  }, [exists]);

  // The caller saved the text it was given: later edits are made on that version.
  useEffect(() => {
    const current = session.current;
    if (!current || current.hash === props.hash) return;
    current.hash = props.hash;
    if (toFileText(current.view.state.doc.toString(), current.shape) === props.text)
      live.current.props.onSaved(props.hash);
  }, [props.hash, props.text]);

  useImperativeHandle(
    props.ref,
    () => ({
      applyText(text, hash) {
        const current = session.current;
        if (!current) return;
        const { doc, shape } = toEditorText(text);
        current.shape = shape;
        current.hash = hash;
        current.view.dispatch(replaceDocument(current.view.state, doc));
        live.current.props.onSaved(hash);
      },
    }),
    [],
  );

  return <div ref={host} className="md-editor" />;
}
