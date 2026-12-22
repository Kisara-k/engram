// The editor's extensions, and applying a new version of the file to an open document.
import { closeBrackets } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { yamlFrontmatter } from "@codemirror/lang-yaml";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import {
  Annotation,
  Compartment,
  EditorState,
  type Extension,
  Transaction,
  type TransactionSpec,
} from "@codemirror/state";
import { drawSelection, EditorView, keymap, placeholder, scrollPastEnd } from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import { GFM } from "@lezer/markdown";
import { engramMarkdown, md } from "../../../core/markdown";
import { changesBetween } from "./document.ts";
import { bodyStart, frontmatterHiding } from "./frontmatterHiding.ts";
import { livePreview } from "./preview.ts";

export type EditorMode = "live" | "source";

export const noteLanguage = yamlFrontmatter({ content: markdown({ extensions: [GFM, engramMarkdown] }) });

/** Colouring of the source itself, seen in source mode and wherever live preview shows syntax. */
export const highlight = HighlightStyle.define([
  { tag: [t.processingInstruction, t.meta, t.contentSeparator], class: md.syntax },
  { tag: t.heading, class: "md-src-heading" },
  { tag: t.strong, class: md.strong },
  { tag: t.emphasis, class: md.emphasis },
  { tag: t.strikethrough, class: md.strike },
  { tag: [t.link, t.url], class: "md-src-link" },
  { tag: t.monospace, class: "md-src-code" },
  { tag: t.comment, class: md.comment },
  { tag: [t.propertyName, t.definition(t.propertyName)], class: "md-src-key" },
]);

export const modeCompartment = new Compartment();

export function modeExtension(mode: EditorMode): Extension {
  const cls = EditorView.editorAttributes.of({ class: `md-${mode}` });
  return mode === "live" ? [frontmatterHiding, livePreview, cls] : cls;
}

export function createEditorState(doc: string, mode: EditorMode, extensions: Extension = []): EditorState {
  const state = EditorState.create({
    doc,
    extensions: [
      history(),
      drawSelection(),
      scrollPastEnd(),
      EditorView.lineWrapping,
      closeBrackets(),
      noteLanguage,
      syntaxHighlighting(highlight),
      modeCompartment.of(modeExtension(mode)),
      placeholder("Write here. Type [[ to link another note."),
      keymap.of([...defaultKeymap, ...historyKeymap]),
      EditorView.contentAttributes.of({ "aria-label": "Note text", spellcheck: "true" }),
      extensions,
    ],
  });
  // Live preview hides the YAML block, so writing starts below it.
  const start = mode === "live" ? bodyStart(state.doc) : 0;
  return start ? state.update({ selection: { anchor: start } }).state : state;
}

/** Marks a change that came from outside the editor. */
export const external = Annotation.define<boolean>();

/**
 * The transaction that turns the document into `doc`. The cursor moves with its text, and the change
 * is not one the editor's undo takes back.
 */
export function replaceDocument(state: EditorState, doc: string): TransactionSpec {
  return {
    changes: changesBetween(state.doc.toString(), doc),
    annotations: [external.of(true), Transaction.addToHistory.of(false)],
  };
}
