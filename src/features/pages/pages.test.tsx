// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type Disagreement, type PageContext } from "../../core/api";
import { useStore } from "../../core/store";
import { learnedParts } from "../history/text";
import { listedOnPage } from "../notes/ConnectionsPanel";
import { DisagreementsView } from "./DisagreementsView";
import { Replaced } from "./Replaced";
import { IdeaSections, QuestionSections } from "./sections";
import { ownWords, withOwnWords } from "./words";

vi.mock("../notes/editor", () => ({
  MarkdownInput: (props: { label: string; value: string; onChange: (text: string) => void }) => (
    <textarea aria-label={props.label} value={props.value} onChange={(e) => props.onChange(e.target.value)} />
  ),
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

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
    render(<IdeaSections page={page} content="" />);
    expect(screen.getByText("Supports")).toBeTruthy();
    expect(screen.getByText("Contradicts")).toBeTruthy();
    expect(screen.getByText("Unlike this.")).toBeTruthy();
    expect(screen.getByRole("img", { name: "strong" })).toBeTruthy();
  });

  it("asks about an open question only", () => {
    render(<QuestionSections page={page} answered={false} />);
    expect(screen.getByRole("button", { name: "Ask Engram" })).toBeTruthy();
  });

  it("gives accounts in the frozen words", () => {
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
      ties: [
        { item: item("Tied"), relation: "supports" },
        { item: item("Book"), relation: "source" },
      ],
      sources: [item("Book")],
      ideas: [item("Kept")],
      related: [],
    } as unknown as PageContext;
    expect([...listedOnPage(page, "idea")]).toEqual(["Ideas/Tied.md", "Ideas/Book.md"]);
    expect([...listedOnPage(page, "note")]).toEqual(["Ideas/Tied.md"]);
    expect([...listedOnPage(page, "source")]).toEqual(["Ideas/Kept.md"]);
  });
});

describe("why two are connected", () => {
  it("shows the reason in place of the sentence and changes it where it is written", async () => {
    vi.spyOn(api, "entries").mockResolvedValue([]);
    const change = vi.spyOn(api, "tieReason").mockResolvedValue();
    const tied = {
      ...page,
      ties: [
        { ...page.ties[0], reason: "Same cause." },
        { ...page.ties[1], reason: "The figures differ.", both_hold: "before and after 1990" },
      ],
    };
    render(<IdeaSections page={tied} content="" />);
    expect(screen.queryByText("Unlike this.")).toBeNull();
    expect(screen.getByText("Both hold: before and after 1990")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "The figures differ." }));
    const field = screen.getByRole("textbox", { name: "Why this is connected with C" });
    fireEvent.change(field, { target: { value: " Other figures. " } });
    fireEvent.blur(field);
    // C points here, so the line and its reason are in C.
    await waitFor(() =>
      expect(change).toHaveBeenCalledWith("Ideas/C.md", "Ideas/A.md", "contradicts", "Other figures."),
    );
    fireEvent.click(screen.getByRole("button", { name: "Same cause." }));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Why this is connected with B" }), {
      key: "Escape",
    });
    expect(screen.getByRole("button", { name: "Same cause." })).toBeTruthy();
    expect(change).toHaveBeenCalledTimes(1);
  });

  it("offers suggestions with their relation, connects with the reason and remembers a no", async () => {
    vi.spyOn(api, "entries").mockResolvedValue([]);
    const one = { strength: "weak" as const, reason: "R." };
    vi.spyOn(api, "suggestConnections").mockResolvedValue({
      found: [
        { ...one, item: item("D"), relation: "example_of", incoming: true },
        { ...one, item: item("E"), relation: "supports", incoming: false },
        { ...one, item: item("B"), relation: "supports", incoming: false },
      ],
      said: "Found by shared words only.",
    });
    const add = vi.spyOn(api, "tieAdd").mockResolvedValue();
    const decline = vi.spyOn(api, "suggestionDecline").mockResolvedValue();
    render(<IdeaSections page={page} content="" />);
    fireEvent.click(screen.getByRole("button", { name: "Suggest connections" }));
    await screen.findByText("Found by shared words only.");
    // B is connected already.
    expect(screen.queryByRole("button", { name: "Do not suggest B here again" })).toBeNull();
    fireEvent.click(screen.getAllByRole("button", { name: "Connect" })[0]);
    await waitFor(() =>
      expect(add).toHaveBeenCalledWith("Ideas/D.md", "Ideas/A.md", "example_of", "weak", "R."),
    );
    fireEvent.click(screen.getByRole("button", { name: "Do not suggest E here again" }));
    await waitFor(() => expect(screen.queryByRole("list", { name: "Suggested connections" })).toBeNull());
    expect(decline).toHaveBeenCalledWith("Ideas/A.md", "Ideas/E.md", true);
  });
});

