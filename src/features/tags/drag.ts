// Dragging a topic onto another. By pointer events: the window takes the browser's own drag and drop
// for files, so it never reaches the page.
import { type PointerEvent, useEffect, useRef, useState } from "react";

/** Moved this far it is a drag, not a click. */
const FAR = 6;

/**
 * `onDrop` gets the topic dragged and the one it was dropped on, "" for the empty place below the
 * tree. `allowed` says where it can go.
 */
export function useTopicDrag(
  allowed: (tag: string, onto: string) => boolean,
  onDrop: (tag: string, onto: string) => void,
) {
  const [drag, setDrag] = useState<{ tag: string; over: string | null } | null>(null);
  const calls = useRef({ allowed, onDrop });
  calls.current = { allowed, onDrop };
  const stop = useRef<(() => void) | null>(null);
  /** The click that ends a drag opens nothing. */
  const dropped = useRef(false);
  useEffect(() => () => stop.current?.(), []);

  const start = (e: PointerEvent, tag: string) => {
    if (e.button !== 0 || (e.target as Element).closest("button")) return;
    dropped.current = false;
    const from = { x: e.clientX, y: e.clientY };
    let now: { tag: string; over: string | null } | null = null;
    const show = (next: typeof now) => {
      now = next;
      setDrag(next);
    };
    const move = (event: globalThis.PointerEvent) => {
      if (!now && Math.hypot(event.clientX - from.x, event.clientY - from.y) < FAR) return;
      const at = document.elementFromPoint(event.clientX, event.clientY);
      const row = at?.closest<HTMLElement>("[data-tag]");
      const onto = row ? row.dataset.tag! : at?.closest(".topic-tree") ? "" : null;
      const over = onto !== null && calls.current.allowed(tag, onto) ? onto : null;
      if (!now || now.over !== over) show({ tag, over });
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", end);
      window.removeEventListener("keydown", key, true);
      stop.current = null;
      if (now) setDrag(null);
    };
    const up = () => {
      const last = now;
      end();
      if (!last) return;
      dropped.current = true;
      if (last.over !== null) calls.current.onDrop(tag, last.over);
    };
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || !now) return;
      event.preventDefault();
      event.stopPropagation();
      dropped.current = true;
      end();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", end);
    window.addEventListener("keydown", key, true);
    stop.current = end;
  };
  const clicked = () => {
    const was = dropped.current;
    dropped.current = false;
    return !was;
  };
  return { drag, start, clicked };
}
