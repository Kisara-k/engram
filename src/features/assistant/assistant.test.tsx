// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type AssistantRequest, events, type Exchange } from "../../core/api";
import { useStore } from "../../core/store";
import { AssistantView } from "./AssistantView";
import { typeReply, useAssistant } from "./state";

const exchange: Exchange = {
  text: "What keeps memory?",
  user_words: "What keeps memory?",
  origin: "user",
  answer: "Sleep keeps it [[Sleep]].\n\n> [!info] Not from your notes\n> Naps help too.",
  notice: null,
  searched: { terms: ["memory"], found: 4, read: 1 },
  notes_used: ["Ideas/Sleep.md"],
  replaced: {},
  summary: null,
  saved_as: null,
};

const request: AssistantRequest = {
  ...exchange,
  id: 7,
  turns: [],
  files: [],
  options: { review: "auto", preset: null },
  state: "done",
  progress: [],
  steps_done: 0,
  history_ids: [],
  changes: 0,
  undone: 0,
  question: null,
  review_ref: null,
  error: null,
  created: "2026-12-29T10:00:00.000Z",
  updated: "2026-12-29T10:00:00.000Z",
};

let write: (e: { id: number; text: string }) => void = () => {};

const shown = (...requests: AssistantRequest[]) => {
  vi.spyOn(api, "requestsList").mockResolvedValue(requests);
  render(<AssistantView />);
};

beforeEach(() => {
  const quiet = async () => () => {};
  vi.spyOn(events, "requestsChanged").mockImplementation(quiet);
  vi.spyOn(events, "historyChanged").mockImplementation(quiet);
  vi.spyOn(events, "requestWriting").mockImplementation(async (fn) => {
    write = fn;
    return () => {};
  });
  vi.spyOn(api, "modelsUi").mockResolvedValue({ tasks: {} });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  useAssistant.setState({ requests: null, writing: {}, replies: {}, draft: "" });
});

describe("a conversation with the Assistant", () => {
  it("shows what an answer rests on, and marks what is not from the notes", async () => {
    const openTarget = vi.fn(async () => {});
    useStore.setState({ openTarget });
    shown({
      ...request,
      notice: "Only weak matches were found in your notes.",
      replaced: { "Ideas/Sleep.md": "Ideas/Rest.md" },
    });
    fireEvent.click(await screen.findByRole("link", { name: "Sleep" }));
    expect(openTarget).toHaveBeenCalledWith("Sleep", "Questions/answer.md");
    expect(screen.getByText("Not from your notes")).toBeTruthy();
    expect(screen.getByText("Only weak matches were found in your notes.")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Sleep, replaced by Rest" })).toBeTruthy();
    expect(screen.getByText('Searched for "memory".')).toBeTruthy();
  });

  it("sends a reply to the same request and keeps the earlier exchange in its card", async () => {
    const follow = vi.spyOn(api, "requestFollowUp").mockResolvedValue(request);
    shown(request);
    await screen.findByRole("textbox", { name: "Reply" });
    act(() => typeReply(7, "And naps?"));
    vi.spyOn(api, "requestsList").mockResolvedValue([
      { ...request, text: "And naps?", answer: "Short ones.", turns: [exchange] },
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Send reply" }));
    expect(await screen.findByText("Short ones.")).toBeTruthy();
    expect(follow).toHaveBeenCalledWith(7, "And naps?");
    expect(useAssistant.getState().replies[7]).toBe("");
    const card = screen.getAllByRole("article");
    expect(card).toHaveLength(1);
    expect(within(card[0]).getByText("What keeps memory?")).toBeTruthy();
    // Each answer of the conversation can be kept.
    const save = vi.spyOn(api, "answerSave").mockRejectedValue(new Error("stop"));
    const buttons = screen.getAllByRole("button", { name: "Save as note" });
    fireEvent.click(buttons[0]);
    fireEvent.click(buttons[1]);
    expect(save.mock.calls).toEqual([
      [7, 0],
      [7, 1],
    ]);
  });

  it("shows the answer while it is written, with a way to stop it", async () => {
    const cancel = vi.spyOn(api, "requestCancel").mockResolvedValue(request);
    shown({ ...request, state: "running", answer: null, searched: null, notes_used: [] });
    await screen.findByText(/Working/);
    act(() => write({ id: 7, text: "Sleep keeps" }));
    expect(screen.getByText("Sleep keeps")).toBeTruthy();
    expect(screen.getByText("Writing the answer")).toBeTruthy();
    expect(screen.queryByRole("textbox", { name: "Reply" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(cancel).toHaveBeenCalledWith(7);
  });

  it("begins with questions from the owner's notes", async () => {
    vi.spyOn(api, "assistantStarters").mockResolvedValue(["Why rest?"]);
    const submit = vi.spyOn(api, "requestSubmit").mockResolvedValue(request);
    shown();
    fireEvent.click(await screen.findByRole("button", { name: "Why rest?" }));
    await vi.waitFor(() => expect(submit).toHaveBeenCalledWith("Why rest?", []));
  });
});
