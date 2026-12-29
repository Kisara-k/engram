// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type CollectionResult, type CollectionSpec } from "../../core/api";
import { useStore } from "../../core/store";
import { withItems } from "./bulk/board";
import { bulkValue } from "./bulk/dialogs";
import { CollectionView } from "./CollectionView";
import { conditionsOf } from "./quick";
import { linesFor } from "./rows";
import { defaults } from "./state";

const spec: CollectionSpec = {
  kind: "idea",
  topic: null,
  source: null,
  where: [],
  sort: [],
  group: null,
  columns: null,
  limit: null,
};
const result: CollectionResult = {
  columns: [
    { id: "name", label: "Name", type: "built_in", editable: false },
    { id: "importance", label: "Importance", type: "text", editable: true },
  ],
  groups: [
    {
      key: null,
      label: "",
      count: 1,
      rows: [
        {
          item: { path: "Ideas/A.md", name: "A", kind: "idea" },
          cells: [{ type: "text", value: "A" }, null],
        },
      ],
    },
  ],
  total: 1,
};

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

describe("a collection", () => {
  it("asks with the kind's default order, edits a cell and remembers the layout", async () => {
    const query = vi.spyOn(api, "collectionQuery").mockResolvedValue(result);
    vi.spyOn(api, "propertiesCatalogue").mockResolvedValue([]);
    render(<CollectionView spec={spec} title="Ideas" />);
    const name = await screen.findByText("A").then((el) => el.closest("td")!);
    expect(query.mock.calls[0][0].sort.map((s) => s.property)).toEqual(["importance", "created"]);

    fireEvent.keyDown(name, { key: "ArrowRight" });
    const cell = document.querySelectorAll("td")[1];
    expect(document.activeElement).toBe(cell);
    fireEvent.keyDown(cell, { key: "Enter" });
    expect(screen.getByRole("combobox", { name: "Importance of A" })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Cards" }));
    expect(JSON.parse(localStorage.getItem("engram.collection.idea")!).layout).toBe("cards");
    expect(screen.queryByRole("grid")).toBeNull();
  });
});

const many = (n: number): CollectionResult => ({
  ...result,
  groups: [
    {
      key: null,
      label: "",
      count: n,
      rows: Array.from({ length: n }, (_, i) => ({
        item: { path: `Ideas/I${i}.md`, name: `I${i}`, kind: "idea" },
        cells: [{ type: "text" as const, value: `I${i}` }, null],
      })),
    },
  ],
  total: n,
});

async function shown(n: number) {
  vi.spyOn(api, "collectionQuery").mockResolvedValue(many(n));
  vi.spyOn(api, "propertiesCatalogue").mockResolvedValue([]);
  const openPeek = vi.fn(async () => {});
  const open = vi.fn(async () => {});
  useStore.setState({ flushAll: async () => {}, refresh: async () => {}, openPeek, open, toasts: [] });
  render(<CollectionView spec={spec} title="Ideas" />);
  await screen.findByText("I0");
  return { openPeek, open };
}
const cell = (name: string) => screen.getByText(name).closest("td")!;
const chosen = () =>
  [...document.querySelectorAll('tr[aria-selected="true"]')].map((tr) => tr.querySelector("td")!.textContent);

describe("a selection", () => {
  it("is made with the pointer, and a plain click and a double click open as before", async () => {
    const { openPeek, open } = await shown(6);
    fireEvent.click(cell("I1"), { ctrlKey: true });
    fireEvent.click(cell("I3"), { shiftKey: true });
    expect(chosen()).toEqual(["I1", "I2", "I3"]);
    fireEvent.click(cell("I5"), { ctrlKey: true });
    fireEvent.click(cell("I2"), { ctrlKey: true });
    expect(chosen()).toEqual(["I1", "I3", "I5"]);
    fireEvent.click(screen.getByRole("checkbox", { name: "Select I0" }));
    expect(screen.getByText("4 selected")).toBeTruthy();
    expect(openPeek).not.toHaveBeenCalled();
    fireEvent.click(cell("I4"));
    expect(openPeek).toHaveBeenCalledWith("Ideas/I4.md");
    fireEvent.doubleClick(cell("I4"));
    expect(open).toHaveBeenCalledWith("Ideas/I4.md");
    expect(chosen()).toHaveLength(4);
  });

  it("is made with the keyboard, and Escape clears it but not while a cell is edited", async () => {
    await shown(5);
    fireEvent.keyDown(cell("I0"), { key: "ArrowDown" });
    fireEvent.keyDown(cell("I1"), { key: "ArrowDown", shiftKey: true });
    fireEvent.keyDown(cell("I2"), { key: "ArrowDown", shiftKey: true });
    expect(chosen()).toEqual(["I1", "I2", "I3"]);
    fireEvent.keyDown(cell("I2"), { key: " " });
    expect(chosen()).toEqual(["I1", "I3"]);
    fireEvent.keyDown(cell("I3"), { key: "a", ctrlKey: true });
    expect(chosen()).toHaveLength(5);
    const importance = cell("I3").nextElementSibling!;
    fireEvent.keyDown(importance, { key: "Enter" });
    fireEvent.keyDown(screen.getByRole("combobox", { name: "Importance of I3" }), { key: "Escape" });
    expect(chosen()).toHaveLength(5);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(chosen()).toEqual([]);
    expect(screen.queryByRole("toolbar", { name: "Selected items" })).toBeNull();
  });

  it("changes all its items in one step with one Undo", async () => {
    await shown(4);
    const bulk = vi
      .spyOn(api, "bulkChange")
      .mockResolvedValue({ changed: 2, request: 9, board: null, stopped: null });
    fireEvent.click(cell("I0"), { ctrlKey: true });
    fireEvent.click(cell("I2"), { ctrlKey: true });
    const paths = ["Ideas/I0.md", "Ideas/I2.md"];

    const bar = within(screen.getByRole("toolbar", { name: "Selected items" }));
    fireEvent.click(bar.getByRole("button", { name: "Importance" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "High" }));
    await vi.waitFor(() =>
      expect(bulk).toHaveBeenCalledWith(paths, {
        do: "property",
        key: "importance",
        value: { type: "text", value: "high" },
      }),
    );
    await vi.waitFor(() => expect(useStore.getState().toasts).toHaveLength(1));
    const [toast] = useStore.getState().toasts;
    expect([toast.text, toast.action?.label]).toEqual(["Importance is now High for 2 items.", "Undo"]);
    const rows = vi.spyOn(api, "historyChanges").mockResolvedValue([]);
    toast.action!.run();
    await vi.waitFor(() => expect(rows).toHaveBeenCalledWith({ request: 9 }));

    fireEvent.click(screen.getByRole("button", { name: "Topic" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Add a topic" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Topic" }), { target: { value: "#Deep work" } });
    bulk.mockRejectedValueOnce({ kind: "invalid", message: "No item was changed." });
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    expect((await screen.findByRole("alert")).textContent).toBe("No item was changed.");
    fireEvent.click(screen.getByRole("button", { name: "Add" }));
    await vi.waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(bulk).toHaveBeenLastCalledWith(paths, { do: "add_topic", topic: "Deep-work" });

    fireEvent.click(screen.getByRole("button", { name: "Move to trash" }));
    await vi.waitFor(() => expect(bulk).toHaveBeenLastCalledWith(paths, { do: "trash" }));
  });

  it("works on cards", async () => {
    const { openPeek } = await shown(4);
    fireEvent.click(screen.getByRole("button", { name: "Cards" }));
    fireEvent.click(screen.getByRole("button", { name: "I1" }), { ctrlKey: true });
    fireEvent.click(screen.getByRole("button", { name: "I3" }), { shiftKey: true });
    expect(screen.getByText("3 selected")).toBeTruthy();
    expect(openPeek).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "I1" }));
    expect(openPeek).toHaveBeenCalledWith("Ideas/I1.md");
  });
});

