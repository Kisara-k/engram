// What pages, topics and Home show of the knowledge. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { Strength } from "./ai";
import type { Entry } from "./entries";

/** A built-in kind, or the name of one of the owner's. */
export type Kind = "source" | "idea" | "concept" | "question" | "journal" | "note" | "board" | (string & {});
export interface ItemRef {
  path: string;
  name: string;
  kind: Kind;
}
/** Every way two items are tied; a review offers only the first four (`Relation`). */
export type TieRelation = "supports" | "contradicts" | "example_of" | "applies_to" | "source" | "concept";
export interface Tie {
  item: ItemRef;
  relation: TieRelation;
  /** Null for source and concept. */
  strength: Strength | null;
  direction: "out" | "in";
  /** The line, or for "in" the sentence in the other note. */
  context: string;
  /** Why it holds, as written under the line. */
  reason?: string;
  /** Of a contradiction that was settled: when each of the two holds. */
  both_hold?: string;
}
/** An idea in a replacement, with the day it was replaced (YYYY-MM-DD). */
export interface Replacement extends ItemRef {
  on: string | null;
}
export interface IdeaRef extends ItemRef {
  importance: "high" | "low" | null;
  source: ItemRef | null;
  topics: string[];
  connections: number;
}
export interface Passage {
  /** The reading copy; null when it is gone. */
  path: string | null;
  /** The anchor to open it at, as `^p12`. */
  anchor: string;
  /** What the link says, as "Chapter 3, p. 41". */
  label: string;
}
export interface SourceText {
  path: string;
  /** Its text is no longer what it was written as. */
  edited: boolean;
}
export interface IdeaSource extends ItemRef {
  passages: Passage[];
}
export interface PageContext {
  item: ItemRef;
  folder: string;
  ties: Tie[];
  /** Of an idea: where it comes from, each source once. */
  sources: IdeaSource[];
  /** Of a source: its reading copies in the library, the first kept first. */
  texts: SourceText[];
  /** Of a source, ranked; of a concept, the ideas that share it. */
  ideas: IdeaRef[];
  /** Of an idea, those not yet connected; of a concept, related concepts. */
  related: ItemRef[];
  /** Of a question: the notes used. */
  used: ItemRef[];
  boards: ItemRef[];
  /** Of an idea: the one that replaced it. */
  superseded?: Replacement;
  /** Of an idea: those it replaced. */
  replaces?: Replacement[];
}
export interface TopicItems {
  kind: Kind;
  items: ItemRef[];
}
export interface Learned {
  request: number;
  title: string;
  when: number;
  who: "user" | "assistant" | "agent";
  source: ItemRef | null;
  /** How many sources it added. */
  sources: number;
  new_ideas: number;
  added_to: ItemRef[];
  concepts: number;
  connections: number;
}
export type Why = "question" | "recent" | "dormant" | "topic";
/** An idea worth coming back to, and why in a few words. */
export interface Revisit extends IdeaRef {
  why: Why;
  reason: string;
}
export interface Home {
  waiting: {
    request: number;
    /** The source's name for a review, else what was asked. */
    title: string;
    what: "review" | "question";
    review: number | null;
    ideas: number | null;
  }[];
  /** Planned steps, at most three. */
  trying: Entry[];
  /** The one step whose outcome may be asked today. */
  ask: Entry | null;
  learned: Learned[];
  revisit: Revisit[];
  open_questions: ItemRef[];
  counts: Record<Kind, number>;
}

export const knowledgeApi = {
  knowledgePage: (path: string) => invoke<PageContext>("knowledge_page", { path }),
  topicItems: (topic: string) => invoke<TopicItems[]>("topic_items", { topic }),
  /** With a `path`: the requests that created or changed that source and its ideas. */
  learned: (path: string | null, limit: number) => invoke<Learned[]>("learned", { path, limit }),
  knowledgeHome: () => invoke<Home>("knowledge_home"),
  /** An offered idea was seen; with `less`, fewer offers for that reason are wanted. */
  revisitAnswer: (path: string, less: Why | null) => invoke<void>("revisit_answer", { path, less }),
  /** Takes that answer back: the idea may be offered again. */
  revisitUnanswer: (path: string) => invoke<void>("revisit_unanswer", { path }),
  /** Appends a line to today's journal entry, creating it. Answers with the entry's path. */
  journalAdd: (text: string) => invoke<string>("journal_add", { text }),
};
