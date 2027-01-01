// Writes connections with their reasons, and runs what may fail.
import { api, type Relation, type Strength } from "../../core/api";
import { useStore } from "../../core/store";

export const RELATION_WORDS: Record<Relation, string> = {
  supports: "Supports",
  contradicts: "Contradicts",
  example_of: "Example of",
  applies_to: "Applies to",
};
export const RELATIONS = Object.keys(RELATION_WORDS) as Relation[];

/** Saves what is typed, then does `work`; says so and gives null when either fails. */
export async function written<T>(work: () => Promise<T>): Promise<T | null> {
  const { flushAll, fail } = useStore.getState();
  try {
    await flushAll();
    return await work();
  } catch (e) {
    fail(e);
    return null;
  }
}

export const connect = async (
  from: string,
  to: string,
  relation: Relation,
  strength: Strength = "medium",
  reason = "",
) =>
  (await written(async () => {
    await api.tieAdd(from, to, relation, strength, reason);
    return true;
  })) ?? false;
