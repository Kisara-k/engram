// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type ItemRef, type TagNode } from "../../core/api";
import { useStore } from "../../core/store";
import { type Alike, alikeTopics } from "./alike";
import { TagsPane } from "./TagsPane";
import { currentToasts } from "../../theme-kit/ui/toast";

const tree: TagNode[] = [
  {
    tag: "a",
    name: "a",
    own: 0,
    count: 2,
    children: [{ tag: "a/b", name: "b", own: 2, count: 2, children: [] }],
  },
];

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const node = (tag: string, count: number, children: TagNode[] = []): TagNode => ({
  tag,
  name: tag.slice(tag.lastIndexOf("/") + 1),
  own: count,
  count,
  children,
});
const item = (name: string): ItemRef => ({ path: `Ideas/${name}.md`, name, kind: "idea" });
const names = (pairs: Alike[]) => pairs.map((p) => `${p.node.tag} > ${p.into.tag}`);

function shown(nodes = tree) {
  vi.spyOn(api, "tagsTree").mockResolvedValue(nodes);
  useStore.setState({ flushAll: async () => {}, refresh: async () => {} });
  const preview = vi
    .spyOn(api, "tagRenamePreview")
    .mockResolvedValue({ items: [item("One"), item("Two")], joins: false });
  const rename = vi.spyOn(api, "tagRename").mockResolvedValue({ notes: 2, request: 7 });
  render(<TagsPane />);
  return { preview, rename };
}
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const press = async (name: string) => {
  await vi.waitFor(() => expect(button(name).disabled).toBe(false));
  fireEvent.click(button(name));
};

describe("topics", () => {
  it("opens levels by keyboard, names what changes before renaming and offers Undo", async () => {
    const { rename } = shown();
    const a = await screen.findByRole("treeitem", { name: "a, 2" });
    fireEvent.keyDown(a, { key: "ArrowRight" });
    fireEvent.keyDown(screen.getByRole("treeitem", { name: "b, 2" }), { key: "F2" });
    expect(button("Rename").disabled).toBe(true);
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "c" } });
    await screen.findByText(/2 items will change and carry #c/);
    expect(screen.getByText("Two")).toBeTruthy();
    await press("Rename");
    await vi.waitFor(() => expect(currentToasts().at(-1)?.undo).toBeDefined());
    expect(rename).toHaveBeenCalledWith("a/b", "c");
  });

  it("nests from the row's menu, and to the top level again", async () => {
    const { preview, rename } = shown([node("a", 2, [node("a/b", 2)]), node("c", 1)]);
    fireEvent.contextMenu(await screen.findByRole("treeitem", { name: "a, 2" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Nest under another topic" }));
    fireEvent.change(screen.getByRole("combobox", { name: "Under" }), { target: { value: "a/b" } });
    // Not under itself.
    await new Promise((done) => setTimeout(done, 200));
    expect(preview).not.toHaveBeenCalledWith("a", "a/b/a");
    fireEvent.change(screen.getByRole("combobox", { name: "Under" }), { target: { value: "c" } });
    await press("Nest");
    await vi.waitFor(() => expect(rename).toHaveBeenCalledWith("a", "c/a"));
    await vi.waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    fireEvent.keyDown(screen.getByRole("treeitem", { name: "a, 2" }), { key: "ArrowRight" });
    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "b, 2" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Nest under another topic" }));
    await press("Nest");
    await vi.waitFor(() => expect(rename).toHaveBeenCalledWith("a/b", "b"));
  });

  it("nests a topic dragged onto another, after the preview", async () => {
    const { rename } = shown([node("a", 2), node("c", 1)]);
    const a = await screen.findByRole("treeitem", { name: "a, 2" });
    const c = screen.getByRole("treeitem", { name: "c, 1" });
    document.elementFromPoint = () => c;
    fireEvent.pointerDown(a, { button: 0, clientX: 0, clientY: 0 });
    fireEvent.pointerMove(window, { clientX: 0, clientY: 40 });
    expect(c.className).toContain("drop");
    fireEvent.pointerUp(window);
    expect(c.className).not.toContain("drop");
    expect(rename).not.toHaveBeenCalled();
    await press("Nest");
    await vi.waitFor(() => expect(rename).toHaveBeenCalledWith("a", "c/a"));
  });

  it("offers to merge what looks the same, and remembers what is not", async () => {
    const pair = [node("habit", 5), node("habits", 1)];
    const { preview } = shown(pair);
    await screen.findByText("#habits and #habit look the same.");
    fireEvent.click(button("Merge #habits and #habit"));
    await vi.waitFor(() => expect(preview).toHaveBeenCalledWith("habits", "habit"));
    fireEvent.click(button("Cancel"));
    fireEvent.click(button("#habits and #habit are not the same"));
    expect(screen.queryByText(/look the same/)).toBeNull();
    cleanup();
    shown(pair);
    await screen.findByRole("treeitem", { name: "habits, 1" });
    expect(screen.queryByText(/look the same/)).toBeNull();
  });

  it("finds hyphens, plurals and one wrong letter, and leaves other words apart", () => {
    const none = new Set<string>();
    expect(
      names(
        alikeTopics(
          [
            node("note-taking", 3),
            node("notetaking", 1),
            node("theory", 1),
            node("theories", 4),
            node("pyschology", 1),
            node("psychology", 9, [node("psychology/memory", 2), node("psychology/memmory", 1)]),
          ],
          none,
        ),
      ),
    ).toEqual([
      "pyschology > psychology",
      "theory > theories",
      "notetaking > note-taking",
      "psychology/memmory > psychology/memory",
    ]);
    const apart = ["cat", "car", "2024", "2025", "chapter1", "chapter2", "stress", "news", "new", "focus"];
    expect(
      alikeTopics(
        apart.map((tag) => node(tag, 1)),
        none,
      ),
    ).toEqual([]);
  });
});
