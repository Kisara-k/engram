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
