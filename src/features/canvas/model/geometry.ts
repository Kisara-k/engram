// Rectangles and group membership. JSON Canvas stores no membership: a card belongs to a group
// when the group's rectangle holds all of it.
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

/**
 * The free place nearest to `rect`: itself when no card is under it, else the closest step of its
 * own size (and a gap) beside it where none is. Groups are areas, not cards: they are not in the way.
 */
export function freeSpot(nodes: CanvasNode[], rect: Rect, gap: number): Rect {
  const cards = nodes.filter((n) => n.type !== "group");
  const free = (r: Rect) => !cards.some((c) => overlaps(r, c));
  if (free(rect)) return rect;
  const step = { x: rect.width + gap, y: rect.height + gap };
  for (let ring = 1; ring <= cards.length + 1; ring++) {
    const cells: [number, number][] = [];
    for (let i = -ring; i <= ring; i++)
      for (let j = -ring; j <= ring; j++)
        if (Math.max(Math.abs(i), Math.abs(j)) === ring) cells.push([i, j]);
    // Nearest first; at the same distance to the right before below, then left, then above.
    cells.sort(
      (a, b) =>
        Math.hypot(a[0] * step.x, a[1] * step.y) - Math.hypot(b[0] * step.x, b[1] * step.y) ||
        b[0] - a[0] ||
        b[1] - a[1],
    );
    for (const [i, j] of cells) {
      const moved = { ...rect, x: rect.x + i * step.x, y: rect.y + j * step.y };
      if (free(moved)) return moved;
    }
  }
  return rect;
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
