/// <reference types="node" />
// The focus mark of docs/DESIGN.md and the reveal rule are style, which jsdom cannot lay out, so
// the sheets are read.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const sheet = (name: string) =>
  readFileSync(new URL(`./${name}`, import.meta.url), "utf8").replace(/\r\n/g, "\n");

describe("focus mark", () => {
  it("is on every control and never taken away by the shared controls", () => {
    expect(sheet("base.css")).toContain(
      ":focus-visible {\n  outline: 2px solid var(--accent);\n  outline-offset: 2px;\n}",
    );
    expect(sheet("controls.css")).not.toMatch(/outline:\s*(none|0)/);
  });
});

describe("hover reveal", () => {
  it("hides by opacity only, so nothing moves and Tab still reaches it", () => {
    const css = sheet("controls.css");
    expect(css).toContain(".reveal {\n  opacity: var(--reveal, 1);\n}");
    expect(css).toMatch(/\.reveal-group:focus-within,[^{]*\{\n\s*--reveal: 1;/);
  });
});