describe("a long collection", () => {
  it("draws a part of its rows, keeps the focused one, and selects all of them", async () => {
    await shown(5000);
    const drawn = () => document.querySelectorAll("tr[data-line]").length;
    expect(drawn()).toBeLessThan(80);
    const box = document.querySelector<HTMLElement>(".table-scroll")!;
    box.scrollTop = 32 * 3000;
    fireEvent.scroll(box);
    await screen.findByText("I3000");
    expect(screen.queryByText("I100")).toBeNull();
    // Where the keyboard was is still there.
    expect(cell("I0").tabIndex).toBe(0);
    expect(drawn()).toBeLessThan(80);
    fireEvent.keyDown(document.body, { key: "a", ctrlKey: true });
    expect(screen.getByText("5000 selected")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Cards" }));
    expect(document.querySelectorAll(".item-card")).toHaveLength(150);
  });

  it("leaves gaps as high as the rows it left out", () => {
    const lines = linesFor(() => 10, 1000, { top: 5000, height: 100 }, 0);
    const gaps = lines.flatMap((l) => ("gap" in l ? [l.gap] : []));
    expect(lines[0]).toEqual({ at: 0 });
    expect(gaps.reduce((a, b) => a + b, 0) + (lines.length - gaps.length) * 10).toBe(10_000);
    expect(lines.length).toBeLessThan(45);
    // Shorter than where it was scrolled to.
    expect(
      linesFor(() => 10, 160, { top: 5000, height: 100 }, 0).some((l) => "at" in l && l.at === 159),
    ).toBe(true);
  });
});

describe("what a collection leaves out", () => {
  it("asks for the quick filters that are on and leaves out what was replaced", async () => {
    const query = vi.spyOn(api, "collectionQuery").mockResolvedValue(result);
    vi.spyOn(api, "propertiesCatalogue").mockResolvedValue([
      { key: "superseded_by", type: "text", count: 1, used_by: ["idea"] },
    ]);
    const asked = () => query.mock.lastCall![0].where.map((c) => `${c.property} ${c.op}`);
    render(<CollectionView spec={spec} title="Ideas" />);
    fireEvent.click(await screen.findByRole("button", { name: "Several sources" }));
    await vi.waitFor(() => expect(asked()).toEqual(["independent_sources gt", "superseded_by empty"]));
    fireEvent.click(screen.getByRole("button", { name: "Show replaced" }));
    await vi.waitFor(() => expect(asked()).toEqual(["independent_sources gt"]));
    expect(screen.getByRole("button", { name: "Show replaced" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("means the month it is looked at, and leaves other kinds alone", () => {
    const on = { ...defaults(spec), quick: ["added"] };
    const value = { type: "date", value: "2026-12-31" };
    expect(conditionsOf(spec, on, new Date(2027, 0, 5))[0]).toEqual({
      property: "created",
      op: "after",
      value,
    });
    const sources = { ...spec, kind: "source" };
    expect(conditionsOf(sources, defaults(sources))).toEqual([]);
    const own = [{ property: "superseded_by", op: "not_empty" as const, value: null }];
    expect(conditionsOf(spec, { ...defaults(spec), where: own })).toEqual(own);
  });
});

describe("values and boards for many items", () => {
  it("reads a list between commas but not inside links", () => {
    expect(bulkValue("list", "a, [[B, C]], d,")).toEqual({ type: "list", value: ["a", "[[B, C]]", "d"] });
    expect(bulkValue("number", "4")).toEqual({ type: "number", value: 4 });
  });

  it("puts a block of cards under what the board holds, each item once", () => {
    const held = { id: "x", type: "file", file: "a.md", x: 10, y: 20, width: 100, height: 50 };
    const { doc, added } = withItems({ nodes: [held], edges: [] }, ["a.md", "b.md", "c.md", "d.md"]);
    expect(added).toEqual(["b.md", "c.md", "d.md"]);
    expect(doc.nodes.slice(1).map((n) => [n.x, n.y])).toEqual([
      [10, 110],
      [330, 110],
      [10, 370],
    ]);
  });
});
