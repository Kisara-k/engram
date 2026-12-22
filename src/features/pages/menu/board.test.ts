import { describe, expect, it } from "vitest";
import { parseCanvas } from "../../canvas/model";
import { withNote } from "./board";

describe("put on a board", () => {
  it("adds one card at a free place and leaves a board that shows the note alone", () => {
    const one = withNote(parseCanvas(""), "Ideas/A.md");
    const two = withNote(one, "Ideas/B.md");
    expect(two.nodes).toHaveLength(2);
    const [a, b] = two.nodes;
    expect(
      b.x >= a.x + a.width || b.y >= a.y + a.height || b.x + b.width <= a.x || b.y + b.height <= a.y,
    ).toBe(true);
    expect(withNote(two, "Ideas/A.md")).toBe(two);
  });
});
