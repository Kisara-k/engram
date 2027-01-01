// Decisions: what the notes say about one, the choice and how it turned out. Part of the typed
// client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";

export interface DecisionRow {
  path: string;
  question: string;
  made: boolean;
  /** YYYY-MM-DD */
  look_back: string | null;
  /** Made, and its look-back day has come. */
  due: boolean;
  /** The first line of the owner's choice. */
  choice: string;
}
/** A line of the note as Markdown, without its marker and option. */
export interface DecisionLine {
  option: string | null;
  text: string;
}
export interface Decision extends DecisionRow {
  options: string[];
  pros: DecisionLine[];
  cons: DecisionLine[];
  disagree: string[];
  missing: DecisionLine[];
  steps: string[];
  /** Ideas found by words, when no model sorted them. */
  found: string[];
  why: string;
  outcome: string[];
}
export interface Decided {
  path: string;
  /** Lines added to a decision that was looked at again. */
  added: number;
  said: string | null;
  /** The request that added the lines, to undo it. */
  request: number | null;
}

export const decideApi = {
  /** Open ones first, then made ones, the latest first. */
  decisionsList: () => invoke<DecisionRow[]>("decisions_list"),
  decisionGet: (path: string) => invoke<Decision>("decision_get", { path }),
  /** `text` is the question, with the options on the lines after it when there are any. */
  decisionStart: (text: string) => invoke<Decided>("decision_start", { text }),
  decisionLookAgain: (path: string) => invoke<Decided>("decision_look_again", { path }),
  decisionChoose: (path: string, choice: string, why: string, lookBack: string | null) =>
    invoke<void>("decision_choose", { path, choice, why, lookBack }),
  /** These two give the number of the request, to undo it. */
  decisionTurnedOut: (path: string, text: string) =>
    invoke<number | null>("decision_turned_out", { path, text }),
  decisionLater: (path: string, day: string) => invoke<number | null>("decision_later", { path, day }),
};
