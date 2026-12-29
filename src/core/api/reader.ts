// Reading a source: what stands beside its text, highlights, and an idea made of a passage. Part of
// the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { ItemRef } from "./knowledge";

export interface ReadingPart {
  path: string;
  title: string;
  words: number;
  /** How many ideas rest on a passage of it. */
  ideas: number;
}
export interface Beside {
  idea: ItemRef;
  /** The paragraph, as in `^p12`, without the mark. */
  block: string;
  what: "idea" | "evidence" | "step";
}
export interface Reading {
  source: ItemRef | null;
  /** The texts of the source, the chapters of a book in their order. */
  parts: ReadingPart[];
  /** Of the asked text: what rests on its paragraphs. */
  beside: Beside[];
}
/** A selected stretch of one paragraph. */
export interface Selected {
  block: string;
  /** The words as they are shown. */
  quote: string;
  /** How many letters and digits of the paragraph stand before them. */
  near: number;
}
export interface IdeaDraft {
  title: string;
  words: string;
  topic: string;
  quote: string;
  block: string;
}

export const readerApi = {
  /** `path` is a source or one of its texts. */
  reading: (path: string) => invoke<Reading>("reading", { path }),
  /** Answers with the request in the history, to undo it by. */
  highlightAdd: (path: string, selected: Selected[]) =>
    invoke<number | null>("highlight_add", { path, selected }),
  highlightRemove: (path: string, block: string, near: number) =>
    invoke<number | null>("highlight_remove", { path, block, near }),
  /** Answers with the new idea's path. */
  ideaFromPassage: (path: string, draft: IdeaDraft) => invoke<string>("idea_from_passage", { path, draft }),
  ideaTitle: (quote: string, words: string) => invoke<string>("idea_title", { quote, words }),
};
