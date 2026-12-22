// Completion of `[[note` and `#tag` while typing.
import {
  autocompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";

export interface EditorNames {
  notes: { name: string; detail: string }[];
  tags: string[];
}

export function completeNames(context: CompletionContext, names: EditorNames): CompletionResult | null {
  const link = context.matchBefore(/\[\[[^[\]|#\n]*/);
  if (link) {
    const options: Completion[] = names.notes.map((n) => ({
      label: n.name,
      detail: n.detail,
      apply: (view, _completion, from, to) => {
        const closed = view.state.sliceDoc(to, to + 2) === "]]";
        view.dispatch({
          changes: { from, to, insert: closed ? n.name : `${n.name}]]` },
          selection: { anchor: from + n.name.length + 2 },
          userEvent: "input.complete",
        });
      },
    }));
    return { from: link.from + 2, options, validFor: /^[^[\]|#\n]*$/ };
  }
  const tag = context.matchBefore(/(?<=^|[\s(])#[\p{L}\p{N}_/-]*/u);
  if (tag && (tag.to - tag.from > 1 || context.explicit)) {
    return {
      from: tag.from + 1,
      options: names.tags.map((label) => ({ label, type: "keyword" })),
      validFor: /^[\p{L}\p{N}_/-]*$/u,
    };
  }
  return null;
}

export const noteCompletion = (names: () => EditorNames) =>
  autocompletion({
    override: [(context) => completeNames(context, names())],
    icons: false,
    activateOnTyping: true,
  });
