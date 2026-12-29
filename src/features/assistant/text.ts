// How a request reads: its state in plain words and what its changes amount to.
import type { AssistantRequest, Exchange } from "../../core/api";

/** `writing`: the answer is being written. */
export function stateText(request: AssistantRequest, writing = false): string {
  switch (request.state) {
    case "waiting":
      return "Waiting";
    case "running": {
      if (writing) return "Writing the answer";
      const latest = request.progress[request.progress.length - 1];
      // Nothing is logged before the model's first step: that step is reading what was asked.
      return `Working: ${latest ?? "reading your request"}`;
    }
    case "needs_answer":
      return "Needs your answer";
    case "needs_review":
      return "Ready to review";
    case "done":
      return "Done";
    case "cancelled":
      return "Stopped";
    case "failed":
      return "Could not finish";
  }
}

export function changesText({ changes, undone }: Pick<AssistantRequest, "changes" | "undone">): string {
  const count = `${changes} ${changes === 1 ? "change" : "changes"}`;
  if (undone === 0) return count;
  return undone >= changes ? `${count}, undone` : `${count}, ${undone} undone`;
}

/** Whether a reply goes on with the request: it is over and left something to go on from. More about an
 * added source is a request of its own. */
export function canReply(request: AssistantRequest): boolean {
  if (request.review_ref !== null) return false;
  return request.state === "done" || (request.state === "cancelled" && Boolean(request.answer));
}

const notes = (n: number) => `${n} ${n === 1 ? "note" : "notes"}`;

/** What was looked for and read, in one or two sentences. */
export function searchedText({ terms, found, read }: NonNullable<Exchange["searched"]>): string[] {
  const counts = found === null ? [] : [`${notes(found)} found`];
  counts.push(read === 0 ? "none read in full" : `${notes(read)} read in full`);
  const line = `${counts.join(", ")}.`;
  return [
    ...(terms.length > 0 ? [`Searched for ${terms.map((t) => `"${t}"`).join(", ")}.`] : []),
    line[0].toUpperCase() + line.slice(1),
  ];
}

/** What the owner said, in their own words, cut to a readable length. A connected agent hands over its
 * wording as the request's text and the owner's message beside it. */
export function ownWords(request: Pick<AssistantRequest, "text" | "user_words">, max = 400): string {
  const said = request.user_words.trim() || request.text.trim();
  if (said.length <= max) return said;
  const cut = said.slice(0, max);
  const at = cut.lastIndexOf(" ");
  return `${cut.slice(0, at > max / 2 ? at : max).trimEnd()}...`;
}
