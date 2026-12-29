import { describe, expect, it } from "vitest";
import type { Listing, NoteMeta, SearchHit } from "../core/api";
import { MARK_CLOSE, MARK_OPEN, titleOf } from "../core/text";
import { type Asked, filtersOf, findRows, matchItem, noteItems, readFilter } from "./find";
import { plain } from "../core/text";
import { fit } from "./match";

const note = (path: string, kind: string, more: Partial<NoteMeta> = {}): NoteMeta => ({
  path,
  name: path.replace(/^.*\//, "").replace(/\.md$/, ""),
  folder: "",
  kind,
  mtime: 1,
  words: 0,
  tags: [],
  aliases: [],
  excerpt: "",
  item: true,
  ...more,
});

const listing: Listing = {
  notes: [
    note("Ideas/Spacing effect.md", "idea", { aliases: ["Distributed practice"] }),
    note("Sources/Make It Stick.md", "source"),
    note("Library/Make It Stick (text).md", "source-text", { item: false }),
    note("log.md", "note", { item: false }),
    note("Notes/Gardening.md", "note", { mtime: 5 }),
  ],
  folders: [],
  tags: [{ tag: "learning/memory", count: 3 }],
  files: [
    { path: "Boards/Memory map.canvas", name: "Memory map", folder: "Boards", kind: "canvas", mtime: 2 },
  ],
};

const hit = (path: string, more: Partial<SearchHit> = {}): SearchHit => ({
  path,
  name: "n",
  kind: "note",
  snippet: "about soil",
  matched: "text",
  all_words: true,
  ...more,
});
const find = (q: string, more: Partial<Asked> = {}) =>
  findRows({ q, filter: null, listing, recent: [], hits: [], texts: [], ...more });
const labels = (q: string, more: Partial<Asked> = {}) => find(q, more).map((r) => r.label);
const shown = (marked = "") => marked.replaceAll(MARK_OPEN, "<").replaceAll(MARK_CLOSE, ">");

describe("find or ask", () => {
  it("lists what was opened last, then what changed last, the actions and the question", () => {
    const rows = find("", { recent: ["Sources/Make It Stick.md", "Gone.md"] });
    expect(rows.slice(0, 4).map((r) => [r.group, r.label])).toEqual([
      ["Opened lately", "Make It Stick"],
      ["Changed lately", "Gardening"],
      ["Changed lately", "Memory map"],
      ["Changed lately", "Spacing effect"],
    ]);
    expect(rows.filter((r) => r.group === "Actions").map((r) => r.label)).toContain("Undo last change");
    expect(rows.at(-1)?.label).toBe("Ask Engram");
  });

  it("finds an item by alias, a topic by name and a board, and marks what matched", () => {
    const byAlias = find("distributed")[0];
    expect(byAlias).toMatchObject({ group: "Best matches", label: "Spacing effect", within: "also" });
    expect(shown(byAlias.why)).toBe("<Distributed> practice");
    const memory = find("memory");
    expect(memory.slice(0, 2).map((r) => shown(r.marked))).toEqual(["learning/<memory>", "<Memory> map"]);
    expect(memory[0].action).toEqual({ do: "topic", topic: "learning/memory" });
  });

  it("ranks the same title first, then its start, the words in any order, aliases, headings and text", () => {
    const names = ["Why memory wants sleep", "Sleep memory games", "Sleep memory"];
    const notes = [
      note("Head.md", "note"),
      note("Text.md", "note"),
      note("Alias.md", "note", { aliases: ["Memory sleep"] }),
      ...names.map((n) => note(`${n}.md`, "note")),
      note("Sleep memory old.md", "note", { replaced: true }),
    ];
    const rows = find("sleep memory", {
      listing: { ...listing, notes },
      hits: [hit("Text.md"), hit("Head.md", { matched: "heading" })],
    });
    expect(rows.slice(0, 7).map((r) => r.label)).toEqual([
      "Sleep memory",
      "Sleep memory games",
      "Why memory wants sleep",
      "Alias",
      "Head",
      "Text",
      "Sleep memory old",
    ]);
    expect(rows[6]).toMatchObject({ group: "Replaced", replaced: true });
  });

  it("puts what holds only some of the words after what holds them all", () => {
    const rows = find("soil water", {
      hits: [hit("Notes/Gardening.md", { all_words: false }), hit("Ideas/Spacing effect.md")],
    });
    expect(rows.slice(0, 2).map((r) => r.label)).toEqual(["Spacing effect", "Gardening"]);
  });

  it("reads a typing error only when nothing has the word as typed", () => {
    expect(shown(find("gardenign")[0].marked)).toBe("<Gardening>");
    expect(labels("spcing efect")[0]).toBe("Spacing effect");
    expect(labels("setings")[0]).toBe("Settings");
    const rows = find("gardenign", { hits: [hit("Sources/Make It Stick.md")] });
    expect(rows[0].label).toBe("Make It Stick");
    expect(rows.map((r) => r.label)).not.toContain("Gardening");
  });

  it("offers a board's note picker the user's own notes, a journal day by its written date", () => {
    const day = note("Journal/2026-12-25.md", "journal");
    const picked = noteItems({ ...listing, notes: [...listing.notes, day] });
    expect(picked.map((i) => i.name)).toEqual(["Spacing effect", "Make It Stick", "Gardening", "2026-12-25"]);
    const written = picked[3].title;
    expect(written).toBe(titleOf("2026-12-25", "journal"));
    expect(matchItem(written, picked[3])?.rank).toBeLessThan(1);
    expect(matchItem("2026-12", picked[3])?.rank).toBeLessThan(2);
  });

  it("shows the line of a match, and the source texts after the owner's own at their passage", () => {
    const rows = find("soil", {
      hits: [hit("Notes/Gardening.md", { section: "Beds" }), hit("log.md")],
      texts: [hit("Library/Make It Stick (text).md", { name: "Make It Stick (text)", block: "p4" })],
    });
    expect(rows.map((r) => r.key)).toEqual([
      "Notes/Gardening.md",
      "Library/Make It Stick (text).md",
      "create",
      "ask",
    ]);
    expect(rows[0]).toMatchObject({ why: "about soil", within: "Beds" });
    expect(rows[1].action).toEqual({ do: "passage", path: "Library/Make It Stick (text).md", anchor: "^p4" });
  });

  it("finds places and actions by plain words, first when typed by name", () => {
    expect(labels("undo")[0]).toBe("Undo last change");
    expect(labels("add source")).toContain("Add a source");
    expect(labels("import")[0]).toBe("Add a source");
    expect(labels("decisions")[0]).toBe("Decisions");
    expect(labels("gardening")[0]).toBe("Gardening");
  });

  it("narrows to one kind, by its chip or typed with a colon", () => {
    const filters = filtersOf(listing, []);
    expect(filters.map((f) => f.id)).toEqual(["idea", "source", "note", "topic", "board", "text"]);
    expect(readFilter("Idea: sleep", filters)).toEqual({ filter: "idea", q: "sleep" });
    expect(readFilter("source texts:", filters)).toEqual({ filter: "text", q: "" });
    expect(readFilter("Why: sleep", filters)).toEqual({ filter: null, q: "Why: sleep" });
    expect(labels("", { filter: "board" })).toEqual(["Memory map"]);
    expect(labels("memory", { filter: "board" })).toEqual(["Memory map", "Ask Engram: memory"]);
    expect(find("memory", { filter: "idea" })[0].action).toEqual({ do: "everything" });
  });

  it("shows an excerpt as words, without the marks of the Markdown", () => {
    expect(plain("…much. ## Connections - Source: [[Talk|the talk]] (**Timing**) #learning ^p3")).toBe(
      "…much. Connections Source: the talk (Timing) #learning",
    );
  });

  it("offers a new note only for a name nothing has, and the question last", () => {
    expect(labels("Spacing effect")).not.toContain('New note "Spacing effect"');
    expect(labels("Distributed practice")).not.toContain('New note "Distributed practice"');
    expect(labels("why forget").slice(-2)).toEqual(['New note "why forget"', "Ask Engram: why forget"]);
  });
});

describe("matching a name", () => {
  it("knows other forms of a word, in any order, and plain letters for accented ones", () => {
    expect(shown(fit("habit forming", "Forms of habits")?.marked)).toBe("<Forms> of <habits>");
    expect(fit("memories", "Memory")?.rank).toBe(2);
    expect(shown(fit("cafe", "The Café")?.marked)).toBe("The <Café>");
    expect(fit("ctice", "Practice")?.rank).toBe(3);
    expect(fit("dog", "Memory")).toBeNull();
  });

  it("takes one or two typing errors in words of four letters and more", () => {
    for (const typed of ["memroy", "memry", "mamory", "mmeory"])
      expect(fit(typed, "Memory", true), typed).not.toBeNull();
    expect(fit("memroy", "Memory")).toBeNull();
    expect(fit("dyo", "Day", true)).toBeNull();
    expect(fit("house", "Mouth", true)).toBeNull();
  });
});
