// The briefing on a topic, a question or a source with its kept notes, what is at hand while
// writing, and the upkeep proposal. Part of the typed client in
// ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { Entry } from "./entries";
import type { ItemRef } from "./knowledge";
import type { SearchHit } from "./search";

/** What a briefing is about; a source by its path. */
export type About = { topic: string } | { question: string } | { source: string };
/** Said by several independent sources, by one, or by none. */
export type Standing = "agreed" | "single" | "weak";
export interface BriefIdea {
  idea: ItemRef;
  line: string;
  important: boolean;
  standing: Standing;
  /** Its own sources and those of the ideas that support it. */
  sources: ItemRef[];
  /** How many count as independent: own notes do not, sources by one author are one. */
  independent: number;
  /** Ideas from other sources that say so too. */
  with: ItemRef[];
  /** What is missing, in words. */
  lacks: string | null;
}
export interface Briefing {
  title: string;
  /** The ideas it was built from. */
  paths: string[];
  ideas: BriefIdea[];
  ideas_total: number;
  /** Ideas of each standing that are not listed. */
  more: Record<Standing, number>;
  /** Suggested steps, the most worth attention first. */
  steps: Entry[];
  steps_total: number;
  planned: Entry[];
  done: Entry[];
  questions: ItemRef[];
  contradictions: { from: ItemRef; from_sources: ItemRef[]; to: ItemRef; to_sources: ItemRef[] }[];
  evidence: Entry[];
  /** Passages of the sources, only when the ideas had no answer. */
  passages: SearchHit[];
  said: string | null;
  /** The note it was kept as. */
  kept: ItemRef | null;
}
/** A sentence of the joined text and the ideas it rests on, at least one. */
export interface Sentence {
  text: string;
  ideas: ItemRef[];
}
/** What happened to the ideas of a kept briefing since it was written or updated. */
export interface Since {
  new: ItemRef[];
  changed: ItemRef[];
  gone: string[];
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
  /**
   * `ideas` reads a question's briefing again without asking the model; `words` gives a first look
   * at a question by its words alone.
   */
  briefing: (about: About, how: { ideas?: string[]; words?: boolean } = {}) =>
    invoke<Briefing>("briefing", { about, ...how }),
  /** Asks the model once for the few sentences that join a briefing. */
  briefingWrite: (title: string, paths: string[]) => invoke<Sentence[]>("briefing_write", { title, paths }),
  /** Keeps it as a note and answers with its path. */
  briefingKeep: (about: About, paths: string[], text: Sentence[]) =>
    invoke<string>("briefing_keep", {
      about,
      paths,
      text: text.map((s) => ({ text: s.text, ideas: s.ideas.map((i) => i.path) })),
    }),
  briefingSince: (path: string) => invoke<Since>("briefing_since", { path }),
  briefingUpdate: (path: string) => invoke<number | null>("briefing_update", { path }),
  /** At most two ideas that bear on a paragraph of the note at `path`; usually none. */
  atHand: (path: string, text: string, linked: string[], hidden: string[]) =>
    invoke<AtHandIdea[]>("at_hand", { path, text, linked, hidden }),
  upkeepPropose: () => invoke<Upkeep>("upkeep_propose"),
  upkeepApply: (action: UpkeepAction) => invoke<number>("upkeep_apply", { action }),
};
