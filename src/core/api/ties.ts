// Connections with their reasons, what contradicts, and replaced ideas. Part of the typed client in
// ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { Relation, Strength } from "./ai";
import type { ItemRef, Passage } from "./knowledge";

export interface TieSuggestion {
  item: ItemRef;
  relation: Relation;
  strength: Strength;
  reason: string;
  /** It reads from the other item to this one, and is written there. */
  incoming: boolean;
}
export interface TieSuggestions {
  /** At most five. */
  found: TieSuggestion[];
  /** Set when no model judged them: they only share words. */
  said: string | null;
}
export interface Claim {
  item: ItemRef;
  /** Markdown. */
  text: string;
  sources: (ItemRef & { passages: (Passage & { text: string })[] })[];
  /** What replaced it, the other of the two or a third. */
  superseded: ItemRef | null;
  replaceable: boolean;
}
export interface Disagreement {
  one: Claim;
  other: Claim;
  reason: string | null;
  /** When each of the two holds, once settled so. */
  both_hold: string | null;
}
export type DisagreementOutcome =
  | { outcome: "both_hold"; when: string }
  /** `newer` is one of the two. */
  | { outcome: "replaced"; newer: string }
  | { outcome: "open" };

export const tiesApi = {
  suggestConnections: (path: string) => invoke<TieSuggestions>("suggest_connections", { path }),
  suggestionDecline: (path: string, other: string, declined: boolean) =>
    invoke<void>("suggestion_decline", { path, other, declined }),
  /** Written into `from`, with its reason under it. */
  tieAdd: (from: string, to: string, relation: Relation, strength: Strength, reason: string) =>
    invoke<void>("tie_add", { from, to, relation, strength, reason }),
  tieReason: (from: string, to: string, relation: Relation, reason: string) =>
    invoke<void>("tie_reason", { from, to, relation, reason }),
  disagreements: () => invoke<Disagreement[]>("disagreements"),
  /** Answers with the history request that undoes it. */
  disagreementSettle: (one: string, other: string, outcome: DisagreementOutcome) =>
    invoke<number>("disagreement_settle", { one, other, outcome }),
  /** Without `newer` the idea stands again. Answers with the history request that undoes it. */
  ideaSupersede: (path: string, newer: string | null) => invoke<number>("idea_supersede", { path, newer }),
};
