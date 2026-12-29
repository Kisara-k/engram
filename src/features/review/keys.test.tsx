// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, events, type Review, type ReviewIdea } from "../../core/api";
import { useStore } from "../../core/store";
import { ReviewView } from "./ReviewView";

const drawn = vi.hoisted(() => ({ count: 0 }));
// Each closed row draws one Markdown text, not memoised here, so this counts the rows drawn.
vi.mock("../../design/Markdown", () => ({
  Markdown: (props: { text: string }) => {
    drawn.count += 1;
    return <p>{props.text}</p>;
  },
}));

const idea = (id: number, more: Partial<ReviewIdea> = {}): ReviewIdea => ({
  id,
  kind: "idea",
  section: "S",
  title: `Idea ${id}`,
  body: `Body ${id}.`,
  examples: [],
  actions: [],
  evidence: [],
  source: 0,
  same_as: null,
  quote: "Words of the source.",
  passage: 1,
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
  ticked: false,
  candidates: [],
  ...more,
});

const review = (ideas: ReviewIdea[]): Review => ({
  id: 4,
  request_state: "needs_review",
  title: "A talk",
  author: null,
  kind: "talk",
  instruction: "Add it.",
  sources: [{ title: "A talk", kind: "talk", author: null }],
  sections: [],
  ideas,
  questions: [],
  status: "open",
  report: null,
  notice: null,
  counts: { ideas: ideas.length, high: 0, ticked: 0, links: 0 },
});

const update = () => vi.mocked(api.reviewUpdate);
const row = (id: number) => screen.getByRole("article", { name: `Idea ${id}` });
const press = (key: string, more: object = {}) =>
  fireEvent.keyDown(document.activeElement ?? document.body, { key, ...more });
const keeps = (id: number) => (within(row(id)).getByRole("checkbox") as HTMLInputElement).checked;

async function show(ideas: ReviewIdea[]) {
  const found = review(ideas);
  vi.spyOn(api, "reviewGet").mockResolvedValue(found);
  vi.spyOn(api, "reviewUpdate").mockResolvedValue(found);
  render(<ReviewView />);
  await screen.findAllByRole("article");
  // The keys are listened for once the effects of that drawing have run.
  await act(async () => {});
}

