// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type Decision, type DecisionRow } from "../../core/api";
import { useStore } from "../../core/store";
import { DecisionsDue } from "./DecisionsDue";
import { DecisionsView } from "./DecisionsView";
import { dayIn, toAsk, useDeciding } from "./state";
import { currentToasts } from "../../theme-kit/ui/toast";

const row: DecisionRow = {
  path: "Notes/Rent or buy.md",
  question: "Rent or buy?",
  made: false,
  look_back: null,
  due: false,
  choice: "",
};
const decision: Decision = {
  ...row,
  options: ["Rent", "Buy"],
  pros: [{ option: "Rent", text: "You can leave. [[Renting keeps you free]] [[Homes (text)#^p14|passage]]" }],
  cons: [{ option: "rent", text: "Nothing in your notes." }],
  disagree: [],
  missing: [{ option: null, text: "What a loan costs." }],
  steps: ["Ask the bank."],
  found: [],
  why: "",
  outcome: [],
};

const go = vi.fn(async () => {});
const openTarget = vi.fn(async () => {});
beforeEach(() => {
  localStorage.clear();
  useDeciding.setState({ question: "", starting: false, again: [], drafts: {} });
  useStore.setState({ go, openTarget, refresh: async () => {}, place: { at: "decisions" } });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.clearAllMocks();
});

describe("decisions", () => {
  it("gathers for the question it was opened with, then shows the decision", async () => {
    vi.spyOn(api, "decisionsList").mockResolvedValue([
      row,
      { ...row, path: "Notes/B.md", question: "Move?", made: true, choice: "Stay" },
    ]);
    const start = vi
      .spyOn(api, "decisionStart")
      .mockResolvedValue({ path: row.path, added: 0, said: null, request: null });
    render(<DecisionsView question="Rent or buy?" />);
    expect(await screen.findByText("Stay")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Gather what I know" }));
    await waitFor(() => expect(go).toHaveBeenCalledWith({ at: "decisions", path: row.path }));
    expect(start).toHaveBeenCalledWith("Rent or buy?");
  });

  it("does not pull the owner back when they went elsewhere meanwhile", async () => {
    vi.spyOn(api, "decisionsList").mockResolvedValue([]);
    vi.spyOn(api, "decisionStart").mockImplementation(async () => {
      useStore.setState({ place: { at: "home" } });
      return { path: row.path, added: 0, said: null, request: null };
    });
    render(<DecisionsView question="Rent or buy?" />);
    fireEvent.click(await screen.findByRole("button", { name: "Gather what I know" }));
    await waitFor(() => expect(currentToasts().at(-1)?.action?.label).toBe("Open"));
    expect(go).not.toHaveBeenCalled();
  });

  it("shows both sides of every option, with links to the idea and the passage", async () => {
    vi.spyOn(api, "decisionGet").mockResolvedValue(decision);
    render(<DecisionsView path={row.path} />);
    const rent = within(await screen.findByRole("region", { name: "Rent" }));
    expect(rent.getByText("Nothing in your notes.")).toBeTruthy();
    fireEvent.click(rent.getByRole("link", { name: "passage" }));
    expect(openTarget).toHaveBeenCalledWith("Homes (text)#^p14", row.path);
    const buy = within(screen.getByRole("region", { name: "Buy" }));
    expect(buy.getAllByText("Nothing noted.")).toHaveLength(2);
    expect(screen.getByText("What a loan costs.")).toBeTruthy();
  });

  it("offers Undo for the lines it added, and not when nothing is new", async () => {
    vi.spyOn(api, "decisionGet").mockResolvedValue(decision);
    const look = vi.spyOn(api, "decisionLookAgain");
    look.mockResolvedValueOnce({ path: row.path, added: 0, said: null, request: 6 });
    look.mockResolvedValueOnce({ path: row.path, added: 2, said: null, request: 7 });
    render(<DecisionsView path={row.path} />);
    const again = await screen.findByRole("button", { name: "Look again" });
    fireEvent.click(again);
    await waitFor(() => expect(currentToasts().at(-1)?.text).toMatch(/nothing new/));
    expect(currentToasts().at(-1)?.undo).toBeUndefined();
    await waitFor(() => expect(again).toHaveProperty("disabled", false));
    fireEvent.click(again);
    await waitFor(() => expect(currentToasts().at(-1)?.text).toBe("Added 2 lines from your notes."));
    const rows = vi.spyOn(api, "historyChanges").mockResolvedValue([]);
    await currentToasts().at(-1)!.undo!();
    expect(rows).toHaveBeenCalledWith({ request: 7 });
  });

  it("saves the owner's choice and keeps what is typed when the view is left", async () => {
    vi.spyOn(api, "decisionGet").mockResolvedValue(decision);
    const choose = vi.spyOn(api, "decisionChoose").mockResolvedValue();
    const first = render(<DecisionsView path={row.path} />);
    const save = await screen.findByRole("button", { name: "Save my choice" });
    expect(save).toHaveProperty("disabled", true);
    fireEvent.change(screen.getByRole("textbox", { name: "My choice" }), { target: { value: "Rent" } });
    first.unmount();
    render(<DecisionsView path={row.path} />);
    fireEvent.change(await screen.findByRole("textbox", { name: "Why" }), { target: { value: "Free" } });
    fireEvent.click(screen.getByRole("button", { name: "Save my choice" }));
    await waitFor(() => expect(choose).toHaveBeenCalledWith(row.path, "Rent", "Free", null));
  });

  it("asks on Home how one decision turned out", async () => {
    const due = { ...row, made: true, due: true, look_back: "2026-01-01", choice: "Rent" };
    vi.spyOn(api, "decisionsList").mockResolvedValue([
      { ...due, path: "Notes/B.md", question: "Newer?", look_back: "2026-02-01" },
      due,
    ]);
    const write = vi.spyOn(api, "decisionTurnedOut").mockResolvedValue(7);
    render(<DecisionsDue />);
    fireEvent.change(await screen.findByRole("textbox", { name: "How it turned out" }), {
      target: { value: "Well" },
    });
    expect(screen.queryByText("Newer?")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(write).toHaveBeenCalledWith(row.path, "Well"));
  });

  it("stops asking after three days without an answer, and asks again for a new day", () => {
    const due = [{ path: "a", look_back: "2026-01-01" }];
    for (const day of ["1", "1", "2", "3", "3"]) expect(toAsk(due, day)).toBe(due[0]);
    expect(toAsk(due, "4")).toBeNull();
    expect(toAsk([{ path: "a", look_back: "2026-02-01" }], "4")).toBeTruthy();
  });

  it("counts months to the last day of a shorter one", () => {
    expect(dayIn(1, new Date(2026, 0, 31))).toBe("2026-02-28");
    expect(dayIn(3, new Date(2026, 10, 15))).toBe("2027-02-15");
  });
});
