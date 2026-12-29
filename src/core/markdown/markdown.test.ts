import { describe, expect, it } from "vitest";
import { drawnLines } from "./drawn.ts";
import { CALLOUT_ALIASES, CALLOUT_TYPES, calloutType, parseCalloutHeader } from "./callouts.ts";
import { commentRanges, stripComments } from "./comments.ts";
import { frontmatterLength } from "./frontmatter.ts";
import { markdownParser } from "./lezer.ts";
import { mathSpanEnd } from "./math.ts";
import { parseImageSize, splitImageAlt } from "./size.ts";
import { findTags } from "./tags.ts";
import { parseWikilink, wikilinkAnchor, wikilinkLabel } from "./wikilink.ts";
import fixture from "../../../scripts/sample-vault/Markdown tour.md?raw";

const tour = fixture.replace(/\r\n/g, "\n");
const body = tour.slice(frontmatterLength(tour));

/** The source text of every node of one kind. */
function nodes(name: string, source = body): string[] {
  const out: string[] = [];
  markdownParser.parse(source).iterate({
    enter(node) {
      if (node.name === name) out.push(source.slice(node.from, node.to));
    },
  });
  return out;
}

describe("wikilink parts", () => {
  it.each([
    ["Spaced repetition", "Spaced repetition", [], null, null],
    ["Spaced repetition|the spacing effect", "Spaced repetition", [], null, "the spacing effect"],
    ["Spaced repetition#Why it works#Effort", "Spaced repetition", ["Why it works", "Effort"], null, null],
    ["Spaced repetition#^interval-rule", "Spaced repetition", [], "interval-rule", null],
    ["#Tables", "", ["Tables"], null, null],
    ["Spaced repetition\\|a link", "Spaced repetition", [], null, "a link"],
  ])("reads [[%s]]", (inner, target, headings, block, alias) => {
    expect(parseWikilink(inner)).toMatchObject({ target, headings, block, alias });
  });

  it("covers the backslash of an escaped pipe", () => {
    const { pipe } = parseWikilink("a\\|b");
    expect(pipe).toEqual({ from: 1, to: 3 });
  });

  it("labels and anchors", () => {
    expect(wikilinkLabel(parseWikilink("N#H#S"))).toBe("N › H › S");
    expect(wikilinkLabel(parseWikilink("#Tables"))).toBe("Tables");
    expect(wikilinkAnchor(parseWikilink("N#H#S"))).toBe("H#S");
    expect(wikilinkAnchor(parseWikilink("N#^id"))).toBe("^id");
    expect(wikilinkAnchor(parseWikilink("N"))).toBeNull();
  });
});

describe("image sizes", () => {
  it("reads widths and heights", () => {
    expect(parseImageSize("160")).toEqual({ width: 160, height: null });
    expect(parseImageSize("160x80")).toEqual({ width: 160, height: 80 });
    expect(parseImageSize("wide")).toBeNull();
    expect(parseWikilink("landscape.png|160x80").size).toEqual({ width: 160, height: 80 });
    expect(splitImageAlt("A remote picture|200")).toEqual({
      alt: "A remote picture",
      size: { width: 200, height: null },
    });
    expect(splitImageAlt("A | B")).toEqual({ alt: "A | B", size: null });
  });
});

describe("tags", () => {
  it("follows the index's rule", () => {
    expect(findTags("#a #a/b (#ab) x#no #123 #1a #é-x").map((t) => t.tag)).toEqual([
      "a",
      "a/b",
      "ab",
      "1a",
      "é-x",
    ]);
  });

  it("finds them in the tour, not in code", () => {
    expect(nodes("Hashtag")).toEqual(["#reference", "#learning/memory", "#a", "#a/b", "#ab"]);
  });
});

describe("callouts", () => {
  it("knows thirteen types and their aliases", () => {
    expect(CALLOUT_TYPES).toHaveLength(13);
    for (const [alias, type] of Object.entries(CALLOUT_ALIASES)) expect(calloutType(alias)).toBe(type);
    expect(calloutType("Unheard-of")).toBe("note");
  });

  it("reads type, title and fold", () => {
    expect(parseCalloutHeader("[!question]- Question, folded")).toMatchObject({
      type: "question",
      fold: "closed",
      title: "Question, folded",
    });
    expect(parseCalloutHeader("[!TLDR]+")).toMatchObject({ type: "abstract", fold: "open", title: "Tldr" });
    expect(parseCalloutHeader("plain quote")).toBeNull();
  });

  it("marks every header of the tour instead of reading a link", () => {
    const written = [...body.matchAll(/^> (\[![^\]]+\][+-]?)/gm)].map((m) => m[1]);
    expect(nodes("CalloutMark")).toEqual(written);
    expect(nodes("Link").filter((l) => l.startsWith("[!"))).toEqual([]);
  });
});

