// The briefing on a topic or a question, and the upkeep proposal. Part of the typed client in
// ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { Entry } from "./entries";
import type { ItemRef } from "./knowledge";
import type { SearchHit } from "./search";

export interface BriefIdea {
  idea: ItemRef;
  line: string;
  important: boolean;
  sources: ItemRef[];
}
export interface Briefing {
  title: string;
  /** The ideas it was built from. */
  paths: string[];
  ideas: BriefIdea[];
  ideas_total: number;
  /** Suggested steps, the most worth attention first. */
  steps: Entry[];
  steps_total: number;
  planned: Entry[];
  done: Entry[];
  questions: ItemRef[];
  contradictions: { from: ItemRef; to: ItemRef; sources: ItemRef[] }[];
  evidence: Entry[];
  /** Passages of the sources, only when the ideas had no answer. */
  passages: SearchHit[];
  said: string | null;
}
export interface AtHandIdea {
  idea: ItemRef;
  /** What a link to it from this note is written as. */
  link: string;
  /** Why it is shown. */
  reason: string;
}
export interface Upkeep {
  ideas: { keep: ItemRef; other: ItemRef; reason: string }[];
  topics: { from: string; to: string; reason: string }[];
  steps: Entry[];
  said: string | null;
}
export type UpkeepAction =
  | { do: "join_ideas"; keep: string; other: string }
  | { do: "merge_topics"; from: string; to: string }
  | { do: "drop_step"; path: string; line: number; written: string };

export const briefingApi = {
  /** `ideas` reads a question's briefing again without asking the model. */
  briefing: (about: { topic?: string; question?: string; ideas?: string[] }) =>
    invoke<Briefing>("briefing", about),
  /** At most two ideas that bear on a paragraph of the note at `path`; usually none. */
  atHand: (path: string, text: string, linked: string[], hidden: string[]) =>
    invoke<AtHandIdea[]>("at_hand", { path, text, linked, hidden }),
  upkeepPropose: () => invoke<Upkeep>("upkeep_propose"),
  upkeepApply: (action: UpkeepAction) => invoke<number>("upkeep_apply", { action }),
};
