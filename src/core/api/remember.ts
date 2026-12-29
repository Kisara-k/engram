// Ideas kept in mind and the few questions about them. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { ItemRef, Passage } from "./knowledge";
import type { NoteDoc } from "./notes";

export type RecallOutcome = "had_it" | "not_quite" | "not_now";

export interface RecallIdea {
  item: ItemRef;
  /** Its text up to the first heading, as Markdown. */
  text: string;
  source: ItemRef | null;
  passage: Passage | null;
}

/** The question that is up. */
export interface Recall {
  question: string;
  /** The idea asked about, then the one it is joined with. */
  ideas: RecallIdea[];
}

export const rememberApi = {
  rememberKeep: (path: string, keep: boolean) => invoke<NoteDoc>("remember_keep", { path, keep }),
  /** Null when today's questions are done or nothing is kept in mind. */
  rememberNext: () => invoke<Recall | null>("remember_next"),
  /** Gives the next one. */
  rememberAnswer: (path: string, outcome: RecallOutcome) =>
    invoke<Recall | null>("remember_answer", { path, outcome }),
  /** `text` is the owner's own question; null makes another one. */
  rememberQuestion: (path: string, text: string | null) =>
    invoke<Recall | null>("remember_question", { path, text }),
};
