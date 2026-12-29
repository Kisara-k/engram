// Requests to the Assistant. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppError } from "./app";
import type { AgentOrigin } from "./history";

export type RequestState =
  "waiting" | "running" | "needs_answer" | "needs_review" | "done" | "failed" | "cancelled";
export interface RequestOptions {
  review?: "auto" | "ask" | "skip";
  preset?: string;
  /** For the Assistant: what kind of source this is; told apart when left out. */
  kind?: string;
  /** For the Assistant: the sections of a long source to read; all when left out. */
  sections?: string[];
  /** What to add. With it the request goes straight to the reader. */
  sources?: SourceChoice[];
  /** Set: all of the sources are parts of one source with this title. */
  together?: string;
  /** A note or journal entry to read where it is. */
  note?: string;
  /** How much to take; "normal" when left out. */
  depth?: Depth;
  /** A section of a source's text in the library to read again for more. */
  deeper?: {
    /** The path of the source note. */
    source: string;
    /** The path of the text, and the position of the section in it. */
    text: string;
    at: number;
  };
}
/** How much is taken from a source: few ideas, the usual number, or many. */
export type Depth = "key" | "normal" | "thorough";
/** One source of an attached file to add. */
export interface SourceChoice {
  file: string;
  /** Its position in the file. */
  at: number;
  title?: string;
  kind?: string;
  /** Positions of the sections to read; all when left out. */
  sections?: number[];
}
export interface Question {
  id: string;
  text: string;
  kind: "fact" | "choice" | "approval";
  options: string[];
  answer: string | null;
}
/** One exchange of a request: what was said and what came of it. */
export interface Exchange {
  text: string;
  user_words: string;
  origin: "user" | AgentOrigin;
  answer: string | null;
  /** Said above an answer that rests on little. */
  notice: string | null;
  /** What was looked for, how many notes that brought (null when not kept) and how many were read. */
  searched: { terms: string[]; found: number | null; read: number } | null;
  /** The notes the answer cites, by path. */
  notes_used: string[];
  /** Of those, the replaced ones, each with the path of the newer note. */
  replaced: Record<string, string>;
  summary: string | null;
  /** The note the answer is saved as, while there is one. */
  saved_as: string | null;
}
/** A request to the Assistant. Its own words and answer are the latest; `turns` came before. */
export interface AssistantRequest extends Exchange {
  id: number;
  turns: Exchange[];
  files: string[];
  options: { review: "auto" | "ask" | "skip"; preset: string | null };
  state: RequestState;
  progress: string[];
  steps_done: number;
  /** The history requests that hold its changes: the settings' and the vault's. */
  history_ids: number[];
  changes: number;
  undone: number;
  question: Question | null;
  review_ref: string | null;
  error: AppError | null;
  created: string;
  updated: string;
}

export const requestsApi = {
  requestSubmit: (text: string, files: string[] = [], options: RequestOptions = {}) =>
    invoke<AssistantRequest>("request_submit", { text, files, options }),
  /** Goes on with a request; answers with it, or with a new one when it cannot be gone on with. */
  requestFollowUp: (id: number, text: string) => invoke<AssistantRequest>("request_follow_up", { id, text }),
  requestsList: (limit: number) => invoke<AssistantRequest[]>("requests_list", { limit }),
  requestGet: (id: number) => invoke<AssistantRequest>("request_get", { id }),
  requestAnswer: (id: number, questionId: string, answer: string) =>
    invoke<AssistantRequest>("request_answer", { id, questionId, answer }),
  requestCancel: (id: number) => invoke<AssistantRequest>("request_cancel", { id }),
  requestRetry: (id: number) => invoke<AssistantRequest>("request_retry", { id }),
};

export const requestsEvents = {
  requestsChanged: (fn: () => void): Promise<UnlistenFn> => listen("requests-changed", () => fn()),
  /** How far the answer of a running request is written. */
  requestWriting: (fn: (e: { id: number; text: string }) => void): Promise<UnlistenFn> =>
    listen<{ id: number; text: string }>("request-writing", (e) => fn(e.payload)),
};
