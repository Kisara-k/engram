// Live preview shows no YAML block (the property strip stands for it). Hidden text must not be
// edited by accident, so the cursor stays below it and typing or deleting cannot reach into it.
import { EditorSelection, EditorState, type Extension, StateField, type Text } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView } from "@codemirror/view";

/** Where the text after the YAML block starts, or 0 when there is nothing to hide. */
export function bodyStart(doc: Text): number {
  if (doc.line(1).text.trimEnd() !== "---") return 0;
  for (let n = 2; n < doc.lines; n++) {
    const text = doc.line(n).text.trimEnd();
    if (text === "---" || text === "...") return doc.line(n + 1).from;
  }
  // No closing fence, or nothing after it (not even a newline): the block stays visible.
  return 0;
}

function hidden(state: EditorState): DecorationSet {
  const start = bodyStart(state.doc);
  return start ? Decoration.set(Decoration.replace({ block: true }).range(0, start - 1)) : Decoration.none;
}

const field = StateField.define<DecorationSet>({
  create: hidden,
  update: (value, tr) => (tr.docChanged ? hidden(tr.state) : value),
  provide: (f) => EditorView.decorations.from(f),
});

const guard = EditorState.transactionFilter.of((tr) => {
  const before = bodyStart(tr.startState.doc);
  if (tr.docChanged && before && ["input", "delete", "move"].some((kind) => tr.isUserEvent(kind))) {
    let inside = false;
    tr.changes.iterChangedRanges((from) => {
      if (from < before) inside = true;
    });
    if (inside) return [];
  }
  const start = bodyStart(tr.newDoc);
  const { ranges, mainIndex } = tr.newSelection;
  if (!start || ranges.every((r) => r.from >= start)) return tr;
  const clamped = ranges.map((r) =>
    EditorSelection.range(Math.max(r.anchor, start), Math.max(r.head, start)),
  );
  return [tr, { selection: EditorSelection.create(clamped, mainIndex), sequential: true }];
});

export const frontmatterHiding: Extension = [field, guard];
