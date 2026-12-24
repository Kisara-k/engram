// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../core/api";
import { createAppearance } from "../../theme-kit/appearance";
import { AppearanceContext } from "../../theme-kit/ui/useAppearance";
import { GraphView } from "./GraphView";

const node = (id: string, tags: string[]) => ({
  id,
  name: id,
  kind: "idea",
  tags,
  degree: 0,
  missing: false,
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("graph", () => {
  it("narrows by topic from a panel that opens on demand", async () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
    vi.spyOn(api, "graph").mockResolvedValue({ nodes: [node("a", ["x/y"]), node("b", [])], edges: [] });
    vi.spyOn(api, "tagsTree").mockResolvedValue([{ tag: "x", name: "x", own: 0, count: 1, children: [] }]);
    render(
      <AppearanceContext value={createAppearance({ call: () => Promise.resolve(null) })}>
        <GraphView />
      </AppearanceContext>,
    );
    const toggle = await screen.findByRole("button", { name: "Filters and colours" });
    expect(screen.queryByRole("combobox", { name: "Topic" })).toBeNull();
    fireEvent.click(toggle);
    fireEvent.mouseDown(screen.getByRole("combobox", { name: "Topic" }));
    fireEvent.click(screen.getByRole("option", { name: "x" }));
    expect(screen.getByRole("img", { name: "Graph of 1 note and 0 links" })).toBeTruthy();
  });
});
