import { describe, expect, it } from "vitest";
import type { Listing, NoteMeta } from "../core/api";
import { titleOf } from "../core/text";
import { findRows, matchItem, noteItems, plain } from "./find";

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
    note("Sources/text/Make It Stick.md", "source-text", { item: false }),
    note("log.md", "note", { item: false }),
    note("Notes/Gardening.md", "note", { mtime: 5 }),
  ],
  folders: [],
  tags: [{ tag: "learning/memory", count: 3 }],
  files: [
    { path: "Boards/Memory map.canvas", name: "Memory map", folder: "Boards", kind: "canvas", mtime: 2 },
  ],
};

const labels = (q: string, recent: string[] = []) => findRows(q, listing, recent, []).map((r) => r.label);

describe("find or ask", () => {
  it("lists what was opened last, else what changed last, and always offers the question", () => {
    expect(labels("", ["Sources/Make It Stick.md", "Gone.md"])).toEqual(["Make It Stick", "Ask Engram"]);
    expect(labels("")).toEqual(["Gardening", "Memory map", "Spacing effect", "Make It Stick", "Ask Engram"]);
  });

  it("finds an item by alias, a topic by name and a board, grouped by kind", () => {
    const byAlias = findRows("distributed", listing, [], []);
    expect(byAlias[0]).toMatchObject({ group: "Ideas", hint: "also Distributed practice" });
    const memory = findRows("memory", listing, [], []);
    expect(memory.map((r) => r.group)).toEqual(["Topics", "Boards", "", "", ""]);
    expect(memory[0].action).toEqual({ do: "topic", topic: "learning/memory" });
  });

  it("offers a board's note picker the user's own notes, a journal day by its written date", () => {
    const day = note("Journal/2026-12-25.md", "journal");
    const picked = noteItems({ ...listing, notes: [...listing.notes, day] });
    expect(picked.map((i) => i.name)).toEqual(["Spacing effect", "Make It Stick", "Gardening", "2026-12-25"]);
    const shown = picked[3].title;
    expect(shown).toBe(titleOf("2026-12-25", "journal"));
    expect(matchItem(shown, picked[3])).toEqual({ rank: 0 });
    expect(matchItem("2026-12", picked[3])).toEqual({ rank: 1 });
  });

  it("puts text matches under their kind, without repeats or what only serves another item", () => {
    const hit = (path: string) => ({ path, name: "n", kind: "note", snippet: "about soil" });
    const rows = findRows(
      "soil",
      listing,
      [],
      [hit("Notes/Gardening.md"), hit("log.md"), hit("Sources/text/Make It Stick.md")],
    );
    expect(rows.map((r) => r.key)).toEqual(["Notes/Gardening.md", "scope", "create", "ask"]);
    expect(rows[0].snippet).toBe("about soil");
  });

  it("shows an excerpt as words, without the marks of the Markdown", () => {
    expect(plain("…much. ## Connections - Source: [[Talk|the talk]] (**Timing**) #learning")).toBe(
      "…much. Connections Source: the talk (Timing) #learning",
    );
  });

  it("offers a new note only for a name nothing has, and the question last", () => {
    expect(labels("Spacing effect")).not.toContain('New note "Spacing effect"');
    expect(labels("Distributed practice")).not.toContain('New note "Distributed practice"');
    expect(labels("why forget").slice(-2)).toEqual(['New note "why forget"', "Ask Engram: why forget"]);
  });
});
