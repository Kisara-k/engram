// @vitest-environment jsdom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type Briefing, type BriefIdea, type NoteDoc } from "../../core/api";
import { useStore } from "../../core/store";
import { BriefingView } from "./BriefingView";
import { isKept, KeptBriefing, sinceText } from "./KeptBriefing";
import { forgetAsked } from "./state";

const item = (name: string, kind = "idea") => ({ path: `X/${name}.md`, name, kind });
const claim = (name: string, more: Partial<BriefIdea>): BriefIdea => ({
  idea: item(name),
  line: `${name} line.`,
  important: false,
  standing: "single",
  sources: [item("Book", "source")],
  independent: 1,
  with: [],
  lacks: null,
  ...more,
});
const brief = (ideas: BriefIdea[], more: Partial<Briefing> = {}): Briefing => ({
  title: "learning",
  paths: ideas.map((i) => i.idea.path),
  ideas,
  ideas_total: ideas.length,
  more: { agreed: 0, single: 0, weak: 0 },
  steps: [],
  steps_total: 0,
  planned: [],
  done: [],
  questions: [],
  contradictions: [],
  evidence: [],
  passages: [],
  said: null,
  kept: null,
  ...more,
});
const two = brief([
  claim("Spacing", { standing: "agreed", independent: 3 }),
  claim("Hunch", { standing: "weak", independent: 0, lacks: "No source is named for it." }),
]);
const settle = () => act(async () => {});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  forgetAsked();
});

describe("a briefing", () => {
  it("shows the notes' part at once and the joined text when it is written, once", async () => {
    vi.spyOn(api, "briefing").mockResolvedValue(two);
    let answer: (s: { text: string; ideas: ReturnType<typeof item>[] }[]) => void = () => {};
    const write = vi
      .spyOn(api, "briefingWrite")
      .mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const keep = vi.spyOn(api, "briefingKeep").mockResolvedValue("Notes/Briefing on learning.md");
    const first = render(<BriefingView topic="learning" />);
    await settle();
    expect(screen.getByRole("region", { name: "Sources agree" }).textContent).toContain(
      "3 independent sources",
    );
    expect(screen.getByRole("region", { name: "Missing or weakly supported" }).textContent).toContain(
      "No source is named for it.",
    );
    expect(screen.queryByText("Spread it out.")).toBeNull();
    const text = [{ text: "Spread it out.", ideas: [item("Spacing")] }];
    await act(async () => answer(text));
    expect(screen.getByText("Spread it out.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Keep as a note" }));
    expect(keep).toHaveBeenCalledWith({ topic: "learning" }, two.paths, text);
    await settle();

    first.unmount();
    render(<BriefingView topic="learning" />);
    await settle();
    expect(screen.getByText("Spread it out.")).toBeTruthy();
    expect(write).toHaveBeenCalledTimes(1);
  });

  it("offers to write again when the notes changed, and does not by itself", async () => {
    const read = vi.spyOn(api, "briefing").mockResolvedValue(two);
    const write = vi
      .spyOn(api, "briefingWrite")
      .mockResolvedValue([{ text: "Old.", ideas: [item("Spacing")] }]);
    render(<BriefingView topic="learning" />);
    await settle();
    read.mockResolvedValue(brief([...two.ideas, claim("New one", {})]));
    act(() => useStore.setState((s) => ({ revision: s.revision + 1 })));
    await settle();
    expect(write).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Write again" }));
    await settle();
    expect(write).toHaveBeenCalledTimes(2);
  });

  it("answers a question by its words first and keeps that when no model can look", async () => {
    vi.spyOn(api, "briefingWrite").mockRejectedValue(new Error("No model is chosen."));
    vi.spyOn(api, "briefing").mockImplementation((_, how) =>
      how?.words ? Promise.resolve(two) : Promise.reject(new Error("No model is chosen.")),
    );
    const ask = vi.fn().mockResolvedValue(undefined);
    useStore.setState({ ask });
    render(<BriefingView question="How to learn?" />);
    await settle();
    expect(screen.getByText("Spacing")).toBeTruthy();
    expect(screen.getAllByText(/No model is chosen/).length).toBeGreaterThan(0);
    fireEvent.click(screen.getByRole("button", { name: "Ask further" }));
    expect(ask.mock.calls[0][0]).toContain("How to learn?");
  });
});

describe("a kept briefing", () => {
  it("says what is new, in words", () => {
    expect(sinceText({ new: [], changed: [], gone: [] })).toBe("");
    expect(sinceText({ new: [item("a"), item("b"), item("c")], changed: [], gone: [] })).toBe(
      "3 ideas are new since then.",
    );
    expect(sinceText({ new: [item("a")], changed: [item("b")], gone: ["x", "y"] })).toBe(
      "1 idea is new since then, 1 has changed, 2 are gone.",
    );
  });

  it("is told from other notes and updates after what is typed is saved", async () => {
    const doc = (written_by: string) =>
      ({
        properties: [
          { key: "written_by", value: { type: "text", value: written_by }, editable: true },
          { key: "briefing", value: { type: "text", value: "topic" }, editable: true },
        ],
      }) as unknown as NoteDoc;
    expect(isKept(doc("engram"))).toBe(true);
    expect(isKept(doc("me"))).toBe(false);

    vi.spyOn(api, "briefingSince").mockResolvedValue({ new: [item("a")], changed: [], gone: [] });
    const order: string[] = [];
    useStore.setState({ flushPath: async () => void order.push("saved") });
    vi.spyOn(api, "briefingUpdate").mockImplementation(async () => {
      order.push("updated");
      return 7;
    });
    render(<KeptBriefing path="Notes/B.md" />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Update" }));
    await settle();
    expect(order).toEqual(["saved", "updated"]);
  });
});
