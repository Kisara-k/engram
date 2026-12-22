// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type TagNode } from "../../core/api";
import { useStore } from "../../core/store";
import { TagsPane } from "./TagsPane";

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
});

describe("topics", () => {
  it("opens levels by keyboard, says the count before renaming and offers Undo", async () => {
    vi.spyOn(api, "tagsTree").mockResolvedValue(tree);
    const rename = vi.spyOn(api, "tagRename").mockResolvedValue({ notes: 2, request: 7 });
    useStore.setState({ flushAll: async () => {}, refresh: async () => {}, toasts: [] });
    render(<TagsPane />);
    const a = await screen.findByRole("treeitem", { name: "a, 2" });
    fireEvent.keyDown(a, { key: "ArrowRight" });
    fireEvent.keyDown(screen.getByRole("treeitem", { name: "b, 2" }), { key: "F2" });
    expect(screen.getByText(/2 notes will change/)).toBeTruthy();
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "c" } });
    fireEvent.click(screen.getByRole("button", { name: "Rename" }));
    await vi.waitFor(() => expect(useStore.getState().toasts[0]?.action?.label).toBe("Undo"));
    expect(rename).toHaveBeenCalledWith("a/b", "c");
  });
});
