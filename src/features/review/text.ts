// How a review reads: names, counts and what saving wrote.
import type { Place, Relation, Review, ReviewIdea, ReviewReport } from "../../core/api";

export const RELATION: Record<Relation, string> = {
  supports: "Supports",
  contradicts: "Contradicts",
  example_of: "Example of",
  applies_to: "Applies to",
};

export const noteName = (path: string) => path.replace(/^.*\//, "").replace(/\.md$/i, "");

export function placeValue(place: Place): string {
  return place.kind === "new" ? "new" : `${place.kind}:${place.note}`;
}

export function placeFrom(value: string): Place {
  if (value === "new") return { kind: "new" };
  const at = value.indexOf(":");
  return { kind: value.slice(0, at) as "add_to" | "covered", note: value.slice(at + 1) };
}

/** What saving would write: the ticked ideas. */
export function pickedCount(ideas: ReviewIdea[]): number {
  return ideas.filter((i) => i.ticked).length;
}

/** High importance first, each group by rank. */
export function ordered(ideas: ReviewIdea[]): ReviewIdea[] {
  const weight = (i: ReviewIdea) => (i.importance === "high" ? 0 : 1);
  return [...ideas].sort((a, b) => weight(a) - weight(b) || a.rank - b.rank);
}

/** Why an idea is doubtful, in a few words; null when nothing speaks against it. */
export function doubtOf(idea: ReviewIdea): string | null {
  if (idea.doubt) return idea.doubt;
  if (!idea.quote) return "It quotes nothing from the source.";
  return idea.passage === null
    ? "Its quote was not found word for word in the source, so no passage is linked."
    : null;
}

/** Its topic is one that no note has yet. `topics` holds the known ones in lower case. */
export const opensTopic = (idea: ReviewIdea, topics: Set<string>) =>
  idea.topic !== "" && !topics.has(idea.topic.toLowerCase());

/** An idea to look at before saving: doubtful, about a note that is there, or opening a topic. */
export function needsLook(idea: ReviewIdea, topics: Set<string>): boolean {
  if (doubtOf(idea)) return true;
  // One that repeats another idea of the review has no place or topic of its own.
  if (idea.same_as !== null) return false;
  return idea.place.kind !== "new" || opensTopic(idea, topics);
}

export type Arrangement = "look" | "importance";

/** The ideas in the order they are shown, as ids under their headings. */
export function arranged(ideas: ReviewIdea[], by: Arrangement, topics: Set<string>) {
  const sorted = ordered(ideas);
  const look = by === "look" ? sorted.filter((i) => needsLook(i, topics)) : [];
  const rest = sorted.filter((i) => !look.includes(i));
  const group = (title: string, of: ReviewIdea[]) => ({ title, ids: of.map((i) => i.id) });
  return [
    group("Needs a look", look),
    group(
      "High importance",
      rest.filter((i) => i.importance === "high"),
    ),
    group(
      "Low importance",
      rest.filter((i) => i.importance !== "high"),
    ),
  ].filter((g) => g.ids.length > 0);
}

/** Lines of a note as words: links by their names and headings in bold, since it is only shown. */
export const asShown = (text: string) =>
  text
    .replace(/!?\[\[([^\]|]*)(?:\|([^\]]*))?\]\]/g, (_, target: string, label?: string) =>
      label ? label : noteName(target.replace(/#.*$/, "")),
    )
    .replace(/^#{1,6}\s+(.+)$/gm, "**$1**");

const count = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

export function reportText(report: ReviewReport): string {
  const parts = [count(report.new_notes.length, "new note")];
  if (report.added_to.length > 0) parts.push(`added to ${count(report.added_to.length, "note")}`);
  if (report.concepts_created.length > 0)
    parts.push(count(report.concepts_created.length, "new concept note"));
  if (report.links > 0) parts.push(count(report.links, "link"));
  const notes = report.sources.length > 1 ? `${report.sources.length} source notes` : "the source note";
  return `Saved ${notes}, ${parts.join(", ")}.`;
}

export function countsText(review: Review): string {
  const high = review.ideas.filter((i) => i.importance === "high").length;
  const from = review.sources.length > 1 ? `, from ${review.sources.length} sources` : "";
  return `${count(review.ideas.length, "idea")}, ${high} of high importance${from}`;
}
