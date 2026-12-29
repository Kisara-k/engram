// A step worded as a plan, "When <moment>, I will <step>": how it is written and read, and the one
// step that is being worded, which stays the same while the lists around it are drawn anew.
import { create } from "zustand";
import { api, type Entry, type StepDraft } from "../../core/api";

const PLAN = /^When\s+(.+?),\s+I will\s+(.+)$/i;

/** The two halves of a step written as a plan; null for any other step. */
export function readPlan(text: string): StepDraft | null {
  const [, when, then] = PLAN.exec(text.trim()) ?? [];
  return when && then ? { when, then } : null;
}

/** The sentence, without what the owner typed of its fixed words again. */
export function writePlan(plan: StepDraft): string {
  const tidy = (text: string) => text.replace(/\s+/g, " ").trim();
  const when = tidy(plan.when)
    .replace(/^when(\s+|$)/i, "")
    .replace(/[.,]+$/, "");
  const then = tidy(plan.then).replace(/^(I will|I'll)\s+/i, "");
  return when && then ? `When ${when}, I will ${then}` : "";
}

/** A step as it reads after "I will". */
export function asAction(text: string): string {
  const action = text.trim().replace(/\.$/, "");
  // A word in capitals is a name.
  return /^[A-Z][a-z]/.test(action) ? action[0].toLowerCase() + action.slice(1) : action;
}

interface Planning {
  entry: Entry;
  /** What the model proposes; null when there is none. */
  draft: Promise<StepDraft | null>;
}

export const usePlanning = create<{ planning: Planning | null }>(() => ({ planning: null }));

/** Offers the form for a planned step. The draft is asked for once. */
export function beginPlan(entry: Entry) {
  const draft = api.stepDraft(entry.path, entry.text).catch(() => null);
  usePlanning.setState({ planning: { entry, draft } });
}
