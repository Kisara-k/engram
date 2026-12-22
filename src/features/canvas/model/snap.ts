// Snapping while cards are moved or resized. Each axis snaps to an edge or middle line of another
// card when one is near, else to the grid.
import type { Rect } from "./types";

export const GRID = 20;

export interface SnapOptions {
  /** Grid step, or null for no grid. */
  grid: number | null;
  /** Snap to the edges and middles of other cards. */
  cards: boolean;
  /** How near another card's line must be, in canvas pixels. */
  threshold: number;
}

/** A line to draw: `axis` "x" is a vertical line at x = `at`. */
export interface Guide {
  axis: "x" | "y";
  at: number;
}

export interface Edges {
  left?: boolean;
  right?: boolean;
  top?: boolean;
  bottom?: boolean;
}

export const snapValue = (value: number, step: number) => Math.round(value / step) * step + 0;

const lines = (start: number, size: number) => [start, start + size / 2, start + size];

/** The smallest shift that puts one of `own` on one of `targets`, if it is within reach. */
function nearest(own: number[], targets: number[], threshold: number) {
  let best: { delta: number; at: number } | null = null;
  for (const line of own)
    for (const at of targets) {
      const delta = at - line;
      if (Math.abs(delta) <= threshold && (!best || Math.abs(delta) < Math.abs(best.delta)))
        best = { delta, at };
    }
  return best;
}

function axisLines(others: Rect[], axis: "x" | "y") {
  return others.flatMap((r) => lines(r[axis], axis === "x" ? r.width : r.height));
}

/** How far to shift a moving rectangle (one card, or the box around several). */
export function snapMove(
  moving: Rect,
  others: Rect[],
  options: SnapOptions,
): { dx: number; dy: number; guides: Guide[] } {
  const guides: Guide[] = [];
  const along = (axis: "x" | "y") => {
    const size = axis === "x" ? moving.width : moving.height;
    const hit = options.cards
      ? nearest(lines(moving[axis], size), axisLines(others, axis), options.threshold)
      : null;
    if (hit) {
      guides.push({ axis, at: hit.at });
      return hit.delta;
    }
    return options.grid ? snapValue(moving[axis], options.grid) - moving[axis] : 0;
  };
  const dx = along("x");
  const dy = along("y");
  return { dx, dy, guides };
}

/** Snaps the dragged edges of a rectangle being resized; the other edges stay. */
export function snapResize(
  rect: Rect,
  moved: Edges,
  others: Rect[],
  options: SnapOptions,
  min = GRID,
): { rect: Rect; guides: Guide[] } {
  const guides: Guide[] = [];
  const edge = (axis: "x" | "y", value: number) => {
    const hit = options.cards ? nearest([value], axisLines(others, axis), options.threshold) : null;
    if (hit) {
      guides.push({ axis, at: hit.at });
      return hit.at;
    }
    return options.grid ? snapValue(value, options.grid) : value;
  };
  let left = rect.x;
  let right = rect.x + rect.width;
  let top = rect.y;
  let bottom = rect.y + rect.height;
  if (moved.left) left = Math.min(edge("x", left), right - min);
  if (moved.right) right = Math.max(edge("x", right), left + min);
  if (moved.top) top = Math.min(edge("y", top), bottom - min);
  if (moved.bottom) bottom = Math.max(edge("y", bottom), top + min);
  return { rect: { x: left, y: top, width: right - left, height: bottom - top }, guides };
}
