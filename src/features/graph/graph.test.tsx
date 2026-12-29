// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api, type Graph } from "../../core/api";
import { createAppearance } from "../../theme-kit/appearance";
import { AppearanceContext } from "../../theme-kit/ui/useAppearance";
import { GraphView } from "./GraphView";
import { LocalGraph } from "./LocalGraph";
import { nearest, relationText } from "./near";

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
  localStorage.clear();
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

describe("the nearest neighbours", () => {
  const graph: Graph = {
    nodes: [
      ...["me", "strong", "plain", "far", "beyond", "lone"].map((id) => node(id, [])),
      { ...node("gone", []), missing: true },
    ],
    edges: [
      ["me", "strong", "strong", "supports"],
      ["plain", "me", null, null],
      ["me", "gone", null, null],
      ["far", "strong", "weak", "contradicts"],
      ["far", "beyond", null, null],
    ],
  };

  it("keeps the closest within the room there is", () => {
    const names = (g: Graph) => g.nodes.map((n) => n.id);
    expect(names(nearest(graph, "me"))).toEqual(["me", "strong", "plain", "far"]);
    expect(names(nearest(graph, "me", 2))).toEqual(["me", "strong"]);
    expect(names(nearest(graph, "lone"))).toEqual(["lone"]);
    expect(nearest(graph, "nowhere").nodes).toEqual([]);
  });

  it("says how each is connected", () => {
    const said = (id: string) =>
      relationText(
        graph,
        "me",
        graph.nodes.find((n) => n.id === id)!,
      );
    expect(said("strong")).toBe("This supports strong (strong).");
    expect(said("plain")).toBe("Linked with plain.");
    expect(said("far")).toBe("far, through strong.");
  });

  it("asks for nothing while folded, and remembers that", async () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
    const asked = vi.spyOn(api, "graph").mockResolvedValue(graph);
    const first = render(<LocalGraph path="me" />);
    expect(await screen.findByRole("img", { name: "Graph of 4 notes and 3 links" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Nearby" }));
    expect(screen.queryByRole("img")).toBeNull();
    first.unmount();
    asked.mockClear();
    render(<LocalGraph path="me" />);
    await new Promise((done) => setTimeout(done, 20));
    expect(asked).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Nearby" }).getAttribute("aria-expanded")).toBe("false");
  });
});
