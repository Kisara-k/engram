// Live preview, blocks: a table, a callout, a formula, an image or an embed is shown as it reads
// until the selection is in it; then it is its source again. The text itself is never changed.
import { syntaxTree } from "@codemirror/language";
import { type EditorState, Facet, type Range, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, WidgetType } from "@codemirror/view";
import { createRoot, type Root } from "react-dom/client";
import { CALLOUT_MARKER, drawnLines } from "../../../core/markdown";
import { Markdown } from "../../../design/Markdown";
import { notePath } from "./pictureWidget.tsx";
import { revealed } from "./preview.ts";
import type { SyntaxNode } from "./links.ts";

/** The kind whose page draws parts of the text itself; "" draws none. */
export const drawnBy = Facet.define<string, string>({ combine: (values) => values[0] ?? "" });

/** What acts on its own when clicked, so that a click there does not open the source. */
const ACTIVE = "a, button, input, summary";

const roots = new WeakMap<HTMLElement, { root: Root; observer: ResizeObserver | null }>();

const heights = new Map<string, number>();

class BlockWidget extends WidgetType {
  constructor(
    readonly source: string,
    readonly path: string,
  ) {
    super();
  }

  /** The height it last had, so scrolling to a place far down lands there. */
  get estimatedHeight() {
    return heights.get(this.source) ?? -1;
  }

  eq(other: BlockWidget) {
    return other.source === this.source && other.path === this.path;
  }

  toDOM(view: EditorView) {
    const dom = document.createElement("div");
    dom.className = "md-block reader compact";
    const root = createRoot(dom);
    /** Ticks a box inside the block: `line` counts from the block's first line. */
    const toggle = (line: number) => {
      const first = view.state.doc.lineAt(view.posAtDOM(dom)).number;
      const at = view.state.doc.line(first + line - 1);
      const box = /\[([ xX])\]/.exec(at.text);
      if (!box) return;
      const from = at.from + box.index + 1;
      view.dispatch({
        changes: { from, to: from + 1, insert: box[1] === " " ? "x" : " " },
        userEvent: "input",
      });
    };
    root.render(<Markdown text={this.source} from={this.path} onToggle={toggle} embedded />);
    // Pictures, code colours and formulas arrive later and change the height.
    const observer =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(() => {
            if (dom.offsetHeight) heights.set(this.source, dom.offsetHeight);
            view.requestMeasure();
          });
    observer?.observe(dom);
    roots.set(dom, { root, observer });
    return dom;
  }

  destroy(dom: HTMLElement) {
    const found = roots.get(dom);
    found?.observer?.disconnect();
    // Not while React may be rendering.
    queueMicrotask(() => found?.root.unmount());
  }

  ignoreEvent(event: Event) {
    return event.target instanceof Element && event.target.closest(ACTIVE) !== null;
  }
}

/** A paragraph that holds only images and embeds is one block. */
function onlyPictures(state: EditorState, node: SyntaxNode): boolean {
  let at = node.from;
  let found = false;
  for (let child = node.firstChild; child; child = child.nextSibling) {
    if (child.name !== "Image" && child.name !== "Embed") return false;
    if (state.sliceDoc(at, child.from).trim()) return false;
    at = child.to;
    found = true;
  }
  return found && !state.sliceDoc(at, node.to).trim();
}

export function blockDecorations(state: EditorState, reveal: boolean): DecorationSet {
  const out: Range<Decoration>[] = [];
  const path = state.facet(notePath);
  const touched = (from: number, to: number) =>
    reveal && state.selection.ranges.some((r) => r.from <= to && r.to >= from);
  const kind = state.facet(drawnBy);
  const left: [number, number][] = [];
  if (kind)
    for (const [first, last] of drawnLines(state.doc.toString(), kind)) {
      const from = state.doc.line(first).from;
      const to = state.doc.line(last).to;
      if (touched(from, to)) continue;
      left.push([from, to]);
      out.push(Decoration.replace({ block: true }).range(from, to));
    }
  syntaxTree(state).iterate({
    enter(ref) {
      if (left.some(([from, to]) => ref.from >= from && ref.to <= to)) return false;
      const name = ref.name;
      let block = name === "Table" || name === "BlockMath";
      if (name === "Blockquote") {
        const first = state.doc.lineAt(ref.from).text.slice(ref.from - state.doc.lineAt(ref.from).from);
        block = CALLOUT_MARKER.test(first.replace(/^(>\s*)+/, ""));
      } else if (name === "Paragraph") {
        block = onlyPictures(state, ref.node);
        if (!block) return false;
      }
      if (!block) return undefined;
      const first = state.doc.lineAt(ref.from);
      const last = state.doc.lineAt(ref.to);
      // A block inside a list or a quote keeps its place there: only whole lines are replaced.
      if (state.sliceDoc(first.from, ref.from).trim() === "" && !touched(first.from, last.to))
        out.push(
          Decoration.replace({
            block: true,
            widget: new BlockWidget(state.sliceDoc(first.from, last.to), path),
          }).range(first.from, last.to),
        );
      return false;
    },
  });
  return Decoration.set(out, true);
}

export const blockPreview = StateField.define<DecorationSet>({
  create: (state) => blockDecorations(state, state.field(revealed, false) ?? false),
  update(value, tr) {
    const changed =
      tr.docChanged ||
      tr.selection ||
      tr.startState.facet(drawnBy) !== tr.state.facet(drawnBy) ||
      syntaxTree(tr.startState) !== syntaxTree(tr.state) ||
      tr.startState.field(revealed, false) !== tr.state.field(revealed, false);
    return changed ? blockDecorations(tr.state, tr.state.field(revealed, false) ?? false) : value;
  },
  provide: (field) => EditorView.decorations.from(field),
});
