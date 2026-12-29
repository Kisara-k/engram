// What a briefing took a model to find, kept while the app runs: going back to one asks nothing.
import type { Briefing, Sentence } from "../../core/api";

export interface Asked {
  /** The ideas a question found, with what was said and found beside them. */
  picked?: Pick<Briefing, "paths" | "said" | "passages">;
  /** The joined text and what it was written from. */
  text?: { sentences: Sentence[]; from: string };
}

const KEPT = 30;
const asked = new Map<string, Asked>();

export const askedFor = (key: string): Asked => asked.get(key) ?? {};

export function keepAsked(key: string, more: Asked) {
  const next = { ...askedFor(key), ...more };
  asked.delete(key);
  asked.set(key, next);
  if (asked.size > KEPT) asked.delete(asked.keys().next().value!);
}

export const forgetAsked = () => asked.clear();

/** What the joined text rests on: it is out of date when this changes. */
export const basis = (b: Briefing) =>
  JSON.stringify([
    b.ideas.map((i) => [i.idea.path, i.line, i.independent]),
    b.contradictions.map((c) => [c.from.path, c.to.path]),
  ]);
