// The changes the tools make, as pure functions on the board.
import {
  GRID,
  addEdge,
  addNodes,
  createId,
  freeSpot,
  groupMembers,
  setColor,
  updateEdge,
  updateNode,
  type CanvasColor,
  type CanvasDoc,
  type CanvasEdge,
  type CanvasNode,
} from "../model";
import type { Point } from "./types";

export const SIZES = {
  text: { width: 260, height: 120 },
  note: { width: 280, height: 220 },
  link: { width: 260, height: 120 },
  image: { width: 280, height: 200 },
  group: { width: 400, height: 300 },
};

const toGrid = (value: number) => Math.round(value / GRID) * GRID;

/** A new card centred on `at`, on the grid, moved to the nearest free place when a card is there. */
export function placed(
  doc: CanvasDoc,
  kind: keyof typeof SIZES,
  at: Point,
  fields: Partial<CanvasNode>,
  id: string = createId(),
): CanvasNode {
  const size = SIZES[kind];
  let spot = { x: toGrid(at.x - size.width / 2), y: toGrid(at.y - size.height / 2), ...size };
  // A group is drawn around cards, so it stays where it was asked for.
  if (kind === "group")
    while (doc.nodes.some((n) => n.x === spot.x && n.y === spot.y))
      spot = { ...spot, x: spot.x + GRID * 2, y: spot.y + GRID * 2 };
  else spot = freeSpot(doc.nodes, spot, GRID);
  const type = kind === "note" || kind === "image" ? "file" : kind;
  return { id, type, ...spot, x: toGrid(spot.x), y: toGrid(spot.y), ...fields };
}

/** Puts the card on top; a group goes underneath everything. */
export const addCard = (doc: CanvasDoc, card: CanvasNode): CanvasDoc =>
  card.type === "group" ? { ...doc, nodes: [card, ...doc.nodes] } : addNodes(doc, [card]);

/**
 * The cards that are not inside another of them. Laying out moves these; what a group holds rides
 * along, where giving each its own place would pull it out of the group.
 */
export function outermost(doc: CanvasDoc, ids: Iterable<string>): Set<string> {
  const chosen = new Set(ids);
  const inside = new Set<string>();
  for (const id of chosen) for (const member of groupMembers(doc, id)) inside.add(member.id);
  return new Set([...chosen].filter((id) => !inside.has(id)));
}

export type Direction = "one" | "both" | "none";

export const directionOf = (edge: CanvasEdge): Direction | null => {
  const from = edge.fromEnd === "arrow";
  const to = (edge.toEnd ?? "arrow") === "arrow";
  if (from && to) return "both";
  if (!from && !to) return "none";
  // An arrow at the start only is one way too, but not what "one way" would write.
  return to ? "one" : null;
};

/** Sets the arrow heads; the format's defaults are left out of the file. */
export function setDirection(doc: CanvasDoc, ids: Iterable<string>, direction: Direction): CanvasDoc {
  let next = doc;
  for (const id of ids)
    next = updateEdge(next, id, {
      fromEnd: direction === "both" ? "arrow" : undefined,
      toEnd: direction === "none" ? "none" : undefined,
    });
  return next;
}

/** Swaps the two ends, so the arrows point the other way. */
export function reverse(doc: CanvasDoc, ids: Iterable<string>): CanvasDoc {
  let next = doc;
  for (const id of ids) {
    const edge = next.edges.find((e) => e.id === id);
    if (!edge) continue;
    next = updateEdge(next, id, {
      fromNode: edge.toNode,
      toNode: edge.fromNode,
      fromSide: edge.toSide,
      toSide: edge.fromSide,
    });
  }
  return next;
}

/** A connection from the first card to the second, unless they already have one. */
export function connect(doc: CanvasDoc, from: string, to: string, id: string = createId()): CanvasDoc {
  const joined = doc.edges.some(
    (e) => (e.fromNode === from && e.toNode === to) || (e.fromNode === to && e.toNode === from),
  );
  return joined ? doc : addEdge(doc, { id, fromNode: from, toNode: to });
}

export const colour = (
  doc: CanvasDoc,
  cards: ReadonlySet<string>,
  edges: ReadonlySet<string>,
  color?: CanvasColor,
) => setColor(doc, [...cards, ...edges], color);

/** Shows one section of a note, or all of it again. */
export const narrow = (doc: CanvasDoc, id: string, heading: string | null) =>
  updateNode(doc, id, { subpath: heading === null ? undefined : `#${heading}` });

/** A web address as the card keeps it, or null when the text is not one. */
export function webAddress(text: string): string | null {
  const typed = text.trim();
  if (!typed || /\s/.test(typed)) return null;
  const withScheme = /^[a-z][a-z0-9+.-]*:(?!\d)/i.test(typed) ? typed : `https://${typed}`;
  try {
    const url = new URL(withScheme);
    if (url.protocol !== "http:" && url.protocol !== "https:") return null;
    return url.hostname.includes(".") || url.hostname === "localhost" ? withScheme : null;
  } catch {
    return null;
  }
}
