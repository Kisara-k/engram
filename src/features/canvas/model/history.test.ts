import { describe, expect, it } from "vitest";
import { commit, createUndoStack, redo, undo } from "./history";

describe("undo stack", () => {
  it("walks the same states back and forth", () => {
    let stack = createUndoStack({ v: 0 });
    const states = [stack.present, { v: 1 }, { v: 2 }, { v: 3 }];
    for (const [i, state] of states.slice(1).entries()) stack = commit(stack, state, `step ${i + 1}`);
    const seen = [];
    let back = undo(stack);
    while (back) {
      stack = back.stack;
      seen.push([back.label, stack.present]);
      back = undo(stack);
    }
    expect(seen).toEqual([
      ["step 3", states[2]],
      ["step 2", states[1]],
      ["step 1", states[0]],
    ]);
    for (let i = 1; i < states.length; i++) {
      const forward = redo(stack)!;
      expect(forward.label).toBe(`step ${i}`);
      stack = forward.stack;
      expect(stack.present).toBe(states[i]);
    }
    expect(redo(stack)).toBeNull();
  });

  it("ignores unchanged states, drops redo on a new gesture and keeps a limit", () => {
    let stack = createUndoStack(0);
    expect(commit(stack, 0, "nothing")).toBe(stack);
    stack = commit(commit(stack, 1, "a", 2), 2, "b", 2);
    stack = commit(undo(stack)!.stack, 3, "c", 2);
    expect(stack.future).toEqual([]);
    expect(commit(stack, 4, "d", 2).past.map((s) => s.label)).toEqual(["c", "d"]);
  });
});
