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
  /** What kind of source this is; told apart when left out. */
  kind?: string;
  /** The sections of a long source to read; all when left out. */
  sections?: string[];
  /** A note or journal entry to read where it is. */
  note?: string;
}
export interface Question {
  id: string;
  text: string;
  kind: "fact" | "choice" | "approval";
  options: string[];
  answer: string | null;
}
/** A request to the Assistant. */
export interface AssistantRequest {
  id: number;
  text: string;
  user_words: string;
  origin: "user" | AgentOrigin;
  files: string[];
  options: { review: "auto" | "ask" | "skip"; preset: string | null };
  state: RequestState;
  progress: string[];
  steps_done: number;
  answer: string | null;
  /** The note the answer is saved as, while there is one. */
  saved_as: string | null;
  notes_used: string[];
  summary: string | null;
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
  requestsList: (limit: number) => invoke<AssistantRequest[]>("requests_list", { limit }),
  requestGet: (id: number) => invoke<AssistantRequest>("request_get", { id }),
  requestAnswer: (id: number, questionId: string, answer: string) =>
    invoke<AssistantRequest>("request_answer", { id, questionId, answer }),
  requestCancel: (id: number) => invoke<AssistantRequest>("request_cancel", { id }),
  requestRetry: (id: number) => invoke<AssistantRequest>("request_retry", { id }),
};

export const requestsEvents = {
  requestsChanged: (fn: () => void): Promise<UnlistenFn> => listen("requests-changed", () => fn()),
};
