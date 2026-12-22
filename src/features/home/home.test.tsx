// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type Home } from "../../core/api";
import { useStore } from "../../core/store";
import { HomeView } from "./HomeView";

const home: Home = {
  waiting: [{ request: 1, title: "Read the talk", what: "review", review: 4 }],
  learned: [],
  revisit: [],
  open_questions: [],
  counts: { source: 0, idea: 0, concept: 0, question: 0, journal: 0, note: 0, board: 0 },
};

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("home", () => {
  it("shows only what has something, and opens the review that waits", async () => {
    vi.spyOn(api, "knowledgeHome").mockResolvedValue(home);
    const openReview = vi.fn(async () => {});
    useStore.setState({ openReview });
    render(<HomeView />);
    fireEvent.click(await screen.findByRole("button", { name: "Review" }));
    expect(openReview).toHaveBeenCalledWith(4);
    expect(screen.queryByText("Learned lately")).toBeNull();
    expect(screen.queryByText("Open questions")).toBeNull();
    expect(screen.getByRole("button", { name: "Add a source" })).toBeTruthy();
    expect(screen.getByRole("textbox", { name: "Jot something down" })).toBeTruthy();
  });
});
