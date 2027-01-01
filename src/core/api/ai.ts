// Models, questions, sources and their review. Part of the typed client in ./index.ts.
import type { EvidenceKind, StepOrigin, StepState } from "./entries";
import { invoke } from "@tauri-apps/api/core";
import type { RequestState } from "./requests";

export type Importance = "high" | "low";
export type Relation = "supports" | "contradicts" | "example_of" | "applies_to";
export type Strength = "strong" | "medium" | "weak";
/** Where an idea goes; `note` is the path of an existing note. */
export type Place = { kind: "new" } | { kind: "add_to" | "covered"; note: string };
export interface ReviewLink {
  note: string;
  relation: Relation;
  strength: Strength;
  ticked: boolean;
}
/** Where a conversation left a claim. */
export type Stance = "stated" | "accepted" | "suggested" | "rejected";
export interface ReviewStep {
  text: string;
  /** Said as done or intended, in a journal entry or note. */
  state?: StepState | null;
  origin: StepOrigin | null;
  quote: string | null;
  paragraph: number | null;
  passage: number | null;
}
export interface ReviewCite {
  kind: EvidenceKind;
  text: string;
  quote: string | null;
  paragraph: number | null;
  passage: number | null;
}
export interface ReviewIdea {
  id: number;
  /** "idea" or one of the owner's kinds. */
  kind: string;
  section: string;
  title: string;
  body: string;
  examples: string[];
  actions: ReviewStep[];
  evidence: ReviewCite[];
  /** The position of its source in the review's sources. */
  source: number;
  /** The id of the idea of another source in this review that it says again. */
  same_as: number | null;
  quote: string | null;
  /** The paragraph the quote was found in; null with a quote: saved without a passage link. */
  passage: number | null;
  /** The one topic it is filed under; "" when none. */
  topic: string;
  /** Why the topic is a new one. */
  topic_reason: string;
  /** Further topics. */
  tags: string[];
  concepts: string[];
  importance: Importance;
  rank: number;
  reason: string;
  /** Why to look twice before believing it: no words of the source support it. Null when some do. */
  doubt: string | null;
  place: Place;
  links: ReviewLink[];
  ticked: boolean;
  /** The idea as the owner says it, one line. */
  words?: string | null;
  /** Set for an idea read from a conversation. */
  stance?: Stance | null;
  /** Paths of the notes close to this idea: the choices offered for its place. */
  candidates: string[];
}
export interface ReviewReport {
  /** The path of the first source note. */
  source: string;
  /** The paths of all source notes. */
  sources: string[];
  new_notes: string[];
  added_to: string[];
  concepts_created: string[];
  links: number;
  /** Every section that was read; missing in a review of an earlier version. */
  read?: SectionRead[];
}
export interface SectionRead {
  /** The path of the source note. */
  source: string;
  /** Tells the text of the source from every other. */
  whole: string;
  title: string;
  /** Ideas found in it, and how many of them were saved. */
  found: number;
  saved: number;
  error: string | null;
}
/** What was read of a source, by section. */
export interface SourceRead {
  sections: {
    /** The text in the library, and the position of the section in it. */
    text: string;
    at: number;
    title: string;
    words: number;
    /** Ideas in the second brain that name a passage of it. */
    ideas: number;
    /** Ideas found when it was read; null when not known for this section alone. */
    found: number | null;
    error: string | null;
  }[];
  /** Ideas of the source that name no passage of these sections. */
  unplaced: number;
}
/** What was found in a source, named by the id of its request. */
export interface Review {
  id: number;
  request_state: RequestState;
  title: string;
  author: string | null;
  kind: string;
  instruction: string;
  /** What was read: one entry for one source. */
  sources: { title: string; kind: string; author: string | null }[];
  sections: {
    source: number;
    title: string;
    summary: string;
    error: string | null;
    /** How many ideas of the review came from it; missing in a review of an earlier version. */
    ideas?: number;
  }[];
  ideas: ReviewIdea[];
  /** Open questions of the source, when the instruction asked for them. */
  questions: { id: number; source: number; text: string; ticked: boolean }[];
  status: "open" | "applied" | "discarded";
  report: ReviewReport | null;
  /** Said when the comparison could not look at every idea. */
  notice: string | null;
  counts: { ideas: number; high: number; ticked: number; links: number };
}
export interface IdeaPatch {
  id: number;
  kind?: string;
  ticked?: boolean;
  importance?: Importance;
  title?: string;
  body?: string;
  examples?: string[];
  actions?: ReviewStep[];
  evidence?: ReviewCite[];
  topic?: string;
  tags?: string[];
  concepts?: string[];
  quote?: string;
  words?: string;
  place?: Place;
  links?: ReviewLink[];
}
export interface ReviewPatch {
  ideas?: IdeaPatch[];
  tick_all?: boolean;
  questions?: { id: number; ticked: boolean }[];
}
/** What the note an idea is added to would gain. */
export interface Gain {
  note: string;
  /** The note cut to what is new and the lines beside it; `gap`: text was left out before it. */
  parts: { added: boolean; text: string; gap: boolean }[];
  /** Topics it would be filed under as well. */
  topics: string[];
  /** Its importance would become high. */
  raised: boolean;
}
/** The place in a waiting source an idea was taken from. */
export interface ReviewPassage {
  source: string;
  section: string;
  page: number | null;
  /** False when the quote is not in the source: then this is the start of its section. */
  found: boolean;
  paragraphs: { n: number; text: string; here: boolean }[];
}
/** One source found in a file. */
export interface FoundSource {
  /** Its position in the file. */
  at: number;
  title: string;
  kind: string;
  pictures: number;
  /** `parts`: into how many parts a section is cut for reading. */
  sections: { title: string; words: number; parts: number }[];
  /** Of a web page: where it is, and the text taken from it. */
  address?: string | null;
  text?: string | null;
}
/** A file (or the pasted text, with file null): what it holds, or why it cannot be read. */
export interface SourceFile {
  file: string | null;
  sources: FoundSource[];
  error: string | null;
}
export const aiApi = {
  modelsUi: (cmd: string, args: object) => invoke<unknown>("models_ui", { cmd, args }),
  /** Opens a web page once and keeps it until its source is added. */
  pageFetch: (address: string) => invoke<SourceFile>("page_fetch", { address }),
  /** Forgets a kept page that is not added. */
  pageDiscard: (file: string) => invoke<void>("page_discard", { file }),
  sourcePreview: (files: string[], text: string | null, title: string) =>
    invoke<SourceFile[]>("source_preview", { files, text, title }),
  sourceRead: (path: string) => invoke<SourceRead>("source_read", { path }),
  attachText: (title: string, text: string) => invoke<string>("attach_text", { title, text }),
  reviewGet: (id: number) => invoke<Review>("review_get", { id }),
  reviewUpdate: (id: number, patch: ReviewPatch) => invoke<Review>("review_update", { id, patch }),
  /** Works out what saving would add to the idea's note. Writes nothing. */
  reviewGain: (id: number, idea: number) => invoke<Gain>("review_gain", { id, idea }),
  reviewPassage: (id: number, idea: number) => invoke<ReviewPassage>("review_passage", { id, idea }),
  reviewApply: (id: number) => invoke<Review>("review_apply", { id }),
  reviewDiscard: (id: number) => invoke<Review>("review_discard", { id }),
  reviewReopen: (id: number) => invoke<Review>("review_reopen", { id }),
  /** Keeps an answer of a request as a question note with the notes it cites: the latest, or that of an
   * earlier turn. Answers with its path. */
  answerSave: (id: number, turn: number) => invoke<string>("answer_save", { id, turn }),
  /** Up to three questions to start with, from the owner's topics and open questions. */
  assistantStarters: () => invoke<string[]>("assistant_starters"),
};
