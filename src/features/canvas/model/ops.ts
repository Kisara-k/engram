// Operations on a canvas. Each returns a new document and leaves the given one alone; an operation
// that changes nothing returns the same object.
import { bounds, groupMembers, withMembers } from "./geometry";
import type { CanvasColor, CanvasDoc, CanvasEdge, CanvasNode, Rect } from "./types";

export type AlignMode = "left" | "center" | "right" | "top" | "middle" | "bottom";
export type Axis = "x" | "y";
export type Layout = "row" | "column" | "grid";
export interface Offset {
  dx: number;
  dy: number;
}

export function createId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(8));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The History label of a gesture: "Move card", "Delete 2 cards and connection". */
export function changeLabel(verb: string, cards: number, connections = 0): string {
  const part = (count: number, one: string) => (count === 0 ? "" : count === 1 ? one : `${count} ${one}s`);
  const what = [part(cards, "card"), part(connections, "connection")].filter(Boolean).join(" and ");
  return what ? `${verb} ${what}` : `${verb} canvas`;
}

function patch<T extends { id: string }>(items: T[], id: string, fields: Partial<T>): T[] {
  let changed = false;
  const next = items.map((item) => {
    if (item.id !== id) return item;
    const keys = Object.keys(fields) as (keyof T)[];
    if (keys.every((k) => item[k] === fields[k])) return item;
    changed = true;
    const merged = { ...item, ...fields };
    // A field set to undefined is removed, so it does not stay as a key in memory.
    for (const k of keys) if (merged[k] === undefined) delete merged[k];
    return merged;
  });
  return changed ? next : items;
}

const withNodes = (doc: CanvasDoc, nodes: CanvasNode[]): CanvasDoc =>
  nodes === doc.nodes ? doc : { ...doc, nodes };
const withEdges = (doc: CanvasDoc, edges: CanvasEdge[]): CanvasDoc =>
  edges === doc.edges ? doc : { ...doc, edges };

export const addNodes = (doc: CanvasDoc, added: CanvasNode[]): CanvasDoc =>
  added.length === 0 ? doc : { ...doc, nodes: [...doc.nodes, ...added] };

export const updateNode = (doc: CanvasDoc, id: string, fields: Partial<CanvasNode>): CanvasDoc =>
  withNodes(doc, patch(doc.nodes, id, fields));

/** Rounds to whole pixels, as the format asks, and leaves untouched cards as they were. */
export function setRects(doc: CanvasDoc, rects: ReadonlyMap<string, Rect>): CanvasDoc {
  let changed = false;
  const nodes = doc.nodes.map((node) => {
    const r = rects.get(node.id);
    if (!r) return node;
    const next = {
      x: Math.round(r.x),
      y: Math.round(r.y),
      width: Math.round(r.width),
      height: Math.round(r.height),
    };
    if (next.x === node.x && next.y === node.y && next.width === node.width && next.height === node.height)
      return node;
    changed = true;
    return { ...node, ...next };
  });
  return changed ? { ...doc, nodes } : doc;
}

/** Moves each card by its own offset. What lies in a moved group follows unless it has its own. */
export function offsetNodes(doc: CanvasDoc, offsets: ReadonlyMap<string, Offset>): CanvasDoc {
  const all = new Map(offsets);
  for (const [id, offset] of offsets)
    for (const member of groupMembers(doc, id)) if (!all.has(member.id)) all.set(member.id, offset);
  const rects = new Map<string, Rect>();
  for (const node of doc.nodes) {
    const offset = all.get(node.id);
    if (offset) rects.set(node.id, { ...node, x: node.x + offset.dx, y: node.y + offset.dy });
  }
  return setRects(doc, rects);
}

/** Moves the cards, and what lies in any group among them, by one offset. */
export const moveNodes = (doc: CanvasDoc, ids: Iterable<string>, dx: number, dy: number): CanvasDoc =>
  offsetNodes(doc, new Map([...withMembers(doc, ids)].map((id) => [id, { dx, dy }])));

/** Removes cards and connections; a removed card takes its connections with it. */
export function removeItems(
  doc: CanvasDoc,
  nodeIds: ReadonlySet<string>,
  edgeIds: ReadonlySet<string> = new Set(),
): CanvasDoc {
  const nodes = doc.nodes.filter((n) => !nodeIds.has(n.id));
  const edges = doc.edges.filter(
    (e) => !edgeIds.has(e.id) && !nodeIds.has(e.fromNode) && !nodeIds.has(e.toNode),
  );
  if (nodes.length === doc.nodes.length && edges.length === doc.edges.length) return doc;
  return { ...doc, nodes, edges };
}

/**
 * Copies cards (a group with what is in it) and the connections between the copies, on top of the
 * others. `ids` are the copies.
 */
export function duplicate(
  doc: CanvasDoc,
  ids: Iterable<string>,
  offset: Offset,
  newId: () => string = createId,
): { doc: CanvasDoc; ids: string[] } {
  const chosen = withMembers(doc, ids);
  const renamed = new Map<string, string>();
  const nodes = doc.nodes
    .filter((n) => chosen.has(n.id))
    .map((n) => {
      const id = newId();
      renamed.set(n.id, id);
      return { ...structuredClone(n), id, x: n.x + offset.dx, y: n.y + offset.dy };
    });
  if (nodes.length === 0) return { doc, ids: [] };
  const edges = doc.edges.flatMap((e) => {
    const fromNode = renamed.get(e.fromNode);
    const toNode = renamed.get(e.toNode);
    return fromNode && toNode ? [{ ...structuredClone(e), id: newId(), fromNode, toNode }] : [];
  });
  return {
    doc: { ...doc, nodes: [...doc.nodes, ...nodes], edges: [...doc.edges, ...edges] },
    ids: nodes.map((n) => n.id),
  };
}

