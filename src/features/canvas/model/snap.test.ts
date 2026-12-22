import { describe, expect, it } from "vitest";
import { snapMove, snapResize, snapValue, type SnapOptions } from "./snap";

const options: SnapOptions = { grid: 20, cards: true, threshold: 6 };
const other = { x: 300, y: 107, width: 100, height: 50 };

describe("snapping", () => {
  it("snaps to the grid, negatives included", () => {
    expect([snapValue(9, 20), snapValue(11, 20), snapValue(-31, 20), snapValue(-4, 20)]).toEqual([
      0, 20, -40, 0,
    ]);
  });

  it("prefers a near line of another card over the grid, per axis", () => {
    const result = snapMove({ x: 47, y: 104, width: 80, height: 40 }, [other], options);
    expect(result).toEqual({ dx: -7, dy: 3, guides: [{ axis: "y", at: 107 }] });
  });

  it("aligns middles and opposite edges", () => {
    // Its middle (352) to the other card's middle (350); its bottom (105) to the other's top (107).
    const result = snapMove({ x: 312, y: 65, width: 80, height: 40 }, [other], options);
    expect(result).toMatchObject({ dx: -2, dy: 2 });
  });

  it("does nothing without grid and cards", () => {
    const off = { grid: null, cards: false, threshold: 6 };
    expect(snapMove({ x: 301, y: 108, width: 1, height: 1 }, [other], off)).toEqual({
      dx: 0,
      dy: 0,
      guides: [],
    });
  });

  it("snaps only the resized edges and keeps a minimum size", () => {
    const rect = { x: 3, y: 0, width: 292, height: 51 };
    expect(snapResize(rect, { right: true, bottom: true }, [other], options).rect).toEqual({
      x: 3,
      y: 0,
      width: 297,
      height: 60,
    });
    const squashed = snapResize({ x: 0, y: 0, width: 2, height: 2 }, { left: true }, [], options);
    expect(squashed.rect).toMatchObject({ x: -18, width: 20 });
  });
});
