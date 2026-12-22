// A picture written inside a line, shown in place of its source.
import { Facet } from "@codemirror/state";
import { type EditorView, WidgetType } from "@codemirror/view";
import { createRoot, type Root } from "react-dom/client";
import { type ImageSize, md } from "../../../core/markdown";
import { Picture } from "../../../design/Picture";

/** The note the editor shows; links and images resolve from it. */
export const notePath = Facet.define<string, string>({ combine: (values) => values[0] ?? "" });

const roots = new WeakMap<HTMLElement, Root>();

export class PictureWidget extends WidgetType {
  constructor(
    readonly src: string,
    readonly from: string,
    readonly alt: string,
    readonly size: ImageSize | null,
  ) {
    super();
  }

  eq(other: PictureWidget) {
    return (
      other.src === this.src &&
      other.from === this.from &&
      other.size?.width === this.size?.width &&
      other.size?.height === this.size?.height
    );
  }

  toDOM(view: EditorView) {
    const dom = document.createElement("span");
    dom.className = md.embed;
    dom.addEventListener("load", () => view.requestMeasure(), true);
    const root = createRoot(dom);
    root.render(<Picture src={this.src} from={this.from} alt={this.alt} size={this.size} />);
    roots.set(dom, root);
    return dom;
  }

  destroy(dom: HTMLElement) {
    const root = roots.get(dom);
    queueMicrotask(() => root?.unmount());
  }

  /** The button of a web picture acts on its own; a click on the picture shows the source. */
  ignoreEvent(event: Event) {
    return event.target instanceof Element && event.target.closest("button") !== null;
  }
}
