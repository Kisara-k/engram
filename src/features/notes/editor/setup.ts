// The editor's extensions, and applying a new version of the file to an open document.
import { closeBrackets } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { languages } from "@codemirror/language-data";
import { yamlFrontmatter } from "@codemirror/lang-yaml";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import {
  Compartment,
  EditorState,
  type Extension,
  Transaction,
  type TransactionSpec,
} from "@codemirror/state";
import { classHighlighter } from "@lezer/highlight";
import { drawSelection, EditorView, keymap, placeholder } from "@codemirror/view";
import { tags as t } from "@lezer/highlight";
import { GFM } from "@lezer/markdown";
import { engramMarkdown, md } from "../../../core/markdown";
import { changesBetween, external } from "./document.ts";
import { bodyStart, frontmatterHiding } from "./frontmatterHiding.ts";
import { livePreview } from "./preview.ts";
import { blockPreview } from "./blocks.tsx";

export { external };

export type EditorMode = "live" | "source";

export const noteLanguage = yamlFrontmatter({
  content: markdown({ extensions: [GFM, engramMarkdown], codeLanguages: languages }),
});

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
  return mode === "live" ? [frontmatterHiding, livePreview, blockPreview, cls] : cls;
}

export function createEditorState(doc: string, mode: EditorMode, extensions: Extension = []): EditorState {
  const state = EditorState.create({
    doc,
    extensions: [
      history(),
      drawSelection(),
      EditorView.lineWrapping,
      closeBrackets(),
      noteLanguage,
      syntaxHighlighting(highlight),
      // Token classes, which the style sheet colours inside code only.
      syntaxHighlighting(classHighlighter),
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
