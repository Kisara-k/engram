// Between the canvas document and xyflow: the node and edge lists, and where cards are while a
// pointer or key gesture is under way. No DOM here.
import { MarkerType, type Edge, type Node } from "@xyflow/react";
import {
  bounds,
  rectOf,
  snapMove,
  snapResize,
  withMembers,
  type CanvasDoc,
  type CanvasNode,
  type Guide,
  type Rect,
  type Side,
  type SnapOptions,
} from "../model";

export type CardKind = "text" | "file" | "link" | "group" | "unknown";
export type CardNode = Node<{ card: CanvasNode }>;

export const cardKind = (card: CanvasNode): CardKind =>
  card.type === "text" || card.type === "file" || card.type === "link" || card.type === "group"
    ? card.type
    : "unknown";

/** A preset or hex colour of the file as a CSS colour; presets are tokens of canvas.css. */
export function cssColor(color: string | undefined): string | undefined {
  if (!color) return undefined;
  if (/^[1-6]$/.test(color)) return `var(--canvas-preset-${color})`;
  return /^#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(color) ? color : undefined;
}

export function describeCard(card: CanvasNode): string {
  const first = (text: string) => text.split("\n").find((line) => line.trim()) ?? "empty";
  switch (cardKind(card)) {
    case "text":
      return `Text card: ${first(card.text ?? "")}`;
    case "file": {
      const file = card.file ?? "";
      const name = file.slice(file.lastIndexOf("/") + 1).replace(/\.md$/i, "");
      const what = /\.md$/i.test(file) ? "Note" : "Attachment";
      return `${what} card: ${name}${card.subpath ? `, ${card.subpath.replace(/^#\^?/, "")}` : ""}`;
    }
    case "link":
      return `Link card: ${card.url}`;
    case "group":
      return `Group: ${card.label || "no name"}`;
    default:
      return `Card of type ${card.type}`;
  }
}

export interface FlowNodeState {
  selected: ReadonlySet<string>;
  /** Places of cards under a gesture not yet committed. */
  rects: ReadonlyMap<string, Rect>;
  /** Sizes xyflow has measured, which it needs back to keep a card's connection points. */
  measured: ReadonlyMap<string, { width: number; height: number }>;
}

/** Nodes already made, by card, so that a gesture re-renders only what it moves. */
export type NodeCache = WeakMap<CanvasNode, CardNode>;

export function toFlowNodes(doc: CanvasDoc, state: FlowNodeState, cache?: NodeCache): CardNode[] {
  return doc.nodes.map((card) => {
    const rect = state.rects.get(card.id) ?? card;
    const selected = state.selected.has(card.id);
    const measured = state.measured.get(card.id);
    const made = cache?.get(card);
    if (
      made &&
      made.selected === selected &&
      made.measured === measured &&
      made.position.x === rect.x &&
      made.position.y === rect.y &&
      made.width === rect.width &&
      made.height === rect.height
    )
      return made;
    const group = card.type === "group";
    const node: CardNode = {
      id: card.id,
      type: cardKind(card),
      position: { x: rect.x, y: rect.y },
      width: rect.width,
      height: rect.height,
      measured,
      selected,
      // Groups lie under everything; among the rest the file's order decides.
      zIndex: group ? 0 : 1,
      // A group's inside lets the pointer through, so a box can be drawn in it.
      style: group ? { pointerEvents: "none" as const } : undefined,
      ariaLabel: describeCard(card),
      data: { card },
    };
    cache?.set(card, node);
    return node;
  });
}

/** The sides a connection uses when the file names none: those facing each other. */
export function facingSides(from: Rect, to: Rect): { fromSide: Side; toSide: Side } {
  const dx = to.x + to.width / 2 - (from.x + from.width / 2);
  const dy = to.y + to.height / 2 - (from.y + from.height / 2);
  if (Math.abs(dx) >= Math.abs(dy))
    return dx >= 0 ? { fromSide: "right", toSide: "left" } : { fromSide: "left", toSide: "right" };
  return dy >= 0 ? { fromSide: "bottom", toSide: "top" } : { fromSide: "top", toSide: "bottom" };
}

export function sidePoint(rect: Rect, side: Side): { x: number; y: number } {
  const x = side === "left" ? rect.x : side === "right" ? rect.x + rect.width : rect.x + rect.width / 2;
  const y = side === "top" ? rect.y : side === "bottom" ? rect.y + rect.height : rect.y + rect.height / 2;
  return { x, y };
}

const SIDES: readonly string[] = ["top", "right", "bottom", "left"];

export function edgeSides(from: Rect, to: Rect, fromSide?: string, toSide?: string) {
  const facing = facingSides(from, to);
  return {
    fromSide: fromSide && SIDES.includes(fromSide) ? (fromSide as Side) : facing.fromSide,
    toSide: toSide && SIDES.includes(toSide) ? (toSide as Side) : facing.toSide,
  };
}

export function toFlowEdges(
  doc: CanvasDoc,
  selected: ReadonlySet<string>,
  rects: ReadonlyMap<string, Rect>,
): Edge[] {
  const cards = new Map(doc.nodes.map((n) => [n.id, rects.get(n.id) ?? rectOf(n)]));
  return doc.edges.flatMap((edge) => {
    const from = cards.get(edge.fromNode);
    const to = cards.get(edge.toNode);
    // A connection to a card that is not there stays in the file and is not drawn.
    if (!from || !to) return [];
    const sides = edgeSides(from, to, edge.fromSide, edge.toSide);
    const own = cssColor(edge.color);
    const color = own ?? "var(--t-text-3)";
    const marker = { type: MarkerType.ArrowClosed, color };
    return [
      {
        id: edge.id,
        source: edge.fromNode,
        target: edge.toNode,
        sourceHandle: sides.fromSide,
        targetHandle: sides.toSide,
        selected: selected.has(edge.id),
        label: edge.label || undefined,
        markerStart: edge.fromEnd === "arrow" ? marker : undefined,
        markerEnd: (edge.toEnd ?? "arrow") === "arrow" ? marker : undefined,
        ariaLabel: `Connection${edge.label ? `: ${edge.label}` : ""}`,
        style: {
          "--xy-edge-stroke": color,
          "--xy-edge-stroke-selected": own ?? "var(--t-accent-text)",
        } as Record<string, string>,
      },
    ];
  });
}

export interface Gesture {
  rects: Map<string, Rect>;
  guides: Guide[];
}

/** While cards are dragged: all of them, and the members of dragged groups, shift as one. */
export function dragGesture(
  doc: CanvasDoc,
  positions: ReadonlyMap<string, { x: number; y: number }>,
  snap: SnapOptions,
): Gesture {
  const lead = doc.nodes.find((n) => positions.has(n.id));
  if (!lead) return { rects: new Map(), guides: [] };
  const to = positions.get(lead.id)!;
  const dx = to.x - lead.x;
  const dy = to.y - lead.y;
  const ids = withMembers(doc, positions.keys());
  const moving = doc.nodes.filter((n) => ids.has(n.id));
  const box = bounds(moving)!;
  const snapped = snapMove(
    { ...box, x: box.x + dx, y: box.y + dy },
    doc.nodes.filter((n) => !ids.has(n.id)),
    snap,
  );
  return {
    rects: new Map(
      moving.map((n) => [
        n.id,
        {
          ...rectOf(n),
          x: Math.round(n.x + dx + snapped.dx),
          y: Math.round(n.y + dy + snapped.dy),
        },
      ]),
    ),
    guides: snapped.guides,
  };
}

/** While a card is resized: only the edges the pointer moved are snapped. */
export function resizeGesture(doc: CanvasDoc, id: string, raw: Rect, snap: SnapOptions): Gesture {
  const card = doc.nodes.find((n) => n.id === id);
  if (!card) return { rects: new Map(), guides: [] };
  const moved = {
    left: raw.x !== card.x,
    top: raw.y !== card.y,
    right: raw.x + raw.width !== card.x + card.width,
    bottom: raw.y + raw.height !== card.y + card.height,
  };
  const result = snapResize(
    raw,
    moved,
    doc.nodes.filter((n) => n.id !== id),
    snap,
  );
  return { rects: new Map([[id, result.rect]]), guides: result.guides };
}