beforeEach(() => {
  vi.spyOn(api, "requestGet").mockResolvedValue(null as never);
  vi.spyOn(events, "historyChanged").mockResolvedValue(() => {});
  useStore.setState({ place: { at: "review", id: 4 } });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("the keys of a review", () => {
  it("moves, ticks, sets the importance and takes back", async () => {
    await show([idea(1), idea(2), idea(3)]);
    press("j");
    expect(document.activeElement).toBe(row(1));
    press("ArrowDown");
    expect(document.activeElement).toBe(row(2));
    press(" ");
    expect(keeps(2)).toBe(true);
    press("l");
    press("l");
    expect(
      within(row(2))
        .getByRole("button", { name: /Low importance/ })
        .getAttribute("aria-pressed"),
    ).toBe("true");
    // It stays where it is although it is of low importance now.
    expect(screen.getAllByRole("article").map((r) => r.getAttribute("aria-label"))).toEqual([
      "Idea 1",
      "Idea 2",
      "Idea 3",
    ]);
    press("k");
    expect(document.activeElement).toBe(row(1));
    press("z", { ctrlKey: true });
    expect(document.activeElement).toBe(row(2));
    press("z", { ctrlKey: true });
    expect(keeps(2)).toBe(false);
    press("z", { ctrlKey: true });
    await waitFor(() => expect(update()).toHaveBeenCalledTimes(4));
    expect(update().mock.calls.map(([, patch]) => patch.ideas)).toEqual([
      [{ id: 2, ticked: true }],
      [{ id: 2, importance: "low" }],
      [{ id: 2, importance: "high" }],
      [{ id: 2, ticked: false }],
    ]);
  });

  it("leaves what is typed alone, and Escape goes back to the idea", async () => {
    await show([idea(1), idea(2)]);
    press("j");
    press("e");
    const title = screen.getByRole("textbox", { name: "Idea title" });
    expect(document.activeElement).toBe(title);
    for (const key of ["j", "l", " ", "e"]) expect(press(key)).toBe(true);
    press("z", { ctrlKey: true });
    fireEvent.change(title, { target: { value: "Better" } });
    expect(update()).not.toHaveBeenCalled();
    press("Escape");
    await waitFor(() => expect(update()).toHaveBeenCalledWith(4, { ideas: [{ id: 1, title: "Better" }] }));
    expect(document.activeElement).toBe(screen.getByRole("article", { name: "Better" }));
    press("e");
    expect(screen.queryByRole("textbox", { name: "Idea title" })).toBeNull();
  });

  it("opens the passage, gives the focus back, and saves", async () => {
    vi.spyOn(api, "reviewPassage").mockResolvedValue({
      source: "A talk",
      section: "S",
      page: 3,
      found: true,
      paragraphs: [{ n: 1, text: "Words of the source.", here: true }],
    });
    const apply = vi.spyOn(api, "reviewApply").mockResolvedValue({ ...review([]), status: "discarded" });
    await show([idea(1, { ticked: true }), idea(2)]);
    press("j");
    press("Enter");
    const panel = await screen.findByRole("complementary", { name: "Passage" });
    expect(await within(panel).findByText("S, p. 3")).toBeTruthy();
    press("j");
    expect(panel.contains(document.activeElement)).toBe(true);
    press("Escape");
    expect(document.activeElement).toBe(row(1));
    press("Enter", { ctrlKey: true });
    await waitFor(() => expect(apply).toHaveBeenCalledWith(4));
  });
});

describe("what needs a look", () => {
  it("comes first with its reason, and the rest stays below", async () => {
    await show([
      idea(1),
      idea(2, { passage: null }),
      idea(3, {
        importance: "low",
        reason: "It adds a case.",
        place: { kind: "add_to", note: "Ideas/Rest.md" },
      }),
      idea(4, { doubt: "The source only hints at it." }),
      idea(5, { topic: "sleep", topic_reason: "Nothing on sleep yet." }),
    ]);
    const group = within(screen.getByRole("region", { name: "Needs a look" }));
    expect(group.getAllByRole("article")).toHaveLength(3);
    expect(group.getByText(/not found word for word/)).toBeTruthy();
    expect(group.getByText("Added to Rest. It adds a case.")).toBeTruthy();
    expect(group.getByText("The source only hints at it.")).toBeTruthy();
    const rest = within(screen.getByRole("region", { name: "High importance" }));
    // A new topic alone is no reason to look twice; the idea still says why it opens one.
    expect(rest.getAllByRole("article")).toHaveLength(2);
    expect(rest.getByText("Nothing on sleep yet.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "By importance" }));
    expect(screen.queryByRole("region", { name: "Needs a look" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Tick all high" }));
    expect([1, 2, 3, 4, 5].map(keeps)).toEqual([true, true, false, true, true]);
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect([1, 2, 3, 4, 5].some(keeps)).toBe(false);
  });

  it("shows what a note gains, after the changes made so far are saved", async () => {
    const gain = vi.spyOn(api, "reviewGain").mockResolvedValue({
      note: "Ideas/Rest.md",
      parts: [
        { added: false, text: "Rest helps.", gap: false },
        { added: true, text: "- Source: [[Talk#^p1|passage]]", gap: true },
      ],
      topics: ["sleep"],
      raised: false,
    });
    await show([idea(1, { place: { kind: "add_to", note: "Ideas/Rest.md" } })]);
    fireEvent.click(screen.getByRole("button", { name: "Show what Rest gains" }));
    const added = (await screen.findByText("- Source: passage")).closest("ins");
    expect(added).toBeTruthy();
    expect(screen.getByText("Rest helps.").closest("ins")).toBeNull();
    expect(screen.getByText("It is also filed under sleep.")).toBeTruthy();
    const words = screen.getByRole("textbox", { name: "In my words" });
    fireEvent.change(words, { target: { value: "Pause more" } });
    expect(gain).toHaveBeenCalledTimes(1);
    fireEvent.blur(words);
    await waitFor(() => expect(gain).toHaveBeenCalledTimes(2));
    expect(update()).toHaveBeenCalledWith(4, { ideas: [{ id: 1, words: "Pause more" }] });
    expect(update().mock.invocationCallOrder[0]).toBeLessThan(gain.mock.invocationCallOrder[1]);
  });
});

describe("a long review", () => {
  it("draws no row while typing and one row for one change", async () => {
    await show(Array.from({ length: 100 }, (_, i) => idea(i + 1)));
    drawn.count = 0;
    const words = within(row(50)).getByRole("textbox", { name: "In my words" });
    fireEvent.change(words, { target: { value: "So" } });
    fireEvent.change(words, { target: { value: "So it is" } });
    expect(drawn.count).toBe(0);
    fireEvent.blur(words);
    expect(drawn.count).toBe(1);
    act(() => row(50).focus());
    press("j");
    expect(drawn.count).toBe(1);
    press(" ");
    await waitFor(() => expect(update()).toHaveBeenCalledTimes(2));
    expect(drawn.count).toBe(2);
  });
});
