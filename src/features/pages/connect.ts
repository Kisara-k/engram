// Writes a connection into a note, in the form the index reads back.
import { api, type Strength, type TieRelation } from "../../core/api";
import { useStore } from "../../core/store";
import { appendUnderHeading } from "../../core/text";

export const RELATION_WORDS: Record<Exclude<TieRelation, "source" | "concept">, string> = {
  supports: "Supports",
  contradicts: "Contradicts",
  example_of: "Example of",
  applies_to: "Applies to",
};

export const connectionLine = (word: string, name: string, strength: Strength) =>
  `- ${word}: [[${name}]] (${strength})`;

export async function connect(path: string, name: string, word: string, strength: Strength = "medium") {
  const { flushPath, saved, refresh, fail } = useStore.getState();
  try {
    await flushPath(path);
    const doc = await api.read(path);
    const next = appendUnderHeading(doc.content, "Connections", connectionLine(word, name, strength));
    const written = await api.save(path, next, doc.hash);
    saved(path, written.content, written.hash, Symbol("connect"));
    await refresh();
  } catch (e) {
    fail(e);
  }
}
