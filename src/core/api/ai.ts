// Models, questions, sources and their review. Part of the typed client in ./index.ts.
import type { EvidenceKind, StepOrigin, StepState } from "./entries";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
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
export type SourceKind = "book" | "article" | "transcript" | "conversation" | "journal" | "note";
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
  section: string;
  title: string;
  body: string;
  examples: string[];
  actions: ReviewStep[];
  evidence: ReviewCite[];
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
  place: Place;
  links: ReviewLink[];
  ticked: boolean;
  /** Set for an idea read from a conversation. */
  stance?: Stance | null;
  /** Paths of the notes close to this idea: the choices offered for its place. */
  candidates: string[];
}
export interface ReviewReport {
  source: string;
  new_notes: string[];
  added_to: string[];
  concepts_created: string[];
  links: number;
}
/** What was found in a source, named by the id of its request. */
export interface Review {
  id: number;
  request_state: RequestState;
  title: string;
  author: string | null;
  kind: string;
  instruction: string;
  sections: { title: string; summary: string; error: string | null }[];
  ideas: ReviewIdea[];
  /** Open questions of the source, when the instruction asked for them. */
  questions: { id: number; text: string; ticked: boolean }[];
  status: "open" | "applied" | "discarded";
  report: ReviewReport | null;
  /** Said when the comparison could not look at every idea. */
  notice: string | null;
  counts: { ideas: number; high: number; ticked: number; links: number };
}
export interface IdeaPatch {
  id: number;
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
  place?: Place;
  links?: ReviewLink[];
}
export interface ReviewPatch {
  ideas?: IdeaPatch[];
  tick_all?: boolean;
  questions?: { id: number; ticked: boolean }[];
}
/** What a source holds before it is read. */
export interface SourcePreview {
  title: string;
  kind: SourceKind;
  sections: { title: string; words: number }[];
}
export interface Answer {
  answer: string;
  sources: { path: string; name: string; kind: string }[];
}
export interface Suggestion {
  path: string;
  name: string;
  reason: string;
}

export const aiApi = {
  modelsUi: (cmd: string, args: object) => invoke<unknown>("models_ui", { cmd, args }),
  sourcePreview: (file: string | null, text: string | null, title: string) =>
    invoke<SourcePreview>("source_preview", { file, text, title }),
  attachText: (title: string, text: string) => invoke<string>("attach_text", { title, text }),
  reviewGet: (id: number) => invoke<Review>("review_get", { id }),
  reviewUpdate: (id: number, patch: ReviewPatch) => invoke<Review>("review_update", { id, patch }),
  reviewApply: (id: number) => invoke<Review>("review_apply", { id }),
  reviewDiscard: (id: number) => invoke<Review>("review_discard", { id }),
  ask: (id: string, question: string, history: [string, string][]) =>
    invoke<Answer>("ask", { id, question, history }),
  askCancel: (id: string) => invoke<void>("ask_cancel", { id }),
  /** Keeps an answer as a question note with the notes it used. Answers with its path. */
  answerSave: (question: string, answer: string, used: string[]) =>
    invoke<string>("answer_save", { question, answer, used }),
  suggest: (path: string) => invoke<Suggestion[]>("suggest_connections", { path }),
  supportedSources: () => invoke<string[]>("supported_sources"),
};

export const aiEvents = {
  askDelta: (fn: (e: { id: string; text: string }) => void): Promise<UnlistenFn> =>
    listen<{ id: string; text: string }>("ask-delta", (e) => fn(e.payload)),
};
