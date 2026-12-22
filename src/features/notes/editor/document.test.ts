import { history, redo, undo } from "@codemirror/commands";
import { EditorState, type TransactionSpec } from "@codemirror/state";
import { describe, expect, it } from "vitest";
import { changesBetween, toEditorText, toFileText } from "./document.ts";
import { replaceDocument } from "./setup.ts";

const apply = (before: string, after: string) =>
  EditorState.create({ doc: before })
    .update({ changes: changesBetween(before, after) })
    .state.doc.toString();

describe("the file's shape", () => {
  it("keeps line endings and a byte order mark", () => {
    for (const text of ["a\nb\n", "a\r\nb\r\n", "\uFEFFa\r\nb", ""]) {
      const { doc, shape } = toEditorText(text);
      expect(doc).not.toContain("\r");
      expect(toFileText(doc, shape)).toBe(text);
    }
  });
});

describe("changes between two versions", () => {
  it("touches only what differs", () => {
    const before = "---\nstatus: open\n---\n\n# Title\nbody\nlast\n";
    const after = "---\nstatus: done\n---\n\n# Title\nbody\nlast\nadded\n";
    expect(changesBetween(before, after)).toEqual([
      { from: 12, to: 16, insert: "done" },
      { from: before.length, to: before.length, insert: "added\n" },
    ]);
  });

  it("gives the new text for any pair", () => {
    let seed = 7;
    const random = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
    const text = () => Array.from({ length: random(12) }, () => ["a", "b", "", "cd"][random(4)]).join("\n");
    for (let i = 0; i < 500; i++) {
      const [before, after] = [text(), text()];
      expect(apply(before, after)).toBe(after);
    }
  });

  it("replaces the middle whole when the versions share too little", () => {
    const before = Array.from({ length: 800 }, (_, i) => `a${i}\n`).join("");
    const after = Array.from({ length: 800 }, (_, i) => `b${i}\n`).join("");
    expect(apply(before, after)).toBe(after);
  });
});

describe("applying a new version in place", () => {
  it("keeps the cursor with its text and the user's undo history", () => {
    let state = EditorState.create({ doc: "status: open\n\nHello world\n", extensions: [history()] });
    const run = (spec: TransactionSpec) => (state = state.update(spec).state);
    const command = (f: typeof undo) => f({ state, dispatch: (tr) => (state = tr.state) });

    const end = state.doc.toString().indexOf("world") + "world".length;
    run({ changes: { from: end, insert: "!" }, selection: { anchor: end + 1 }, userEvent: "input.type" });
    run(replaceDocument(state, "status: in progress\n\nHello world!\n"));

    expect(state.doc.toString()).toBe("status: in progress\n\nHello world!\n");
    expect(state.sliceDoc(0, state.selection.main.head)).toBe("status: in progress\n\nHello world!");

    command(undo);
    expect(state.doc.toString()).toBe("status: in progress\n\nHello world\n");
    command(redo);
    expect(state.doc.toString()).toBe("status: in progress\n\nHello world!\n");
  });
});
