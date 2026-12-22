import { type EditorView, WidgetType } from "@codemirror/view";
import { md } from "../../../core/markdown";

/** KaTeX and its style sheet are loaded with the first formula. */
const load = () =>
  Promise.all([import("katex"), import("katex/dist/katex.min.css")]).then(([katex]) => katex.default);

export class MathWidget extends WidgetType {
  constructor(
    readonly tex: string,
    readonly display: boolean,
  ) {
    super();
  }

  eq(other: MathWidget) {
    return other.tex === this.tex && other.display === this.display;
  }

  toDOM(view: EditorView) {
    const element = document.createElement("span");
    element.className = md.math;
    element.textContent = this.tex;
    void load().then((katex) => {
      katex.render(this.tex, element, { displayMode: this.display, throwOnError: false, trust: false });
      view.requestMeasure();
    });
    return element;
  }

  /** A click reaches the editor, which puts the cursor there and so shows the source. */
  ignoreEvent() {
    return false;
  }
}
