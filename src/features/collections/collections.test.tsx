// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type CollectionResult, type CollectionSpec } from "../../core/api";
import { CollectionView } from "./CollectionView";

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
