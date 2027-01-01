// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type Entry, events, type Home } from "../../core/api";
import { keepReadingPlace, readingPlace } from "../../core/reading";
import { useStore } from "../../core/store";
import { readingTitle } from "./ContinueReading";
import { HomeView } from "./HomeView";
import { currentToasts } from "../../theme-kit/ui/toast";

const home: Home = {
  waiting: [{ request: 1, title: "Why breaks help", what: "review", review: 4, ideas: 3 }],
  trying: [],
  ask: null,
  learned: [],
  revisit: [],
  open_questions: [],
  counts: { source: 0, idea: 0, concept: 0, question: 0, journal: 0, note: 0, board: 0 },
};

afterEach(() => {
  localStorage.clear();
  cleanup();
  vi.restoreAllMocks();
});

/** There is no app behind the page: the events are kept here and raised by hand. */
function listening() {
  const heard: (() => void)[] = [];
  const keep = async (fn: () => void) => {
    heard.push(fn);
    return () => {};
  };
  vi.spyOn(events, "requestsChanged").mockImplementation(keep);
  vi.spyOn(events, "historyChanged").mockImplementation(keep);
  return () => heard.forEach((fn) => fn());
}

describe("home", () => {
  it("shows only what has something, and opens the review that waits", async () => {
    listening();
    vi.spyOn(api, "knowledgeHome").mockResolvedValue(home);
    const openReview = vi.fn(async () => {});
    useStore.setState({ openReview });
    render(<HomeView />);
    fireEvent.click(await screen.findByRole("button", { name: "Review" }));
    expect(openReview).toHaveBeenCalledWith(4);
    expect(screen.queryByText("Learned lately")).toBeNull();
    expect(screen.queryByText("Open questions")).toBeNull();
    // A waiting review is what Home is for: no empty block competes with it.
    expect(screen.queryByRole("button", { name: "Add a source" })).toBeNull();
    expect(screen.getByText("Why breaks help")).toBeTruthy();
    expect(screen.getByText("3 ideas to review")).toBeTruthy();
    expect(screen.getByRole("textbox", { name: "Jot something down" })).toBeTruthy();
  });

  it("shows a review that becomes ready while it is open", async () => {
    const raise = listening();
    const load = vi.spyOn(api, "knowledgeHome").mockResolvedValue({ ...home, waiting: [] });
    render(<HomeView />);
    await screen.findByRole("button", { name: "Add a source" });
    load.mockResolvedValue(home);
    raise();
    expect(await screen.findByRole("button", { name: "Review" })).toBeTruthy();
  });

  const step = (text: string, state: Entry["state"] = "planned"): Entry => ({
    path: "Ideas/Naps.md",
    line: 9,
    written: `- ${text}`,
    text,
    state,
    origin: null,
    kind: null,
    passage: null,
    idea: { path: "Ideas/Naps.md", name: "Naps", kind: "idea" },
    sources: [],
    topics: [],
    reasons: [],
  });
  const bare: Home = { ...home, waiting: [] };

  it("asks about one step a visit and keeps what came of it", async () => {
    const raise = listening();
    const steps = [step("Walk"), step("Nap"), step("Read")];
    const load = vi.spyOn(api, "knowledgeHome").mockResolvedValue({ ...bare, trying: steps, ask: steps[1] });
    const asked = vi.spyOn(api, "stepAsked").mockResolvedValue();
    const keep = vi.spyOn(api, "stepOutcome").mockResolvedValue();
    render(<HomeView />);
    await screen.findByRole("group", { name: "Did it work? Nap" });
    expect(asked).toHaveBeenCalledExactlyOnceWith(steps[1], false);
    // The core offers another one meanwhile: this visit asks about the first only.
    load.mockResolvedValue({ ...bare, trying: steps, ask: steps[2] });
    raise();
    fireEvent.change(screen.getByRole("textbox", { name: "What happened" }), { target: { value: "Rested" } });
    fireEvent.click(screen.getByRole("button", { name: "Worked" }));
    await waitFor(() => expect(screen.queryByText("Did it work?")).toBeNull());
    expect(keep).toHaveBeenCalledWith(steps[1], true, "Rested");
    expect(asked).toHaveBeenCalledTimes(1);
  });

  it("marks a step done, and takes that back", async () => {
    listening();
    vi.spyOn(api, "knowledgeHome").mockResolvedValue({ ...bare, trying: [step("Walk")] });
    const set = vi.spyOn(api, "stepSet").mockResolvedValue("- Walk (done)");
    render(<HomeView />);
    fireEvent.click(await screen.findByRole("button", { name: "Done: Walk" }));
    await waitFor(() => expect(currentToasts().at(-1)?.text).toBe("Marked done"));
    currentToasts().at(-1)?.undo?.();
    await waitFor(() => expect(set).toHaveBeenCalledTimes(2));
    expect(set.mock.calls[1]).toMatchObject([{ written: "- Walk (done)" }, { state: "planned" }]);
  });

  it("drops the step it asks about, and takes that back", async () => {
    listening();
    vi.spyOn(api, "knowledgeHome").mockResolvedValue({ ...bare, trying: [step("Nap")], ask: step("Nap") });
    vi.spyOn(api, "stepAsked").mockResolvedValue();
    const set = vi.spyOn(api, "stepSet").mockResolvedValue("- Nap (dropped)");
    render(<HomeView />);
    fireEvent.click(await screen.findByRole("button", { name: "Drop" }));
    await waitFor(() => expect(currentToasts().at(-1)?.text).toBe("Step dropped"));
    await currentToasts().at(-1)!.undo!();
    expect(set.mock.calls[1]).toMatchObject([{ written: "- Nap (dropped)" }, { state: "planned" }]);
    expect(currentToasts().at(-1)?.text).toBe("Undone");
  });

  it("goes on reading where the reader stopped, and forgets a place on request", async () => {
    listening();
    vi.spyOn(api, "knowledgeHome").mockResolvedValue(bare);
    const path = "Library/Deep Work (text).md";
    const note = { path, name: "Deep Work (text)", kind: "source-text" };
    const listing = { ...useStore.getState().listing, notes: [note] as never };
    const open = vi.fn(async () => {});
    useStore.setState({ listing, open });
    keepReadingPlace({ path, block: "p12", part: 0.42, at: 1 });
    keepReadingPlace({ path: "Library/Gone (text).md", block: "p1", part: 0.1, at: 2 });
    render(<HomeView />);
    fireEvent.click(await screen.findByRole("button", { name: /^Deep Work ?42% read$/ }));
    expect(open).toHaveBeenCalledWith(path, { anchor: "^p12" });
    expect(screen.queryByRole("button", { name: "Add a source" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Take Deep Work off this list" }));
    expect(screen.queryByText("Continue reading")).toBeNull();
    expect(readingPlace(path)).toBeNull();
    expect(readingTitle("Library/Deep Work/03 Drain the shallows.md", "03 Drain the shallows")).toBe(
      "Deep Work: Drain the shallows",
    );
  });

  it("says why an idea is offered, and hears that fewer such are wanted", async () => {
    listening();
    const idea = {
      ...{ path: "Ideas/A.md", name: "A", kind: "idea", importance: null, source: null },
      ...{ topics: [], connections: 0, why: "recent" as const, reason: 'Supports "B", added yesterday' },
    };
    const load = vi.spyOn(api, "knowledgeHome").mockResolvedValue({ ...bare, revisit: [idea] });
    const answer = vi.spyOn(api, "revisitAnswer").mockResolvedValue();
    render(<HomeView />);
    await screen.findByText('Supports "B", added yesterday');
    load.mockResolvedValue(bare);
    fireEvent.click(screen.getByRole("button", { name: "Less like this: A" }));
    await waitFor(() => expect(screen.queryByText("Worth revisiting")).toBeNull());
    expect(answer).toHaveBeenCalledWith("Ideas/A.md", "recent");
  });

  it("shows three of a long list until more are asked for", async () => {
    listening();
    const open_questions = ["One", "Two", "Three", "Four"].map((name) => ({
      ...{ path: `Questions/${name}.md`, name, kind: "question" },
    }));
    vi.spyOn(api, "knowledgeHome").mockResolvedValue({ ...bare, open_questions });
    render(<HomeView />);
    await screen.findByText("Three");
    expect(screen.queryByText("Four")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show more" }));
    expect(screen.getByText("Four")).toBeTruthy();
  });
});
