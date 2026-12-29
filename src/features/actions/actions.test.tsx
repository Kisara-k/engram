// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type Entry, type StepDraft } from "../../core/api";
import { useStore } from "../../core/store";
import { ActionsView } from "./ActionsView";
import { asAction, readPlan, usePlanning, writePlan } from "./plan";

const step = (line: number, text: string, state: Entry["state"]): Entry => ({
  path: "Ideas/Naps.md",
  line,
  written: `- ${text} ${state}`,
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

beforeEach(() => {
  // The browser's own scrolling and popovers are not there; the choice list needs neither.
  Element.prototype.scrollIntoView ??= () => {};
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  usePlanning.setState({ planning: null });
});

describe("a step as a plan", () => {
  it("is one sentence, whatever of it was typed again", () => {
    const plan = { when: "I pour my coffee", then: "meditate for a minute" };
    const text = "When I pour my coffee, I will meditate for a minute";
    expect(writePlan(plan)).toBe(text);
    expect(writePlan({ when: " When I pour  my coffee,", then: "I will meditate for a minute" })).toBe(text);
    expect(readPlan(text)).toEqual(plan);
    expect(readPlan("When in doubt, ask")).toBeNull();
    expect(writePlan({ when: "when ", then: "rest" })).toBe("");
    expect(asAction("Space the reviews.")).toBe("space the reviews");
    expect(asAction("DNA first")).toBe("DNA first");
  });
});

describe("the action steps", () => {
  /** The lists as the notes hold them; a change is written there and the views are told. */
  function notes(entries: Entry[]) {
    let held = entries;
    vi.spyOn(api, "entries").mockImplementation(async () => held);
    return vi.spyOn(api, "stepSet").mockImplementation(async (old, to) => {
      const now = { ...old, ...to };
      now.written = `- ${now.text} ${now.state}`;
      held = held.map((e) => (e.line === old.line ? now : e));
      useStore.setState((s) => ({ revision: s.revision + 1 }));
      return now.written;
    });
  }
  const plan = async () => {
    fireEvent.click(await screen.findByRole("combobox", { name: "State of: Nap" }));
    fireEvent.click(await screen.findByRole("option", { name: "Planned" }));
    return screen.findByRole("form", { name: "When will you do it?" });
  };

  it("are planned first, and offer to say when with a draft that overwrites nothing", async () => {
    const set = notes([step(1, "When it is noon, I will walk", "planned"), step(2, "Nap", "suggested")]);
    let answer: (draft: StepDraft) => void = () => {};
    vi.spyOn(api, "stepDraft").mockReturnValue(new Promise((done) => (answer = done)));
    render(<ActionsView />);
    expect(await screen.findByRole("region", { name: "Planned" })).toBeTruthy();
    const form = await plan();
    // Planned already: leaving the form loses nothing.
    expect(set).toHaveBeenLastCalledWith(expect.anything(), { state: "planned" });
    const [when, then] = within(form).getAllByRole<HTMLInputElement>("textbox");
    expect(then.value).toBe("nap");
    fireEvent.change(then, { target: { value: "nap for ten minutes" } });
    answer({ when: "lunch is over", then: "take a nap" });
    await waitFor(() => expect(when.value).toBe("lunch is over"));
    expect(then.value).toBe("nap for ten minutes");
    fireEvent.click(within(form).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("form")).toBeNull());
    expect(set.mock.lastCall).toMatchObject([
      { written: "- Nap planned" },
      { text: "When lunch is over, I will nap for ten minutes" },
    ]);
  });

  it("can be planned without saying when, and without a model", async () => {
    const set = notes([step(2, "Nap", "suggested")]);
    vi.spyOn(api, "stepDraft").mockRejectedValue(new Error("no model"));
    render(<ActionsView />);
    const form = await plan();
    fireEvent.click(within(form).getByRole("button", { name: "Skip" }));
    expect(screen.queryByRole("form")).toBeNull();
    expect(set).toHaveBeenCalledTimes(1);
    expect(await screen.findByRole("button", { name: "Say when" })).toBeTruthy();
  });

  it("change a plan in its two halves", async () => {
    const set = notes([step(1, "When it is noon, I will walk", "planned")]);
    render(<ActionsView />);
    fireEvent.click(await screen.findByTitle("Change the words"));
    const [when] = screen.getAllByRole("textbox");
    fireEvent.change(when, { target: { value: "work ends" } });
    fireEvent.submit(screen.getByRole("form"));
    await waitFor(() => expect(set).toHaveBeenCalled());
    expect(set.mock.lastCall?.[1]).toEqual({ text: "When work ends, I will walk" });
  });
});
