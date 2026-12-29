import { describe, expect, it } from "vitest";
import type { ReviewIdea } from "../../core/api";
import { ordered, pickedCount, placeFrom, placeValue, reportText } from "./text";

const idea = (id: number, patch: Partial<ReviewIdea>): ReviewIdea => ({
  id,
  kind: "idea",
  section: "S",
  title: "T",
  body: "B",
  examples: [],
  actions: [],
  evidence: [],
  quote: null,
  passage: null,
  source: 0,
  same_as: null,
  topic: "",
  topic_reason: "",
  tags: [],
  concepts: [],
  importance: "high",
  rank: id,
  reason: "",
  doubt: null,
  place: { kind: "new" },
  links: [],
  ticked: true,
  candidates: [],
  ...patch,
});

describe("review text", () => {
  it("counts what would be saved and keeps high ideas first", () => {
    const ideas = [
      idea(1, { importance: "low", ticked: false }),
      idea(2, {}),
      idea(3, { place: { kind: "covered", note: "A.md" } }),
    ];
    expect(pickedCount(ideas)).toBe(2);
    expect(ordered(ideas).map((i) => i.id)).toEqual([2, 3, 1]);
  });

  it("reads a place back from its choice", () => {
    for (const place of [{ kind: "new" }, { kind: "add_to", note: "Ideas/a:b.md" }] as const)
      expect(placeFrom(placeValue(place))).toEqual(place);
  });

  it("says what was saved", () => {
    const report = {
      source: "Sources/S.md",
      sources: ["Sources/S.md"],
      new_notes: ["a"],
      added_to: [],
      concepts_created: [],
      links: 2,
    };
    expect(reportText(report)).toBe("Saved the source note, 1 new note, 2 links.");
    expect(reportText({ ...report, sources: ["Sources/S.md", "Sources/T.md"] })).toBe(
      "Saved 2 source notes, 1 new note, 2 links.",
    );
  });
});
