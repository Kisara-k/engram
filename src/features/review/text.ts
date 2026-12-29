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