export const addEdge = (doc: CanvasDoc, edge: CanvasEdge): CanvasDoc => ({
  ...doc,
  edges: [...doc.edges, edge],
});

export const updateEdge = (doc: CanvasDoc, id: string, fields: Partial<CanvasEdge>): CanvasDoc =>
  withEdges(doc, patch(doc.edges, id, fields));

/** Sets or, with `undefined`, removes the colour of cards and connections. */
export function setColor(doc: CanvasDoc, ids: Iterable<string>, color?: CanvasColor): CanvasDoc {
  let next = doc;
  for (const id of ids) next = updateEdge(updateNode(next, id, { color }), id, { color });
  return next;
}

const selected = (doc: CanvasDoc, ids: Iterable<string>) => {
  const set = new Set(ids);
  return doc.nodes.filter((n) => set.has(n.id));
};

export function align(doc: CanvasDoc, ids: Iterable<string>, mode: AlignMode): CanvasDoc {
  const nodes = selected(doc, ids);
  const box = bounds(nodes);
  if (!box || nodes.length < 2) return doc;
  const offset = (n: CanvasNode): Offset => {
    switch (mode) {
      case "left":
        return { dx: box.x - n.x, dy: 0 };
      case "center":
        return { dx: Math.round(box.x + (box.width - n.width) / 2) - n.x, dy: 0 };
      case "right":
        return { dx: box.x + box.width - n.width - n.x, dy: 0 };
      case "top":
        return { dx: 0, dy: box.y - n.y };
      case "middle":
        return { dx: 0, dy: Math.round(box.y + (box.height - n.height) / 2) - n.y };
      case "bottom":
        return { dx: 0, dy: box.y + box.height - n.height - n.y };
    }
  };
  return offsetNodes(doc, new Map(nodes.map((n) => [n.id, offset(n)])));
}

/** Equal gaps between three or more cards along one axis; the outermost two stay. */
export function distribute(doc: CanvasDoc, ids: Iterable<string>, axis: Axis): CanvasDoc {
  const size = axis === "x" ? "width" : "height";
  const nodes = selected(doc, ids).sort((a, b) => a[axis] + a[size] / 2 - (b[axis] + b[size] / 2));
  if (nodes.length < 3) return doc;
  const first = nodes[0];
  const last = nodes[nodes.length - 1];
  const used = nodes.reduce((sum, n) => sum + n[size], 0);
  const gap = (last[axis] + last[size] - first[axis] - used) / (nodes.length - 1);
  const offsets = new Map<string, Offset>();
  let at = first[axis];
  for (const node of nodes) {
    const delta = Math.round(at) - node[axis];
    offsets.set(node.id, axis === "x" ? { dx: delta, dy: 0 } : { dx: 0, dy: delta });
    at += node[size] + gap;
  }
  return offsetNodes(doc, offsets);
}

/** Lays the cards out from the selection's top left corner, in reading order. */
export function arrange(doc: CanvasDoc, ids: Iterable<string>, layout: Layout, gap = 40): CanvasDoc {
  const nodes = selected(doc, ids);
  const box = bounds(nodes);
  if (!box || nodes.length < 2) return doc;
  nodes.sort((a, b) => (layout === "row" ? a.x - b.x || a.y - b.y : a.y - b.y || a.x - b.x));
  const columns =
    layout === "row" ? nodes.length : layout === "column" ? 1 : Math.ceil(Math.sqrt(nodes.length));
  const widths: number[] = [];
  const heights: number[] = [];
  nodes.forEach((n, i) => {
    const column = i % columns;
    const row = Math.floor(i / columns);
    widths[column] = Math.max(widths[column] ?? 0, n.width);
    heights[row] = Math.max(heights[row] ?? 0, n.height);
  });
  const start = (sizes: number[], index: number, origin: number) =>
    sizes.slice(0, index).reduce((sum, s) => sum + s + gap, origin);
  const offsets = new Map<string, Offset>(
    nodes.map((n, i) => [
      n.id,
      {
        dx: start(widths, i % columns, box.x) - n.x,
        dy: start(heights, Math.floor(i / columns), box.y) - n.y,
      },
    ]),
  );
  return offsetNodes(doc, offsets);
}

/** Puts a new group around the cards, under everything else. */
export function groupAround(
  doc: CanvasDoc,
  ids: Iterable<string>,
  label: string,
  margin = 40,
  newId: () => string = createId,
): { doc: CanvasDoc; id: string | null } {
  const box = bounds(selected(doc, ids));
  if (!box) return { doc, id: null };
  const group: CanvasNode = {
    id: newId(),
    type: "group",
    x: box.x - margin,
    y: box.y - margin,
    width: box.width + margin * 2,
    height: box.height + margin * 2,
    ...(label && { label }),
  };
  return { doc: { ...doc, nodes: [group, ...doc.nodes] }, id: group.id };
}

/** A text card becomes a card showing the note at `file`; place, size and colour stay. */
export function textToNote(doc: CanvasDoc, id: string, file: string): CanvasDoc {
  const node = doc.nodes.find((n) => n.id === id);
  if (node?.type !== "text") return doc;
  return updateNode(doc, id, { type: "file", file, text: undefined });
}