describe("in my words", () => {
  const note = "---\ntype: idea\n# a comment\n---\nText.\n\n## Examples\n- One\n";
  it("finds, adds before the other sections, changes and removes the part", () => {
    expect(ownWords(note)).toBeNull();
    const added = withOwnWords(note, "So.\n# Not a heading");
    expect(added).toBe(note.replace("## Ex", "## In my words\n\nSo.\n\\# Not a heading\n\n## Ex"));
    expect(ownWords(added)).toBe("So.\n\\# Not a heading");
    expect(withOwnWords(added, "Else.")).toContain("## In my words\n\nElse.\n\n## Examples");
    expect(withOwnWords(added, "  ")).toBe(note);
    expect(withOwnWords("Text.", "So.")).toBe("Text.\n\n## In my words\n\nSo.\n");
    expect(withOwnWords("Text.\r\n", "So.")).toBe("Text.\r\n\r\n## In my words\r\n\r\nSo.\r\n");
  });

  it("is a quiet offer until said, and is written when the page is left", async () => {
    vi.spyOn(api, "entries").mockResolvedValue([]);
    vi.spyOn(api, "read").mockResolvedValue({ content: note, hash: "1" } as never);
    const save = vi.spyOn(api, "save").mockResolvedValue({ content: "", hash: "2" } as never);
    render(<IdeaSections page={page} content={note} />);
    fireEvent.click(screen.getByRole("button", { name: "Say it in your own words" }));
    fireEvent.change(screen.getByRole("textbox", { name: "In my words" }), { target: { value: "Mine." } });
    await useStore.getState().flushAll();
    expect(save).toHaveBeenCalledWith("Ideas/A.md", withOwnWords(note, "Mine."), "1");
    expect(save).toHaveBeenCalledTimes(1);
  });
});

describe("disagreements", () => {
  const claim = (name: string) => ({
    item: item(name),
    text: `${name} is so.`,
    sources: [
      {
        ...item("Book"),
        kind: "source" as const,
        passages: [{ path: "Library/B.md", anchor: "^p1", label: "p. 4", text: `Said of ${name}.` }],
      },
    ],
    superseded: null,
    replaceable: true,
  });
  const pair = (one: string, other: string): Disagreement => ({
    one: claim(one),
    other: claim(other),
    reason: null,
    both_hold: null,
  });

  it("puts both claims with their passages side by side and settles them", async () => {
    vi.spyOn(api, "disagreements").mockResolvedValue([
      { ...pair("X", "Y"), both_hold: "now and then" },
      pair("P", "Q"),
      pair("A", "B"),
    ]);
    const settle = vi.spyOn(api, "disagreementSettle").mockResolvedValue(7);
    render(<DisagreementsView path="Ideas/B.md" />);
    await screen.findByText("Said of A.");
    // The pair of the idea it was opened from is first, settled ones are last.
    expect(screen.getAllByRole("region").map((r) => r.getAttribute("aria-label"))).toEqual([
      "Disagreements",
      "A and B",
      "P and Q",
      "X and Y",
    ]);
    expect(screen.getByText("Both hold: now and then")).toBeTruthy();
    fireEvent.click(screen.getAllByRole("button", { name: "This one replaces the other" })[1]);
    await waitFor(() =>
      expect(settle).toHaveBeenCalledWith("Ideas/A.md", "Ideas/B.md", {
        outcome: "replaced",
        newer: "Ideas/B.md",
      }),
    );
    fireEvent.click(await screen.findByRole("button", { name: "Open it again" }));
    await waitFor(() =>
      expect(settle).toHaveBeenLastCalledWith("Ideas/X.md", "Ideas/Y.md", { outcome: "open" }),
    );
  });

  it("says on the page what replaced an idea and what it replaced", async () => {
    const again = vi.spyOn(api, "ideaSupersede").mockResolvedValue(8);
    render(
      <Replaced
        page={{
          ...page,
          superseded: { ...item("New"), on: "2026-12-29" },
          replaces: [{ ...item("Old"), on: null }],
        }}
      />,
    );
    expect(screen.getByRole("note").textContent).toMatch(/^Replaced on .*2026.* byNew/);
    expect(screen.getByText("Old")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "It still stands" }));
    await waitFor(() => expect(again).toHaveBeenCalledWith("Ideas/A.md", null));
  });
});
