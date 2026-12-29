// Action steps and the evidence under ideas. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { ItemRef, Passage } from "./knowledge";

export type StepState = "suggested" | "planned" | "done" | "dropped";
export type StepOrigin = "source" | "engram" | "mine";
export type EvidenceKind = "study" | "figure" | "example" | "quote" | "reference" | "experience";

export interface EntryQuery {
  what?: "steps" | "evidence";
  topic?: string;
  source?: string;
  idea?: string;
  states?: StepState[];
  origins?: StepOrigin[];
  kinds?: EvidenceKind[];
}

export interface Entry {
  /** The idea note. */
  path: string;
  /** The line of the note, from 1. */
  line: number;
  /** The line as written; a change names it. */
  written: string;
  text: string;
  state: StepState | null;
  origin: StepOrigin | null;
  kind: EvidenceKind | null;
  passage: Passage | null;
  idea: ItemRef;
  sources: ItemRef[];
  topics: string[];
  /** Why it stands where it does. */
  reasons: string[];
}

/** A plan: "When `when`, I will `then`". */
export interface StepDraft {
  when: string;
  then: string;
}

export const entriesApi = {
  entries: (query: EntryQuery) => invoke<Entry[]>("entries_list", { query }),
  stepSet: (step: Entry, change: { state?: StepState; text?: string }) =>
    invoke<string>("step_set", { path: step.path, line: step.line, expected: step.written, ...change }),
  /** Words a step as a plan; null when no model could. Changes nothing. */
  stepDraft: (path: string, text: string) => invoke<StepDraft | null>("step_draft", { path, text }),
  /** Marks a step done and keeps what came of it under its idea, as the owner's own experience. */
  stepOutcome: (step: Entry, worked: boolean, said: string) =>
    invoke<void>("step_outcome", {
      path: step.path,
      line: step.line,
      expected: step.written,
      worked,
      said,
    }),
  /** Home asked what came of a step; without an answer it stays quiet about it for a while. */
  stepAsked: (step: Entry, notYet: boolean) =>
    invoke<void>("step_asked", { path: step.path, text: step.text, notYet }),
  stepAdd: (path: string, text: string) => invoke<void>("step_add", { path, text }),
};
