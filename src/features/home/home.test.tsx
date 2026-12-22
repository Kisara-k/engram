// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, events, type Home } from "../../core/api";
import { useStore } from "../../core/store";
import { HomeView } from "./HomeView";

const home: Home = {
  waiting: [{ request: 1, title: "Why breaks help", what: "review", review: 4, ideas: 3 }],
  learned: [],
  revisit: [],
  open_questions: [],
  counts: { source: 0, idea: 0, concept: 0, question: 0, journal: 0, note: 0, board: 0 },
};

afterEach(() => {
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
});
