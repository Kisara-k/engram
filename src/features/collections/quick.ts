// The quick filters above a collection: the most useful cuts of its kind, one press each. They are
// kept by their id, so "Added this month" means the month it is looked at.
import type { CollectionSpec, Condition, PropertyInfo } from "../../core/api";
import { type Arrangement, holdsIdeas } from "./state";

export interface Quick {
  id: string;
  label: string;
  condition: (now: Date) => Condition;
}

const REPLACED = "superseded_by";
const empty = (property: string): Condition => ({ property, op: "empty", value: null });

/** After the last day of the month before. */
const thisMonth =
  (property: string) =>
  (now: Date): Condition => {
    const last = new Date(now.getFullYear(), now.getMonth(), 0);
    const two = (n: number) => String(n).padStart(2, "0");
    const value = `${last.getFullYear()}-${two(last.getMonth() + 1)}-${two(last.getDate())}`;
    return { property, op: "after", value: { type: "date", value } };
  };

const HIGH: Quick = {
  id: "high",
  label: "High",
  condition: () => ({ property: "importance", op: "is", value: { type: "text", value: "high" } }),
};
const SEVERAL: Quick = {
  id: "several",
  label: "Several sources",
  condition: () => ({ property: "independent_sources", op: "gt", value: { type: "number", value: 1 } }),
};
const NO_TOPIC: Quick = { id: "no_topic", label: "Without topic", condition: () => empty("all_topics") };
const ADDED: Quick = { id: "added", label: "Added this month", condition: thisMonth("created") };
const CHANGED: Quick = { id: "changed", label: "Changed this month", condition: thisMonth("changed") };
const OWN_WORDS: Quick = {
  id: "own_words",
  label: "In my words",
  condition: () => ({ property: "in_my_words", op: "is", value: { type: "checkbox", value: true } }),
};
const NO_IDEAS: Quick = {
  id: "no_ideas",
  label: "Without ideas",
  condition: () => ({ property: "ideas", op: "is", value: { type: "number", value: 0 } }),
};
const OPEN: Quick = {
  id: "open",
  label: "Open",
  condition: () => ({ property: "answered", op: "is_not", value: { type: "checkbox", value: true } }),
};

export function quickFor(kind: string | null): Quick[] {
  if (kind === null) return [HIGH, SEVERAL, ADDED];
  if (holdsIdeas(kind)) return [HIGH, SEVERAL, OWN_WORDS, NO_TOPIC, ADDED];
  if (kind === "source") return [NO_IDEAS, NO_TOPIC, ADDED];
  if (kind === "question") return [OPEN, NO_TOPIC];
  if (kind === "note") return [NO_TOPIC, CHANGED];
  if (kind === "concept") return [NO_TOPIC];
  return [];
}

const names = (key: string) => key.toLowerCase() === REPLACED;

/** Whether some item of this collection's kind was replaced by a newer one. */
export const hasReplaced = (kind: string | null, catalogue: PropertyInfo[]) =>
  holdsIdeas(kind) &&
  catalogue.some((p) => names(p.key) && (kind === null || !p.used_by || p.used_by.includes(kind)));

/** The user's filters, the quick ones that are on, and that replaced ideas are left out. */
export function conditionsOf(
  spec: CollectionSpec,
  arrangement: Pick<Arrangement, "where" | "quick" | "replaced">,
  now = new Date(),
): Condition[] {
  const { where, quick, replaced } = arrangement;
  const on = quickFor(spec.kind).filter((q) => quick.includes(q.id));
  // Someone who filters by it decides about it.
  const leaveOut = holdsIdeas(spec.kind) && !replaced && !where.some((c) => names(c.property));
  return [...where, ...on.map((q) => q.condition(now)), ...(leaveOut ? [empty(REPLACED)] : [])];
}
