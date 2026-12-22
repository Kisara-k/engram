import { describe, expect, it } from "vitest";
import sample from "../../../../scripts/sample-vault/Map.canvas?raw";
import { parseCanvas, type SnapOptions } from "../model";
import { cssColor, dragGesture, facingSides, resizeGesture, toFlowEdges, toFlowNodes } from "./flow";

const doc = parseCanvas(sample);
const free: SnapOptions = { grid: null, cards: false, threshold: 8 };
const none = new Set<string>();

describe("canvas to xyflow", () => {
  it("maps cards in file order, with groups underneath", () => {
    const nodes = toFlowNodes(doc, { selected: none, rects: new Map(), measured: new Map() });
    expect(nodes.map((n) => [n.id, n.type, n.zIndex])).toEqual(
      doc.nodes.map((n) => [n.id, n.type, n.type === "group" ? 0 : 1]),
    );
  });

  it("makes a new node only for a card that changed", () => {
    const state = { selected: none, rects: new Map(), measured: new Map() };
    const cache = new WeakMap();
    const first = toFlowNodes(doc, state, cache);
    const moved = { ...state, rects: new Map([["file-note", { x: 1, y: 2, width: 3, height: 4 }]]) };
    const second = toFlowNodes(doc, moved, cache);
    expect(second.filter((n, i) => n !== first[i]).map((n) => n.id)).toEqual(["file-note"]);
  });

  it("maps ends, sides and colours of connections and skips a dangling one", () => {
    const edges = toFlowEdges(
      { ...doc, edges: [...doc.edges, { id: "lost", fromNode: "gone", toNode: "file-note" }] },
      none,
      new Map(),
    );
    expect(edges.map((e) => [e.id, !!e.markerStart, !!e.markerEnd])).toEqual([
      ["edge-question-note", false, true],
      ["edge-section-note", false, false],
      ["edge-note-image", true, true],
      ["edge-note-link", false, true],
    ]);
    // No sides in the file: the facing ones, without writing them back.
    expect([edges[3].sourceHandle, edges[3].targetHandle]).toEqual(["right", "left"]);
    expect(cssColor("2")).toBe("var(--canvas-preset-2)");
    expect(cssColor("#8a7dff")).toBe("#8a7dff");
    expect(cssColor("url(x)")).toBeUndefined();
    expect(facingSides(doc.nodes[1], doc.nodes[3]).fromSide).toBe("bottom");
  });

  it("drags a group with its members by one offset", () => {
    const group = doc.nodes[0];
    const gesture = dragGesture(doc, new Map([[group.id, { x: group.x + 33, y: group.y }]]), free);
    expect([...gesture.rects.keys()]).toEqual(["group-basics", "text-question", "file-note", "file-section"]);
    expect(gesture.rects.get("file-note")).toMatchObject({ x: 373, y: 0 });
  });

  it("snaps a drag to the grid and a resize only at the moved edge", () => {
    const grid = { grid: 20, cards: false, threshold: 8 };
    const moved = dragGesture(doc, new Map([["link-spec", { x: 731, y: 188 }]]), grid);
    expect(moved.rects.get("link-spec")).toMatchObject({ x: 740, y: 180 });
    const resized = resizeGesture(doc, "link-spec", { x: 720, y: 180, width: 251, height: 120 }, grid);
    expect(resized.rects.get("link-spec")).toEqual({ x: 720, y: 180, width: 260, height: 120 });
  });
});
