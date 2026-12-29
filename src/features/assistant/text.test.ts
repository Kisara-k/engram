import { describe, expect, it } from "vitest";
import type { AssistantRequest } from "../../core/api";
import { changesText, canReply, ownWords, searchedText, stateText } from "./text";

const request = (over: Partial<AssistantRequest>) =>
  ({ state: "done", progress: [], changes: 0, undone: 0, answer: null, ...over }) as AssistantRequest;

describe("requests in words", () => {
  it("names each state, with the latest step while working", () => {
    expect(stateText(request({ state: "running" }))).toBe("Working: reading your request");
    expect(stateText(request({ state: "running", progress: ["Reading A", "Editing A"] }))).toBe(
      "Working: Editing A",
    );
    expect(stateText(request({ state: "failed" }))).toBe("Could not finish");
    expect(stateText(request({ state: "cancelled" }))).toBe("Stopped");
    expect(stateText(request({ state: "needs_answer" }))).toBe("Needs your answer");
  });

  it("counts changes and what was undone", () => {
    expect(changesText({ changes: 1, undone: 0 })).toBe("1 change");
    expect(changesText({ changes: 3, undone: 1 })).toBe("3 changes, 1 undone");
    expect(changesText({ changes: 3, undone: 3 })).toBe("3 changes, undone");
  });

  it("takes a reply where there is something to go on from", () => {
    const over = { state: "done", review_ref: null, answer: "Yes." } as const;
    expect(canReply(request(over))).toBe(true);
    expect(canReply(request({ ...over, state: "cancelled" }))).toBe(true);
    expect(canReply(request({ ...over, state: "cancelled", answer: null }))).toBe(false);
    expect(canReply(request({ ...over, review_ref: "4" }))).toBe(false);
    expect(canReply(request({ ...over, state: "running" }))).toBe(false);
  });

  it("says what was searched, and only what is known", () => {
    expect(searchedText({ terms: ["sleep", "rest"], found: 4, read: 1 })).toEqual([
      'Searched for "sleep", "rest".',
      "4 notes found, 1 note read in full.",
    ]);
    expect(searchedText({ terms: [], found: null, read: 2 })).toEqual(["2 notes read in full."]);
    expect(searchedText({ terms: ["x"], found: null, read: 0 })[1]).toBe("None read in full.");
  });

  it("shows the owner's own words, not the wording handed over, cut between words", () => {
    expect(ownWords({ text: "Append a line to Spacing.", user_words: " add it to spacing " })).toBe(
      "add it to spacing",
    );
    expect(ownWords({ text: "Typed here", user_words: "" })).toBe("Typed here");
    expect(ownWords({ text: "", user_words: "one two three four" }, 12)).toBe("one two...");
  });
});
