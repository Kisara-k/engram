// The small bar over selected text, or over a highlight that was clicked.
import { Highlighter, Lightbulb, MessageCircleQuestion } from "lucide-react";
import { type RefObject, useCallback, useEffect, useState } from "react";
import type { Selected } from "../../core/api";
import { highlightAt, selectedIn } from "./selection";

export interface Marked {
  selected: Selected[];
  /** All of it is one highlight already. */
  highlighted: boolean;
  /** Inside the scrolled content. */
  left: number;
  top: number;
  below: boolean;
}

/** Room for the bar over a line, and for half of it at each side. */
const HIGH = 44;
const HALF = 170;

function placed(scroller: HTMLElement, at: DOMRect) {
  const box = scroller.getBoundingClientRect();
  const below = at.top - box.top < HIGH;
  const middle = at.left + at.width / 2 - box.left;
  return {
    left: Math.max(HALF, Math.min(middle, scroller.clientWidth - HALF)),
    top: (below ? at.bottom : at.top) - box.top + scroller.scrollTop,
    below,
  };
}

/** What is selected or clicked in the text of `scroller`. */
export function useMarked(scroller: RefObject<HTMLElement | null>) {
  const [marked, setMarked] = useState<Marked | null>(null);

  const read = useCallback(() => {
    const box = scroller.current;
    const selection = window.getSelection();
    if (!box || !selection || selection.rangeCount === 0 || selection.isCollapsed) return;
    const range = selection.getRangeAt(0);
    const selected = selectedIn(box, range);
    if (selected.length === 0) return;
    const inMark = (node: Node) => (node instanceof Element ? node : node.parentElement)?.closest("mark");
    const mark = inMark(range.startContainer);
    setMarked({
      selected,
      highlighted: Boolean(mark) && mark === inMark(range.endContainer),
      ...placed(box, range.getBoundingClientRect?.() ?? box.getBoundingClientRect()),
    });
  }, [scroller]);

  useEffect(() => {
    // After the browser has settled the selection of this press.
    const up = () => window.setTimeout(read, 0);
    const keyUp = (e: KeyboardEvent) => e.shiftKey && read();
    const changed = () => {
      if (window.getSelection()?.isCollapsed !== false) setMarked((m) => (m?.highlighted ? m : null));
    };
    const escape = (e: KeyboardEvent) => e.key === "Escape" && setMarked(null);
    const down = (e: PointerEvent) => {
      if (!(e.target as Element).closest?.(".read-bar")) setMarked(null);
    };
    window.addEventListener("pointerup", up);
    window.addEventListener("keyup", keyUp);
    window.addEventListener("keydown", escape);
    window.addEventListener("pointerdown", down, true);
    document.addEventListener("selectionchange", changed);
    return () => {
      window.removeEventListener("pointerup", up);
      window.removeEventListener("keyup", keyUp);
      window.removeEventListener("keydown", escape);
      window.removeEventListener("pointerdown", down, true);
      document.removeEventListener("selectionchange", changed);
    };
  }, [read]);

  const click = (target: Element) => {
    const box = scroller.current;
    const found = target.closest("a, button") ? null : highlightAt(target);
    if (!box || !found || window.getSelection()?.isCollapsed === false) return;
    setMarked({
      selected: [found.selected],
      highlighted: true,
      ...placed(box, found.mark.getBoundingClientRect()),
    });
  };
  const close = () => {
    window.getSelection()?.removeAllRanges();
    setMarked(null);
  };
  return { marked, click, close };
}

export function SelectionBar(props: {
  marked: Marked;
  onHighlight: () => void;
  onIdea: () => void;
  onAsk: () => void;
}) {
  const { marked } = props;
  return (
    <div
      className={marked.below ? "read-bar below" : "read-bar"}
      role="toolbar"
      aria-label="The selected text"
      style={{ left: marked.left, top: marked.top }}
      // The selection stays while a button is pressed.
      onMouseDown={(e) => e.preventDefault()}
    >
      <button type="button" className="btn ghost small" onClick={props.onHighlight}>
        <Highlighter aria-hidden /> {marked.highlighted ? "Remove highlight" : "Highlight"}
      </button>
      <button type="button" className="btn ghost small" onClick={props.onIdea}>
        <Lightbulb aria-hidden /> Make an idea
      </button>
      <button type="button" className="btn ghost small" onClick={props.onAsk}>
        <MessageCircleQuestion aria-hidden /> Ask about this
      </button>
    </div>
  );
}
