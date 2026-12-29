// The editor's side of what is at hand: it tells the paragraph at the cursor after a pause, and
// puts a link where the cursor is.
import type { Extension } from "@codemirror/state";
import { type EditorView, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import { external } from "../notes/editor/document.ts";
import { bodyStart } from "../notes/editor/frontmatterHiding.ts";
import { INSERT_LINK, linksOf, PARAGRAPH, type Paragraph, paragraphOf, PAUSE } from "./paragraph.ts";

export function atHandInEditor(path: string): Extension {
  return ViewPlugin.fromClass(
    class {
      timer: number | undefined;

      constructor(readonly view: EditorView) {
        window.addEventListener(INSERT_LINK, this.insert);
      }

      update(update: ViewUpdate) {
        // A version saved elsewhere is not the owner at work.
        if (update.transactions.some((tr) => tr.annotation(external))) return;
        if (!update.docChanged && !update.selectionSet) return;
        window.clearTimeout(this.timer);
        this.timer = window.setTimeout(this.tell, PAUSE);
      }

      tell = () => {
        const { doc, selection } = this.view.state;
        const at = selection.main.head;
        const whole = doc.toString();
        const text = at < bodyStart(doc) ? "" : paragraphOf(whole.split("\n"), doc.lineAt(at).number - 1);
        const detail: Paragraph = { path, text, linked: linksOf(whole), writing: true };
        window.dispatchEvent(new CustomEvent(PARAGRAPH, { detail }));
      };

      insert = (e: Event) => {
        const wanted = (e as CustomEvent<{ path: string; link: string }>).detail;
        if (wanted.path !== path) return;
        const { state } = this.view;
        const at = Math.max(state.selection.main.head, bodyStart(state.doc));
        const before = state.sliceDoc(Math.max(0, at - 1), at);
        const insert = `${before && !/[\s([]/.test(before) ? " " : ""}[[${wanted.link}]]`;
        this.view.dispatch({
          changes: { from: at, insert },
          selection: { anchor: at + insert.length },
          scrollIntoView: true,
          userEvent: "input",
        });
        this.view.focus();
      };

      destroy() {
        window.clearTimeout(this.timer);
        window.removeEventListener(INSERT_LINK, this.insert);
      }
    },
  );
}
