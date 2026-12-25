// Rectangles and group membership. JSON Canvas stores no membership: a card belongs to a group
// when the group's rectangle holds all of it.
import { GRID } from "./snap";
import type { CanvasDoc, CanvasNode, Rect } from "./types";

export const rectOf = (node: Rect): Rect => ({
  x: node.x,
  y: node.y,
  width: node.width,
  height: node.height,
});

export function bounds(rects: Rect[]): Rect | null {
  if (rects.length === 0) return null;
  const x = Math.min(...rects.map((r) => r.x));
  const y = Math.min(...rects.map((r) => r.y));
  const right = Math.max(...rects.map((r) => r.x + r.width));
  const bottom = Math.max(...rects.map((r) => r.y + r.height));
  return { x, y, width: right - x, height: bottom - y };
}

export const contains = (outer: Rect, inner: Rect): boolean =>
  inner.x >= outer.x &&
  inner.y >= outer.y &&
  inner.x + inner.width <= outer.x + outer.width &&
  inner.y + inner.height <= outer.y + outer.height;

const area = (r: Rect) => r.width * r.height;

const overlaps = (a: Rect, b: Rect) =>
  a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

const up = (value: number) => Math.ceil(value / GRID) * GRID;
const down = (value: number) => Math.floor(value / GRID) * GRID;

/**
 * Where a new card of `size` wanted around `at` goes: on the grid, a step clear of every card, as near
 * as can be. It stays inside `view`, what can be seen of the board, unless there is no room in it.
 * Groups are areas, not cards: they are not in the way.
 */
export function placeCard(
  nodes: CanvasNode[],
  size: { width: number; height: number },
  at: { x: number; y: number },
  view?: Rect,
): Rect {
  const { width, height } = size;
  // Each card with the step around it, out to the grid.
  const taken = nodes
    .filter((n) => n.type !== "group")
    .map((n) => {
      const [x, y] = [down(n.x - GRID), down(n.y - GRID)];
      return { x, y, width: up(n.x + n.width + GRID) - x, height: up(n.y + n.height + GRID) - y };
    });
  const wanted = {
    x: Math.round((at.x - width / 2) / GRID) * GRID,
    y: Math.round((at.y - height / 2) / GRID) * GRID,
  };

  const nearest = (area: Rect | null): Rect | null => {
    const [left, top] = area ? [up(area.x), up(area.y)] : [-Infinity, -Infinity];
    const right = area ? down(area.x + area.width - width) : Infinity;
    const bottom = area ? down(area.y + area.height - height) : Infinity;
    if (right < left || bottom < top) return null;
    const start = {
      x: Math.min(Math.max(wanted.x, left), right),
      y: Math.min(Math.max(wanted.y, top), bottom),
    };
    // The nearest free place is where it is wanted or against a card, along each axis.
    const steps = (from: number, low: number, high: number, sides: number[]) =>
      [...new Set([from, ...sides])]
        .filter((v) => v >= low && v <= high)
        .sort((a, b) => Math.abs(a - from) - Math.abs(b - from) || b - a);
    const xs = steps(
      start.x,
      left,
      right,
      taken.flatMap((t) => [t.x + t.width, down(t.x - width)]),
    );
    const ys = steps(
      start.y,
      top,
      bottom,
      taken.flatMap((t) => [t.y + t.height, down(t.y - height)]),
    );
    let best: Rect | null = null;
    let distance = Infinity;
    for (const x of xs) {
      if (Math.abs(x - start.x) >= distance) break;
      for (const y of ys) {
        const away = Math.hypot(x - start.x, y - start.y);
        if (away >= distance) break;
        const spot = { x, y, width, height };
        if (taken.some((t) => overlaps(spot, t))) continue;
        best = spot;
        distance = away;
      }
    }
    return best;
  };
  return (view && nearest(view)) ?? nearest(null)!;
}

/** The cards and smaller groups lying wholly inside the group. */
export function groupMembers(doc: CanvasDoc, groupId: string): CanvasNode[] {
  const group = doc.nodes.find((n) => n.id === groupId);
  if (!group || group.type !== "group") return [];
  return doc.nodes.filter(
    (n) => n.id !== groupId && contains(group, n) && (n.type !== "group" || area(n) < area(group)),
  );
}

/** The ids plus everything inside any group among them: what moves, or is copied, together. */
export function withMembers(doc: CanvasDoc, ids: Iterable<string>): Set<string> {
  const all = new Set(ids);
  for (const node of doc.nodes) {
    if (node.type !== "group" || !all.has(node.id)) continue;
    for (const member of groupMembers(doc, node.id)) all.add(member.id);
  }
  return all;
}
