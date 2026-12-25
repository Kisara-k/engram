// How a request reads: its state in plain words and what its changes amount to.
import type { AssistantRequest } from "../../core/api";

export function stateText(request: AssistantRequest): string {
  switch (request.state) {
    case "waiting":
      return "Waiting";
    case "running": {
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

/** A request with no changes is read as an answer; one with changes as something done. */
export function isAnswer(request: AssistantRequest): boolean {
  return request.state === "done" && request.changes === 0 && Boolean(request.answer);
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
