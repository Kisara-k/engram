// How a request reads: its state in plain words and what its changes amount to.
import type { AssistantRequest } from "../../core/api";

export function stateText(request: AssistantRequest): string {
  switch (request.state) {
    case "waiting":
      return "Waiting";
    case "running": {
      const latest = request.progress[request.progress.length - 1];
      return latest ? `Working: ${latest}` : "Working";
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

/** The note the answer is kept as, on request. */
export function answerNote(question: string, answer: string, notes: string[]): string {
  const used = notes.map((name) => `- [[${name}]]`).join("\n");
  const quoted = question.replace(/\n/g, "\n> ");
  return `---\ntype: note\ntags: [answer]\n---\n> ${quoted}\n\n${answer.trim()}\n\n## Notes used\n${used}\n`;
}
