/// <reference types="node" />
// The focus mark of docs/DESIGN.md and the reveal rule are style, which jsdom cannot lay out, so
// the sheets are read.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const sheet = (name: string) =>
  readFileSync(new URL(`./${name}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");

describe("focus mark", () => {
  it("is on every control and never taken away by the shared controls", () => {
    // The kit draws it; nothing the shared sheets say may stand against it.
    expect(sheet("../theme-kit/ui/ui-kit.css")).toContain(":focus-visible { outline: var(--ui-focus-line);");
    expect(sheet("base.css")).not.toMatch(/outline/);
    expect(sheet("controls.css")).not.toMatch(/outline:\s*(none|0)/);
  });
});

describe("hover reveal", () => {
  it("hides by opacity only, so nothing moves and Tab still reaches it", () => {
    const css = sheet("controls.css");
    expect(css).toMatch(/\.reveal \{\s*opacity: var\(--reveal, 1\);\s*\}/);
    expect(css).toMatch(/\.reveal-group:focus-within,[^{]*\{\n\s*--reveal: 1;/);
  });
});
