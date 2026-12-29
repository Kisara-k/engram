// @vitest-environment jsdom
import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, events, type Review, type ReviewIdea } from "../../core/api";
import { useStore } from "../../core/store";
import { ReviewView } from "./ReviewView";

const idea = (id: number, title: string, source: number, same_as: number | null = null): ReviewIdea => ({
  id,
  kind: "idea",
  section: "S",
  title,
  body: "Body.",
  examples: [],
  actions: [],
  evidence: [],
  source,
  same_as,
  quote: null,
  passage: null,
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
});

const review: Review = {
  id: 4,
  request_state: "needs_review",
  title: "Two talks",
  author: null,
  kind: "talk",
  instruction: "Add them.",
  sources: [
    { title: "Morning talk", kind: "talk", author: "Ada" },
    { title: "Evening talk", kind: "talk", author: null },
  ],
  sections: [
    { source: 0, title: "Morning talk", summary: "About mornings.", error: null },
    { source: 1, title: "Evening talk", summary: "About evenings.", error: null },
  ],
  ideas: [idea(1, "Rest helps", 0), idea(2, "Breaks restore", 1, 1)],
  questions: [],
  status: "open",
  report: null,
  notice: null,
  counts: { ideas: 2, high: 2, ticked: 2, links: 0 },
};

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function show(found: Review) {
  vi.spyOn(api, "reviewGet").mockResolvedValue(found);
  vi.spyOn(api, "requestGet").mockResolvedValue(null as never);
  vi.spyOn(events, "historyChanged").mockResolvedValue(() => {});
  useStore.setState({ place: { at: "review", id: found.id } });
  render(<ReviewView />);
}

describe("review of several sources", () => {
  it("says which source an idea is from and which idea it repeats", async () => {
    show(review);
    const repeat = within(await screen.findByRole("article", { name: "Breaks restore" }));
    expect(repeat.getByText("From Evening talk")).toBeTruthy();
    expect(
      repeat.getByText('Repeats "Rest helps" from Morning talk. Saving adds this source to that idea.'),
    ).toBeTruthy();
    expect(repeat.queryByRole("textbox", { name: "Topic" })).toBeNull();
    const first = within(screen.getByRole("article", { name: "Rest helps" }));
    expect(first.getByText("From Morning talk")).toBeTruthy();
    expect(first.queryByText(/Repeats/)).toBeNull();
    expect(screen.getByText("Talk, Ada")).toBeTruthy();
    expect(screen.getByText("About evenings.")).toBeTruthy();
  });

  it("looks as before for one source", async () => {
    show({ ...review, sources: [review.sources[0]], ideas: [review.ideas[0]] });
    await screen.findByRole("article", { name: "Rest helps" });
    expect(screen.queryByText(/^From /)).toBeNull();
    expect(screen.getByText("Summary of the source")).toBeTruthy();
  });

  it("links to every source note after saving", async () => {
    show({
      ...review,
      status: "applied",
      report: {
        source: "Sources/Morning.md",
        sources: ["Sources/Morning.md", "Sources/Evening.md"],
        new_notes: [],
        added_to: [],
        concepts_created: [],
        links: 0,
      },
    });
    const notes = within(await screen.findByRole("group", { name: "Source notes" }));
    expect(notes.getByRole("button", { name: "Morning" })).toBeTruthy();
    expect(notes.getByRole("button", { name: "Evening" })).toBeTruthy();
  });
});
