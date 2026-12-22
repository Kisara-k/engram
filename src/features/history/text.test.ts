import { describe, expect, it } from "vitest";
import type { ChangeRow } from "../../core/api";
import { describe as inWords, describeRow, followMoves, rowsOf, subject } from "./text";

const row = (id: number, kind: string, target: string, from: string | null): ChangeRow => ({
  id,
  request: null,
  at: "2026-12-22T10:00:00.000Z",
  origin: "user",
  target: { kind, id: target },
  label: "Edit",
  created: false,
  deleted: false,
  moved_from: from,
  undoes: null,
  undone_by: null,
  depends_on: null,
  erased: false,
});

describe("history text", () => {
  it("names what changed", () => {
    expect(subject(row(1, "note", "Ideas/C.md", "Ideas/B.md"))).toBe("Ideas/B to Ideas/C");
    expect(subject(row(1, "folder", "Box", null))).toBe("folder Box");
    expect(subject(row(-1, "setting", "vault_parent", null))).toBe("Default parent folder");
  });

  it("names the note in delete and undo rows", () => {
    const gone = { ...row(1, "note", "Ideas/Sleep.md", null), label: "Delete note", deleted: true };
    expect(inWords(gone)).toBe("Deleted Sleep");
    const back = { ...gone, label: "Undo: Delete note", deleted: false, created: true };
    expect(inWords(back)).toBe("Undid: deleted Sleep");
    const again = { ...gone, label: "Undo: Undo: Delete note" };
    expect(inWords(again)).toBe("Redid: deleted Sleep");
    const unmoved = { ...row(2, "note", "A.md", "B.md"), label: "Undo: Rename note" };
    expect(inWords(unmoved)).toBe("Undid: renamed A to B");
  });

  it("follows the open note through undone moves", () => {
    const moves = [row(1, "note", "B.md", "A.md"), row(2, "folder", "Crate", "Box")];
    expect(followMoves("B.md", moves)).toBe("A.md");
    expect(followMoves("Crate/N.md", moves)).toBe("Box/N.md");
    expect(followMoves("Other.md", moves)).toBe("Other.md");
  });

  it("tells the links added to one note of a request once, with their number", () => {
    const link = (id: number, target: string) => ({ ...row(id, "note", target, null), label: "Link idea" });
    const rows = rowsOf([
      link(5, "Concepts/Memory.md"),
      { ...row(4, "note", "Ideas/A.md", null), created: true },
      link(3, "Concepts/Memory.md"),
      link(2, "Sources/S.md"),
      { ...link(1, "Concepts/Memory.md"), undone_by: 9 },
    ]);
    expect(rows.map((group) => group.map((r) => r.id))).toEqual([[5, 3], [4], [2], [1]]);
    expect(rows.map(describeRow)).toEqual([
      "Added 2 links in Memory",
      "Created A",
      "Added a link in S",
      "Added a link in Memory",
    ]);
  });
});
