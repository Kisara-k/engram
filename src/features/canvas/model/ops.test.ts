import { describe, expect, it } from "vitest";
import { serializeCanvas } from "./format";
import { groupMembers } from "./geometry";
import {
  align,
  arrange,
  changeLabel,
  distribute,
  duplicate,
  groupAround,
  moveNodes,
  removeItems,
  setColor,
  textToNote,
  updateNode,
} from "./ops";
import { outline } from "./outline";
import type { CanvasDoc, CanvasNode } from "./types";

const card = (id: string, x: number, y: number, width = 100, height = 60): CanvasNode => ({
  id,
  type: "text",
  x,
  y,
  width,
  height,
  text: id,
});
const group: CanvasNode = { id: "g", type: "group", x: -20, y: -20, width: 300, height: 200 };
const doc: CanvasDoc = {
  nodes: [group, card("a", 0, 0), card("b", 150, 40), card("c", 400, 300, 200, 100)],
  edges: [
    { id: "ab", fromNode: "a", toNode: "b", label: "leads to" },
    { id: "bc", fromNode: "b", toNode: "c", toEnd: "none" },
  ],
};
const places = (d: CanvasDoc) => Object.fromEntries(d.nodes.map((n) => [n.id, [n.x, n.y]]));
const ids = () => {
  let n = 0;
  return () => `new${++n}`;
};

describe("canvas operations", () => {
  it("takes group membership from geometry", () => {
    expect(groupMembers(doc, "g").map((n) => n.id)).toEqual(["a", "b"]);
    expect(groupMembers(doc, "a")).toEqual([]);
  });

  it("moves a group with what is in it, once", () => {
    const moved = moveNodes(doc, ["g", "a"], 10, 5);
    expect(places(moved)).toEqual({ g: [-10, -15], a: [10, 5], b: [160, 45], c: [400, 300] });
    expect(places(doc).a).toEqual([0, 0]);
    expect(moveNodes(doc, ["a"], 0, 0)).toBe(doc);
  });

  it.each([
    ["left", { a: [0, 0], b: [0, 40], c: [0, 300] }],
    ["center", { a: [250, 0], b: [250, 40], c: [200, 300] }],
    ["right", { a: [500, 0], b: [500, 40], c: [400, 300] }],
    ["top", { a: [0, 0], b: [150, 0], c: [400, 0] }],
    ["middle", { a: [0, 170], b: [150, 170], c: [400, 150] }],
    ["bottom", { a: [0, 340], b: [150, 340], c: [400, 300] }],
  ] as const)("aligns %s", (mode, expected) => {
    expect(places(align(doc, ["a", "b", "c"], mode))).toMatchObject(expected);
  });

  it("distributes with equal gaps between the outer two", () => {
    expect(places(distribute(doc, ["c", "a", "b"], "x"))).toMatchObject({
      a: [0, 0],
      b: [200, 40],
      c: [400, 300],
    });
    expect(places(distribute(doc, ["c", "a", "b"], "y"))).toMatchObject({ b: [150, 150] });
    expect(distribute(doc, ["a", "b"], "x")).toBe(doc);
  });

  it("arranges in a row, a column and a grid", () => {
    const all = ["a", "b", "c"];
    expect(places(arrange(doc, all, "row"))).toMatchObject({ a: [0, 0], b: [140, 0], c: [280, 0] });
    expect(places(arrange(doc, all, "column"))).toMatchObject({ a: [0, 0], b: [0, 100], c: [0, 200] });
    expect(places(arrange(doc, all, "grid"))).toMatchObject({ a: [0, 0], b: [240, 0], c: [0, 100] });
  });

  it("duplicates cards with the connections between them", () => {
    const copy = duplicate(doc, ["g"], { dx: 40, dy: 40 }, ids());
    expect(copy.ids).toEqual(["new1", "new2", "new3"]);
    expect(copy.doc.nodes.slice(4).map((n) => [n.id, n.type, n.x, n.y])).toEqual([
      ["new1", "group", 20, 20],
      ["new2", "text", 40, 40],
      ["new3", "text", 190, 80],
    ]);
    expect(copy.doc.edges.slice(2)).toEqual([
      { id: "new4", fromNode: "new2", toNode: "new3", label: "leads to" },
    ]);
  });

  it("removes cards with their connections", () => {
    const next = removeItems(doc, new Set(["a"]));
    expect(next.nodes.map((n) => n.id)).toEqual(["g", "b", "c"]);
    expect(next.edges.map((e) => e.id)).toEqual(["bc"]);
    expect(removeItems(doc, new Set(), new Set(["bc"])).edges).toHaveLength(1);
    expect(removeItems(doc, new Set(["none"]))).toBe(doc);
  });

  it("colours cards and connections and removes the colour again", () => {
    const red = setColor(doc, ["a", "ab"], "1");
    expect(red.nodes[1].color).toBe("1");
    expect(red.edges[0].color).toBe("1");
    expect(serializeCanvas(setColor(red, ["a", "ab"]))).toBe(serializeCanvas(doc));
  });

  it("puts a group under the chosen cards", () => {
    const made = groupAround(doc, ["b", "c"], "Later", 40, ids());
    expect(made.doc.nodes[0]).toEqual({
      id: "new1",
      type: "group",
      label: "Later",
      x: 110,
      y: 0,
      width: 530,
      height: 440,
    });
    expect(groupMembers(made.doc, "new1").map((n) => n.id)).toEqual(["b", "c"]);
  });

  it("turns a text card into a note card", () => {
    const next = textToNote(updateNode(doc, "a", { color: "2" }), "a", "Ideas/a.md");
    expect(next.nodes[1]).toEqual({
      id: "a",
      type: "file",
      file: "Ideas/a.md",
      x: 0,
      y: 0,
      width: 100,
      height: 60,
      color: "2",
    });
    expect(textToNote(doc, "g", "x.md")).toBe(doc);
  });

  it("names gestures for the history", () => {
    expect(changeLabel("Move", 1)).toBe("Move card");
    expect(changeLabel("Delete", 2, 1)).toBe("Delete 2 cards and connection");
  });

  it("outlines a canvas in text", () => {
    expect(outline(doc)).toContain('- [g] group "" holds a, b');
    expect(outline(doc)).toContain('- [a] -> [b] "leads to"');
    expect(outline(doc)).toContain("- [b] - [c]");
  });
});
