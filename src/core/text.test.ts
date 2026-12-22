import { describe, expect, it } from "vitest";
import {
  MARK_CLOSE,
  MARK_OPEN,
  appendUnderHeading,
  fuzzyRank,
  inlineParts,
  linkMention,
  localGraph,
  parseFrontmatter,
  splitMarks,
  contextText,
  titleOf,
} from "./text";

describe("splitMarks", () => {
  it("separates highlighted runs", () => {
    expect(splitMarks(`a ${MARK_OPEN}hit${MARK_CLOSE} b`)).toEqual([
      { text: "a ", hit: false },
      { text: "hit", hit: true },
      { text: " b", hit: false },
    ]);
    expect(splitMarks("plain")).toEqual([{ text: "plain", hit: false }]);
  });
});

describe("inlineParts", () => {
  it("finds wikilinks with headings and aliases, embeds and tags", () => {
    const parts = inlineParts(
      "See [[Deep Work]], [[Flow#Goals|the goals]] ![[img.png]] #focus and a#b (#x/y) #123",
    );
    expect(parts.filter((p) => p.type === "link")).toEqual([
      { type: "link", target: "Deep Work", heading: null, label: "Deep Work" },
      { type: "link", target: "Flow", heading: "Goals", label: "the goals" },
      { type: "link", target: "img.png", heading: null, label: "img.png" },
    ]);
    expect(parts.filter((p) => p.type === "tag")).toEqual([
      { type: "tag", tag: "focus" },
      { type: "tag", tag: "x/y" },
    ]);
    expect(parts.map((p) => (p.type === "text" ? p.value : "")).join("")).toContain("a#b");
  });
  it("shows a heading-only link as its heading", () => {
    expect(inlineParts("[[#Part]]")).toEqual([{ type: "text", value: "Part" }]);
  });
});

describe("parseFrontmatter", () => {
  it("reads scalars and both list forms", () => {
    const fm = parseFrontmatter(
      '---\ntype: idea\ntags: [a, "b c"]\naliases:\n  - One\n  - Two\nsource: "[[Book]]"\n---\nBody\nmore',
    );
    expect(fm.fields).toEqual([
      ["type", "idea"],
      ["tags", ["a", "b c"]],
      ["aliases", ["One", "Two"]],
      ["source", "[[Book]]"],
    ]);
    expect(fm.body).toBe("Body\nmore");
    expect(fm.lines).toBe(8);
  });
  it("leaves text without a closed block alone", () => {
    expect(parseFrontmatter("---\nopen").body).toBe("---\nopen");
    expect(parseFrontmatter("plain").fields).toEqual([]);
  });
});

describe("fuzzyRank", () => {
  it("orders exact, prefix, word, inside, letters", () => {
    const rank = (n: string) => fuzzyRank("deep", n);
    expect(rank("Deep")).toBe(0);
    expect(rank("Deep Work")!).toBeLessThan(rank("On Deep Work")!);
    expect(rank("On Deep Work")!).toBeLessThan(rank("Indeep")!);
    expect(fuzzyRank("dpw", "Deep Work")).not.toBeNull();
    expect(fuzzyRank("xyz", "Deep Work")).toBeNull();
  });
});

describe("appendUnderHeading", () => {
  it("adds to an existing section or creates it", () => {
    expect(appendUnderHeading("Text\n", "Related", "- [[A]]")).toBe("Text\n\n## Related\n- [[A]]\n");
    expect(appendUnderHeading("## Related\n- [[A]]\n\n## Next\nx\n", "related", "- [[B]]")).toBe(
      "## Related\n- [[A]]\n- [[B]]\n\n## Next\nx\n",
    );
  });
});

describe("linkMention", () => {
  it("links the first plain mention only, keeping the written case", () => {
    expect(linkMention("About deep work and Deep Work.", "Deep Work")).toBe(
      "About [[Deep Work|deep work]] and Deep Work.",
    );
    expect(
      linkMention("---\ntitle: Deep Work\n---\nAlready [[Deep Work]] but Deep Work again", "Deep Work"),
    ).toBe("---\ntitle: Deep Work\n---\nAlready [[Deep Work]] but [[Deep Work]] again");
    expect(linkMention("Only [[Deep Work]] and `Deep Work` and Deep Workshop", "Deep Work")).toBeNull();
  });
});

describe("localGraph", () => {
  it("keeps nodes within the depth", () => {
    const node = (id: string) => ({ id, name: id, kind: "note", tags: [], degree: 0, missing: false });
    const graph = {
      nodes: ["a", "b", "c", "d"].map(node),
      edges: [
        ["a", "b"],
        ["b", "c"],
        ["c", "d"],
      ] as [string, string][],
    };
    expect(localGraph(graph, "a", 1).nodes.map((n) => n.id)).toEqual(["a", "b"]);
    expect(localGraph(graph, "a", 2).edges).toEqual([
      ["a", "b"],
      ["b", "c"],
    ]);
  });
});

describe("context of a link", () => {
  it("reads as text, without link, emphasis or block syntax", () => {
    expect(contextText("- Item 1 with **bold**, a [[Spaced repetition|link]] and #learning/memory")).toBe(
      "Item 1 with bold, a link and #learning/memory",
    );
    expect(contextText("Tried a longer interval, see [[Spaced repetition#^interval-rule]].")).toBe(
      "Tried a longer interval, see Spaced repetition.",
    );
    expect(contextText("> A `code` and *stress* line ^my-block")).toBe("A code and stress line");
  });

  it("does not repeat the page it is shown on", () => {
    expect(contextText("- [[Testing]]", "Testing")).toBe("");
    expect(contextText("- Supports: [[Testing]] (medium)", "Testing")).toBe("Supports (medium)");
    expect(contextText("Take [[Testing]] to the club.", "Testing")).toBe("Take Testing to the club.");
  });

  it("writes a journal entry's date out", () => {
    expect(titleOf("2026-10-01", "note")).toBe("2026-10-01");
    expect(titleOf("2026-10-01", "journal")).toContain("2026");
    expect(titleOf("2026-10-01", "journal")).not.toContain("-10-");
  });
});

