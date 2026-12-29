import { describe, expect, it } from "vitest";
import { groupPieces, splitText } from "./split";

const blocks = (body: string) => splitText(body).map((p) => [p.block, p.text]);

describe("a source's text in pieces", () => {
  it("gives every paragraph, list, table and code block its id", () => {
    const body =
      "## One\n\nFirst. ^p1\n\n%%p. 2%%\n\n- a\n- b\n\n^p2\n\n```py\n# no heading\n\nx ^p9\n```\n\n^p3\n\n| a |\n|---|\n\n^p4\n";
    expect(blocks(body)).toEqual([
      [null, "## One"],
      ["p1", "First."],
      ["p2", "- a\n- b"],
      ["p3", "```py\n# no heading\n\nx ^p9\n```"],
      ["p4", "| a |\n|---|"],
    ]);
    expect(splitText(body)[0].level).toBe(2);
  });

  it("keeps what was added by hand, apart from the paragraph after it", () => {
    expect(blocks("Mine.\n\nAlso\nmine.\n\nTheirs. ^p1\n\nEnd.")).toEqual([
      [null, "Mine.\n\nAlso\nmine."],
      ["p1", "Theirs."],
      [null, "End."],
    ]);
  });

  it("leads from a footnote's mark to the note", () => {
    expect(blocks("Said[^1] so[^9]. ^p1\n\n[^1]: By whom. ^p2")).toEqual([
      ["p1", "Said[[#^p2|1]] so[^9]."],
      ["p2", "(1) By whom."],
    ]);
  });

  it("groups them by about a screen", () => {
    const text = (word: string) =>
      Array.from({ length: 40 }, (_, i) => `${word.padEnd(300, "x")} ^p${i}`).join("\n\n");
    const groups = groupPieces(splitText(text("a")));
    expect(groups.length).toBe(4);
    expect(groups.flat().length).toBe(40);
  });
});
