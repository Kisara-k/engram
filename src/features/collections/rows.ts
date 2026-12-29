// Long collections: only what is near the visible part is in the page. A table keeps its full height
// with gaps for the rest; cards are added as the end comes near.
import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";

/** Below this everything is drawn. */
export const LONG = 150;
/** Rows drawn beyond each edge, and the height a row is taken for until one was measured. */
const BEYOND = 12;
const GUESS = 32;
/** How far to scroll before the rows are looked at again. */
const STEP = 120;
/** Without a layout, as in tests. */
const SCREEN = 800;

export type Line = { at: number } | { gap: number; key: string };

/** The lines to draw for a part of the list, with gaps between them; `keep` is always drawn. */
export function linesFor(
  heights: (at: number) => number,
  count: number,
  view: { top: number; height: number },
  keep: number,
): Line[] {
  let first = count;
  let last = -1;
  let y = 0;
  for (let i = 0; i < count; i++) {
    const end = y + heights(i);
    if (end >= view.top && y <= view.top + view.height) {
      first = Math.min(first, i);
      last = i;
    }
    y = end;
  }
  // Scrolled past an end that has moved.
  if (last < 0) first = last = count - 1;
  first = Math.max(0, first - BEYOND);
  last = Math.min(count - 1, last + BEYOND);
  const out: Line[] = [];
  let gap = 0;
  for (let i = 0; i < count; i++) {
    if ((i < first || i > last) && i !== keep) {
      gap += heights(i);
      continue;
    }
    if (gap > 0) out.push({ gap, key: `gap-${i}` });
    gap = 0;
    out.push({ at: i });
  }
  if (gap > 0) out.push({ gap, key: "gap-end" });
  return out;
}

/**
 * The lines of a table to draw. `shape` changes when measured heights stop being true. Drawn lines
 * carry `data-line` with their place.
 */
export function useLines(
  box: RefObject<HTMLElement | null>,
  count: number,
  keep: number,
  shape: string,
): Line[] {
  const long = count > LONG;
  const [view, setView] = useState({ top: 0, height: SCREEN });
  const [, measured] = useState(0);
  const heights = useRef({ shape, known: new Map<number, number>(), usual: GUESS });
  if (heights.current.shape !== shape)
    heights.current = { shape, known: new Map(), usual: heights.current.usual };

  useEffect(() => {
    const el = box.current;
    if (!el || !long) return;
    const look = () => {
      const top = Math.floor(el.scrollTop / STEP) * STEP;
      const height = (el.clientHeight || SCREEN) + STEP;
      setView((now) => (now.top === top && now.height === height ? now : { top, height }));
    };
    look();
    el.addEventListener("scroll", look, { passive: true });
    window.addEventListener("resize", look);
    return () => {
      el.removeEventListener("scroll", look);
      window.removeEventListener("resize", look);
    };
  }, [box, long]);

  // After every drawing; it draws again only when a height was not what it was taken for.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useLayoutEffect(() => {
    if (!long) return;
    const { known } = heights.current;
    let changed = false;
    const found: number[] = [];
    for (const el of box.current?.querySelectorAll<HTMLElement>("[data-line]") ?? []) {
      const height = el.getBoundingClientRect().height;
      const at = Number(el.dataset.line);
      if (height === 0) continue;
      found.push(height);
      if (Math.abs((known.get(at) ?? heights.current.usual) - height) > 0.5) changed = true;
      known.set(at, height);
    }
    if (known.size === found.length && found.length > 0)
      heights.current.usual = [...found].sort((a, b) => a - b)[Math.floor(found.length / 2)];
    if (changed) measured((n) => n + 1);
  });

  if (!long) return Array.from({ length: count }, (_, at) => ({ at }));
  const { known, usual } = heights.current;
  return linesFor((at) => known.get(at) ?? usual, count, view, keep);
}

/** How many of `count` cards to draw: more as the end of the scrolled box comes near. */
export function useGrowing(box: RefObject<HTMLElement | null>, count: number): number {
  const [drawn, setDrawn] = useState(LONG);
  useEffect(() => {
    const el = box.current;
    if (!el || drawn >= count) return;
    const look = () => {
      const height = el.clientHeight || SCREEN;
      if (el.scrollHeight - el.scrollTop - height < height * 2) setDrawn((n) => n + LONG);
    };
    // A tall window may show the end already.
    if (el.clientHeight > 0) look();
    el.addEventListener("scroll", look, { passive: true });
    return () => el.removeEventListener("scroll", look);
  }, [box, count, drawn]);
  return Math.min(drawn, count);
}
