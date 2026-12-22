import { describe, expect, it } from "vitest";
import type { AssistantRequest } from "../../core/api";
import { answerNote, changesText, isAnswer, ownWords, stateText } from "./text";

const request = (over: Partial<AssistantRequest>) =>
  ({ state: "done", progress: [], changes: 0, undone: 0, answer: null, ...over }) as AssistantRequest;

describe("requests in words", () => {
  it("names each state, with the latest step while working", () => {
    expect(stateText(request({ state: "running" }))).toBe("Working");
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

  it("reads a request without changes as an answer", () => {
    expect(isAnswer(request({ answer: "Yes." }))).toBe(true);
    expect(isAnswer(request({ answer: "Yes.", changes: 2 }))).toBe(false);
  });

  it("keeps the question and the notes used in a saved answer", () => {
    const note = answerNote("Why?\nReally?", " Because [[A]]. ", ["A", "B"]);
    expect(note).toContain("> Why?\n> Really?\n\nBecause [[A]].\n\n## Notes used\n- [[A]]\n- [[B]]\n");
  });

  it("shows the owner's own words, not the wording handed over, cut between words", () => {
    expect(ownWords({ text: "Append a line to Spacing.", user_words: " add it to spacing " })).toBe(
      "add it to spacing",
    );
    expect(ownWords({ text: "Typed here", user_words: "" })).toBe("Typed here");
    expect(ownWords({ text: "", user_words: "one two three four" }, 12)).toBe("one two...");
  });
});
