// The note editor: live preview (formatted in place) and source mode over one CodeMirror document.
// It reads and writes no files; whoever mounts it saves what `onChange` reports.
import { openUrl } from "@tauri-apps/plugin-opener";
import { EditorView } from "@codemirror/view";
import { Compartment } from "@codemirror/state";
import { type Ref, useEffect, useImperativeHandle, useRef } from "react";
import { useStore } from "../../../core/store";
import { hidePreview, showPreview } from "../../../design/linkPreview";
import { atHandInEditor } from "../../athand/editor.ts";
import { drawnBy } from "./blocks.tsx";
import { notePath } from "./pictureWidget.tsx";
import { noteCompletion } from "./completion.ts";
import { type FileShape, toEditorText, toFileText } from "./document.ts";
import { followLinks, type LinkTarget } from "./links.ts";
import { linkExists } from "./preview.ts";
import {
  createEditorState,
  type EditorMode,
  external,
  modeCompartment,
  modeExtension,
  replaceDocument,
} from "./setup.ts";
import { useVaultNames } from "./vaultNames.ts";
import "./editor.css";

export interface NoteEditorHandle {
  /**
   * A new saved version of the file (a property change, a save from another surface, a change on
   * disk). The cursor, the scroll place and the undo history are kept. Unsaved edits are replaced,
   * so the caller settles a conflict first.
   */
  applyText(text: string, hash: string): void;
  /** Scrolls the file line (from 1) to the top; `focus` also puts the cursor there. */
  gotoLine(line: number, focus?: boolean): void;
  /** Takes the keyboard with the cursor after the last character. */
  focusEnd(): void;
}

export interface NoteEditorProps {
  path: string;
  /** The file's text when `path` is opened. Later versions arrive through `applyText`. */
  text: string;
  /** The hash of the version `text` is. */
  hash: string;
  mode: EditorMode;
  /** The kind whose page draws parts of the text itself, left out of live preview. */
  drawn?: string;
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
  const drawing = useRef(new Compartment());
  const { names, exists } = useVaultNames();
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
        notePath.of(path),
        drawing.current.of(drawnBy.of(live.current.props.drawn ?? "")),
        noteCompletion(() => live.current.names),
        followLinks(follow, (note, at) => (note ? showPreview(note, path, at) : hidePreview())),
        atHandInEditor(path),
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
    return () => {
      session.current = null;
      // A link followed from here takes the pointer's preview of it along.
      hidePreview();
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

  useEffect(() => {
    session.current?.view.dispatch({ effects: drawing.current.reconfigure(drawnBy.of(props.drawn ?? "")) });
  }, [props.drawn]);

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
      gotoLine(line, focus) {
        const view = session.current?.view;
        if (!view) return;
        const at = view.state.doc.line(Math.max(1, Math.min(line, view.state.doc.lines))).from;
        const scroll = () =>
          view.dispatch({ effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 24 }) });
        if (focus) {
          view.dispatch({ selection: { anchor: at } });
          view.focus();
        }
        scroll();
        // Tables, callouts and pictures above the line get their height after they are drawn.
        for (const later of [120, 400]) window.setTimeout(() => view.dom.isConnected && scroll(), later);
      },
      focusEnd() {
        const view = session.current?.view;
        if (!view) return;
        view.dispatch({ selection: { anchor: view.state.doc.length } });
        view.focus();
      },
    }),
    [],
  );

  return <div ref={host} className="md-editor" />;
}
