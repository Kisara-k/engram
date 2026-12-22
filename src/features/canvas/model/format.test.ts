import { describe, expect, it } from "vitest";
import sample from "../../../../scripts/sample-vault/Map.canvas?raw";
import { CanvasParseError, parseCanvas, serializeCanvas } from "./format";
import { updateNode } from "./ops";

const unknown = JSON.stringify({
  version: { by: "other tool" },
  nodes: [
    { id: "b", type: "hologram", x: 1.5, y: -2, width: 10, height: 10, depth: [3] },
    { id: "a", type: "text", x: 0, y: 0, width: 10, height: 10, text: "two\nlines", pinned: true },
  ],
  edges: [{ id: "e", fromNode: "a", toNode: "gone", style: "dashed", toEnd: "diamond" }],
});

describe("canvas files", () => {
  it.each([
    ["the sample canvas", sample],
    ["a file with unknown fields and card types", unknown],
  ])("loads and saves %s without loss and in the same order", (_name, source) => {
    const saved = serializeCanvas(parseCanvas(source));
    expect(JSON.parse(saved)).toEqual(JSON.parse(source));
    expect(Object.keys(JSON.parse(saved))).toEqual(Object.keys(JSON.parse(source)));
    expect(JSON.parse(saved).nodes.map((n: { id: string }) => n.id)).toEqual(
      JSON.parse(source).nodes.map((n: { id: string }) => n.id),
    );
    expect(serializeCanvas(parseCanvas(saved))).toBe(saved);
  });

  it("writes one item per line, so one changed card changes one line", () => {
    const doc = parseCanvas(sample);
    const before = serializeCanvas(doc).split("\n");
    const after = serializeCanvas(updateNode(doc, "file-note", { x: 360 })).split("\n");
    expect(before).toHaveLength(2 + 2 + doc.nodes.length + 2 + doc.edges.length);
    expect(after.filter((line, i) => line !== before[i])).toHaveLength(1);
  });

  it("reads an empty file, {} and a byte order mark, and writes both lists", () => {
    for (const source of ["", "{}", "\uFEFF{}\n"])
      expect(serializeCanvas(parseCanvas(source))).toBe('{\n\t"nodes":[],\n\t"edges":[]\n}');
  });

  it.each([
    ["not json", "nope"],
    ["not an object", "[]"],
    ["nodes not a list", '{"nodes":{}}'],
    ["a card without place", '{"nodes":[{"id":"a","type":"group"}]}'],
    ["a text card without text", '{"nodes":[{"id":"a","type":"text","x":0,"y":0,"width":1,"height":1}]}'],
    ["a connection without ends", '{"edges":[{"id":"e"}]}'],
    [
      "an id used twice",
      '{"edges":[{"id":"e","fromNode":"a","toNode":"b"},{"id":"e","fromNode":"a","toNode":"b"}]}',
    ],
  ])("refuses %s", (_name, source) => {
    expect(() => parseCanvas(source)).toThrow(CanvasParseError);
  });
});