describe("the tour note", () => {
  it("has wikilinks and embeds, the one in a table included", () => {
    const links = nodes("Wikilink");
    expect(links).toContain("[[#Tables]]");
    expect(links).toContain("[[Spaced repetition\\|a link]]");
    expect(links).not.toContain("[[not a link]]");
    expect(nodes("Embed")).toContain("![[landscape.png|160x80]]");
    expect(nodes("Embed")).toContain("![[Spaced repetition#^interval-rule]]");
    expect(nodes("TableCell").some((c) => c.includes("a link]]"))).toBe(true);
  });

  it("has highlight, strike and comments", () => {
    expect(nodes("Highlight")).toEqual(["==highlighted=="]);
    expect(nodes("Strikethrough")).toEqual(["~~struck through~~"]);
    expect(nodes("ObsidianComment")).toEqual(["%%that reading mode must not show%%"]);
    expect(nodes("ObsidianCommentBlock")).toEqual(["%%\nA block comment.\nIt spans several lines.\n%%"]);
  });

  it("has footnotes of both kinds and their definitions", () => {
    expect(nodes("FootnoteRef")).toEqual(["[^1]", "[^ebbinghaus]"]);
    expect(nodes("InlineFootnote")).toEqual(["^[The text of an inline footnote.]"]);
    const definitions = nodes("FootnoteDefinition");
    expect(definitions).toHaveLength(2);
    expect(definitions[1]).toContain("the second indented.");
  });

  it("has math, and a price is not math", () => {
    expect(nodes("InlineMath")).toEqual(["$R = e^{-t/S}$"]);
    expect(nodes("BlockMath")).toHaveLength(1);
    expect(mathSpanEnd("$5 and $10", 0)).toBeNull();
    expect(mathSpanEnd("$x\\$y$", 0)).toBe(6);
    expect(mathSpanEnd("$$x$$", 0)).toBe(5);
  });
});

describe("blocks", () => {
  it("keeps comments and math inside their quote", () => {
    const source = "> %%\n> hidden\n> %%\n> after\n\n> $$\n> x\n\ntext\n";
    expect(nodes("ObsidianCommentBlock", source)).toEqual(["%%\n> hidden\n> %%"]);
    expect(nodes("BlockMath", source)).toEqual(["$$\n> x"]);
  });

  it("ends a paragraph at a lone fence, unless the fence closes a span", () => {
    expect(nodes("ObsidianCommentBlock", "text\n%%\n\nhidden\n%%\n")).toEqual(["%%\n\nhidden\n%%"]);
    expect(nodes("ObsidianComment", "text %%\nhidden\n%%\n")).toEqual(["%%\nhidden\n%%"]);
  });

  it("leaves text after a closed fence to the paragraph", () => {
    expect(nodes("ObsidianComment", "%%a%% b\n")).toEqual(["%%a%%"]);
    expect(nodes("BlockMath", "$$x$$ is one\n")).toEqual([]);
  });
});

describe("comments for reading mode", () => {
  it("removes them and leaves code alone", () => {
    expect(stripComments("a %%b%% c `%%d%%`")).toBe("a  c `%%d%%`");
    expect(commentRanges(tour)).toHaveLength(2);
    expect(stripComments(tour)).not.toContain("A block comment.");
    expect(stripComments(tour).startsWith("---\ntype: note")).toBe(true);
  });
});

describe("frontmatter", () => {
  it("measures the block", () => {
    expect(frontmatterLength("---\na: 1\n---\nbody")).toBe(13);
    expect(frontmatterLength("\uFEFF---\r\n---\r\n")).toBe(11);
    expect(frontmatterLength("---\nnever closed")).toBe(0);
    expect(frontmatterLength("text\n---\n---\n")).toBe(0);
  });
});

describe("what a page draws itself", () => {
  const idea = "Text\n\n## Connections\n- Source: [[S]] (ch 1)\n- Supports: [[A]] (strong)\n\n## Next\nx";
  it("finds the section only when every line is of the drawn form", () => {
    expect(drawnLines(idea, "idea")).toEqual([[3, 5]]);
    expect(drawnLines(idea, "note")).toEqual([]);
    // A passage link names its reading copy, which has parentheses of its own.
    expect(drawnLines("## Connections\n- Source: [[S]] ([[S (text)#^p1|passage]])\n", "idea")).toEqual([
      [1, 2],
    ]);
    expect(drawnLines("## Action steps\n- Do it. (planned)\n## Evidence\n- Study: X\n", "idea")).toEqual([
      [1, 2],
      [3, 4],
    ]);
    const why = "## Connections\n- Supports: [[A]] (weak)\n  As both say.\n  Both hold: at times\n";
    for (const kind of ["idea", "note", "concept"]) expect(drawnLines(why, kind)).toEqual([[1, 4]]);
    expect(drawnLines(why.replace("  As", "  - As"), "idea")).toEqual([]);
    expect(drawnLines("## Connections\n- Source: [[S]]\n  Seen nowhere.\n", "idea")).toEqual([]);
    expect(drawnLines("## In my words\n\nSo it is.\n\nAnd more.\n## Next\n", "idea")).toEqual([[1, 5]]);
    expect(drawnLines(idea.replace("- Supports", "My own words\n- Supports"), "idea")).toEqual([]);
    expect(drawnLines("Full text: [[T]]\n## Ideas\n- [[A]]\n", "source")).toEqual([
      [1, 1],
      [2, 3],
    ]);
  });
});
