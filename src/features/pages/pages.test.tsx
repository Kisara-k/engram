// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { PageContext } from "../../core/api";
import { learnedParts } from "../history/text";
import { listedOnPage } from "../notes/ConnectionsPanel";
import { connectionLine } from "./connect";
import { IdeaSections, QuestionSections } from "./sections";

afterEach(cleanup);

const item = (name: string) => ({ path: `Ideas/${name}.md`, name, kind: "idea" as const });
const page: PageContext = {
  item: item("A"),
  folder: "Ideas",
  ties: [
    {
      item: item("B"),
      relation: "supports",
      strength: "strong",
      direction: "out",
      context: "- Supports: [[B]]",
    },
    {
      item: item("C"),
      relation: "contradicts",
      strength: "weak",
      direction: "in",
      context: "Unlike [[A|this]].",
    },
  ],
  sources: [],
  texts: [],
  ideas: [],
  related: [],
  used: [],
  boards: [],
};

describe("pages", () => {
  it("groups connections by relation and marks incoming ones with their sentence", () => {
    render(<IdeaSections page={page} />);
    expect(screen.getByText("Supports")).toBeTruthy();
    expect(screen.getByText("Contradicts")).toBeTruthy();
    expect(screen.getByText("Unlike this.")).toBeTruthy();
    expect(screen.getByRole("img", { name: "strong" })).toBeTruthy();
  });

  it("asks about an open question only", () => {
    render(<QuestionSections page={page} answered={false} />);
    expect(screen.getByRole("button", { name: "Ask Engram" })).toBeTruthy();
  });

  it("writes connections and accounts in the frozen words", () => {
    expect(connectionLine("Example of", "B", "medium")).toBe("- Example of: [[B]] (medium)");
    expect(
      learnedParts({
        request: 1,
        title: "t",
        when: 0,
        who: "user",
        source: null,
        sources: 0,
        new_ideas: 5,
        added_to: [item("B"), item("C")],
        concepts: 0,
        connections: 1,
      }),
    ).toBe("5 new ideas, 2 added to existing notes, 1 connection");
  });
});

describe("connections panel", () => {
  it("leaves to the page what the page lists", () => {
    const page = {
      ties: [{ item: item("Tied") }],
      sources: [item("Book")],
      ideas: [item("Kept")],
      related: [],
    } as unknown as PageContext;
    expect([...listedOnPage(page, "idea")]).toEqual(["Ideas/Tied.md", "Ideas/Book.md"]);
    expect([...listedOnPage(page, "source")]).toEqual(["Ideas/Kept.md"]);
    expect(listedOnPage(page, "note").size).toBe(0);
  });
});
