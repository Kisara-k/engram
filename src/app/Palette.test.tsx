// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { api, type ChangeRow, type NoteMeta } from "../core/api";
import { useStore } from "../core/store";
import { Palette } from "./Palette";
import { currentToasts } from "../theme-kit/ui/toast";

const note = (name: string, kind: string): NoteMeta => ({
  path: `${name}.md`,
  name,
  folder: "",
  kind,
  mtime: 1,
  words: 0,
  tags: [],
  aliases: [],
  excerpt: "",
  item: true,
});

const initial = useStore.getState();
beforeEach(() => {
  localStorage.clear();
  vi.spyOn(api, "search").mockResolvedValue([]);
  vi.spyOn(api, "librarySearch").mockResolvedValue([]);
  const notes = [note("Sleep", "idea"), note("Sleep diary", "note")];
  useStore.setState(
    { ...initial, paletteOpen: true, listing: { notes, folders: [], tags: [], files: [] } },
    true,
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const field = () => screen.getByRole("combobox");
const type = (value: string) => fireEvent.change(field(), { target: { value } });
const key = (name: string, more = {}) => fireEvent.keyDown(field(), { key: name, ...more });
const options = () => screen.getAllByRole("option").map((o) => o.textContent);
const pressed = () => document.querySelector('.palette-filters [aria-pressed="true"]')?.textContent;

describe("Find or ask", () => {
  it("narrows with Tab and by typing the kind, and shows everything again", () => {
    render(<Palette />);
    expect(pressed()).toBe("All");
    key("Tab");
    expect(pressed()).toBe("Ideas");
    expect(options()).toEqual(["Sleep"]);
    key("Backspace");
    expect(pressed()).toBe("All");
    type("note: sleep");
    expect(pressed()).toBe("Notes");
    expect(options()[0]).toBe("Sleep diary");
    key("Tab", { shiftKey: true });
    expect((field() as HTMLInputElement).value).toBe("sleep");
    expect(pressed()).toBe("Ideas");
  });

  it("opens beside the page with Ctrl+Enter, as a page with Enter", async () => {
    render(<Palette />);
    type("sleep");
    key("Enter", { ctrlKey: true });
    await waitFor(() => expect(useStore.getState().peek).toEqual({ path: "Sleep.md" }));
    expect(useStore.getState().paletteOpen).toBe(false);
    key("Enter");
    await waitFor(() => expect(useStore.getState().currentPath()).toBe("Sleep.md"));
  });

  it("opens a source text at the paragraph of the match", async () => {
    const found = { path: "Library/T.md", name: "T", kind: "source-text", snippet: "deep rest", block: "p7" };
    vi.spyOn(api, "librarySearch").mockResolvedValue([{ ...found, matched: "text", all_words: true }]);
    render(<Palette />);
    type("deep rest");
    fireEvent.click(await screen.findByText("deep rest"));
    await waitFor(() =>
      expect(useStore.getState().place).toEqual({ at: "item", path: "Library/T.md", anchor: "^p7" }),
    );
  });

  it("takes the last change back with everything made together with it", async () => {
    const row = (id: number, more: Partial<ChangeRow>): ChangeRow => ({
      id,
      request: null,
      at: `2026-12-29T10:00:0${id}Z`,
      origin: "user",
      target: { kind: "note", id: "Sleep.md" },
      label: "Edit",
      created: false,
      deleted: false,
      moved_from: null,
      undoes: null,
      undone_by: null,
      depends_on: null,
      erased: false,
      ...more,
    });
    const rows = [
      row(5, { undoes: 4 }),
      row(4, { undone_by: 5 }),
      row(3, { request: 8 }),
      row(2, { request: 8 }),
    ];
    vi.spyOn(api, "historyChanges").mockImplementation((query) =>
      Promise.resolve(query.request ? rows.filter((r) => r.request === query.request) : rows),
    );
    vi.spyOn(api, "list").mockResolvedValue(useStore.getState().listing);
    vi.spyOn(api, "start").mockRejectedValue(new Error("not here"));
    const undo = vi
      .spyOn(api, "historyUndoRequest")
      .mockResolvedValue({ request: 9, undone: [2, 3], conflicts: [] });
    render(<Palette />);
    type("undo");
    key("Enter");
    await waitFor(() => expect(undo).toHaveBeenCalledWith(8));
    await waitFor(() =>
      expect(currentToasts().map((t) => t.text)).toContain("Undone: 2 changes made together."),
    );
  });
});
