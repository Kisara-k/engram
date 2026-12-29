// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { contains, parseCanvas, serializeCanvas, type CanvasDoc } from "../model";
import { directionOf, outermost, placed, reverse, setDirection, webAddress } from "./actions";
import type { CanvasApi, CanvasSources, Selection } from "./types";
import { useCanvasTools } from "./useCanvasTools";

const start = parseCanvas(
  serializeCanvas({
    nodes: [
      { id: "a", type: "text", x: 0, y: 0, width: 100, height: 60, text: "An idea" },
      { id: "b", type: "text", x: 200, y: 40, width: 100, height: 60, text: "two" },
      { id: "c", type: "text", x: 500, y: 100, width: 100, height: 60, text: "three" },
      { id: "n", type: "file", x: 0, y: 300, width: 200, height: 100, file: "Ideas/Seed.md" },
    ],
    edges: [{ id: "e", fromNode: "a", toNode: "b" }],
  }),
);

afterEach(cleanup);

/** The tools over a board held in state, with each edit recorded. */
function mount(
  options: {
    cards?: string[];
    lines?: string[];
    locked?: boolean;
    sources?: CanvasSources;
  } = {},
) {
  const saved: { label: string; doc: CanvasDoc }[] = [];
  const spies = { undo: vi.fn(), editText: vi.fn(), toggleSnap: vi.fn(), show: vi.fn() };
  let present = start;

  function Board() {
    const [doc, setDoc] = useState(start);
    const [selection, select] = useState<Selection>({
      nodes: new Set(options.cards),
      edges: new Set(options.lines),
    });
    const api: CanvasApi = {
      doc,
      current: () => present,
      selection,
      locked: !!options.locked,
      readOnly: !!options.locked,
      readOnlyFixed: false,
      canUndo: true,
      canRedo: false,
      snap: { grid: true, cards: true },
      sources: options.sources ?? {},
      edit: (next, label) => {
        if (next === present) return;
        present = next;
        saved.push({ label, doc: next });
        setDoc(next);
      },
      select: (nodes, edges = []) => select({ nodes: new Set(nodes), edges: new Set(edges) }),
      view: () => ({ x: 0, y: 0, width: 1200, height: 1200 }),
      toBoard: () => ({ x: 1000, y: 1000 }),
      focus: () => {},
      fit: () => {},
      redo: () => {},
      remove: () => {},
      duplicate: () => {},
      toggleReadOnly: () => {},
      openNote: () => {},
      openLink: () => {},
      ...spies,
    };
    const tools = useCanvasTools(api);
    return (
      <div
        className="canvas-surface"
        data-testid="board"
        tabIndex={-1}
        onKeyDown={(e) => tools.onKeyDown(e)}
        onContextMenu={tools.onContextMenu}
      >
        {tools.toolbar}
        {tools.overlays}
      </div>
    );
  }

  render(<Board />);
  const board = screen.getByTestId("board");
  return {
    saved,
    spies,
    board,
    last: () => saved[saved.length - 1],
    newest: () => present.nodes[present.nodes.length - 1],
    card: (id: string) => present.nodes.find((n) => n.id === id)!,
    press: (key: string, extra: object = {}) => fireEvent.keyDown(board, { key, ...extra }),
    menu: () => fireEvent.contextMenu(board),
    menuByKey: () => fireEvent.keyDown(board, { key: "F10", shiftKey: true }),
  };
}

const click = (name: string) =>
  fireEvent.click(screen.getByRole(/^Snap|^Read/.test(name) ? "menuitemcheckbox" : "menuitem", { name }));
const radio = (name: string) => fireEvent.click(screen.getByRole("menuitemradio", { name }));
const button = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

describe("adding cards", () => {
  it("adds a text card by toolbar, key and menu, each as one labelled edit that starts typing", () => {
    const t = mount();
    button("Add text card");
    t.press("t");
    t.menu();
    click("Add text card");
    expect(t.saved.map((s) => s.label)).toEqual(["Add card", "Add card", "Add card"]);
    expect(t.spies.editText).toHaveBeenCalledTimes(3);
    // At the middle, moved to free space; from the menu, where it was opened.
    const [first, second, third] = t.saved[2].doc.nodes.slice(-3);
    expect(second.x >= first.x + first.width || second.y >= first.y + first.height).toBe(true);
    expect([third.x, third.y]).toEqual([880, 940]);
  });

  it("moves the board to a new card only when it had no room in view", () => {
    const t = mount();
    while (t.spies.show.mock.calls.length === 0 && t.saved.length < 50) {
      t.press("t");
      const inside = contains({ x: 0, y: 0, width: 1200, height: 1200 }, t.newest());
      expect(t.spies.show.mock.calls.length).toBe(inside ? 0 : 1);
    }
    expect(t.saved.length).toBeGreaterThan(5);
    expect(t.spies.show).toHaveBeenCalledWith(t.newest());
  });

  it("adds what the pickers return, and nothing on cancel or failure", async () => {
    const pickNote = vi.fn<() => Promise<string | null>>(async () => "Ideas/Seed.md");
    const pickImage = vi.fn(async () => "Attachments/x.png");
    const t = mount({ sources: { pickNote, pickImage } });
    button("Add note");
    await waitFor(() => expect(t.saved).toHaveLength(1));
    expect(t.last().label).toBe("Add note card");
    expect(t.newest()).toMatchObject({ type: "file", file: "Ideas/Seed.md" });
    t.press("i");
    await waitFor(() => expect(t.saved).toHaveLength(2));
    expect(t.last().label).toBe("Add image card");
    pickNote.mockResolvedValueOnce(null);
    t.press("n");
    pickNote.mockRejectedValueOnce(new Error("no index"));
    t.press("n");
    expect((await screen.findByRole("alert")).textContent).toContain("No note was added: no index");
    expect(t.saved).toHaveLength(2);
  });

  it("offers no picker actions without pickers", () => {
    mount();
    expect(screen.queryByRole("button", { name: "Add note" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Add image" })).toBeNull();
  });

  it("adds a link from a typed address and refuses another scheme", async () => {
    const t = mount();
    const enter = (value: string) => {
      t.press("l");
      const field = screen.getByLabelText("Web address");
      fireEvent.change(field, { target: { value } });
      fireEvent.submit(field.closest("form")!);
    };
    enter("example.org/page");
    await waitFor(() => expect(t.saved).toHaveLength(1));
    expect(t.last().label).toBe("Add link card");
    expect(t.newest()).toMatchObject({ type: "link", url: "https://example.org/page" });
    enter("javascript:alert(1)");
    expect((await screen.findByRole("alert")).textContent).toContain("Not a web address");
    expect(t.saved).toHaveLength(1);
  });
});

describe("groups, colours and layout", () => {
  it("groups the selection and opens its name", () => {
    const t = mount({ cards: ["a", "b"] });
    t.press("g");
    expect(t.last().label).toBe("Group 2 cards");
    expect(t.last().doc.nodes[0].type).toBe("group");
    expect(t.spies.editText).toHaveBeenCalledWith(t.last().doc.nodes[0].id);
  });

  it("adds an empty group with nothing selected", () => {
    const t = mount();
    button("Add group");
    expect(t.last().label).toBe("Add group");
    expect(t.last().doc.nodes[0]).toMatchObject({ type: "group", width: 400 });
  });

  it("colours cards and connections with the six presets and takes the colour off", () => {
    const t = mount({ cards: ["a"], lines: ["e"] });
    button("Colour");
    expect(screen.getAllByRole("menuitemradio")).toHaveLength(7);
    radio("Green");
    expect(t.last().label).toBe("Colour card and connection");
    expect(t.card("a").color).toBe("4");
    expect(t.last().doc.edges[0].color).toBe("4");
    t.press("c");
    radio("No colour");
    expect(t.card("a").color).toBeUndefined();
    expect(t.saved).toHaveLength(2);
  });

  it("aligns, spaces and arranges, and offers each only with enough cards", () => {
    const t = mount({ cards: ["a", "b", "c"] });
    const run = (name: string) => {
      button("Align and arrange");
      click(name);
    };
    run("Align top");
    expect([t.card("a").y, t.card("b").y, t.card("c").y]).toEqual([0, 0, 0]);
    run("Space evenly across");
    expect(t.card("b").x).toBe(250);
    run("Arrange in a column");
    expect([t.card("a").x, t.card("b").x, t.card("c").x]).toEqual([0, 0, 0]);
    expect(t.saved.map((s) => s.label)).toEqual(["Align 3 cards", "Distribute 3 cards", "Arrange 3 cards"]);
  });

  it("moves a selected group with what is in it, not out of it", () => {
    const t = mount({ cards: ["a", "b", "c"] });
    t.press("g");
    const group = t.newest().type === "group" ? t.newest() : t.last().doc.nodes[0];
    cleanup();
    const board = t.last().doc;
    const all = new Set(board.nodes.map((n) => n.id));
    expect([...outermost(board, all)]).toEqual([group.id, "n"]);
  });

  it("does not space two cards", () => {
    mount({ cards: ["a", "b"] });
    button("Align and arrange");
    expect(
      (screen.getByRole("menuitem", { name: "Space evenly across" }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });
});

describe("connections and notes", () => {
  it("sets the arrows and reverses a connection", () => {
    const t = mount({ lines: ["e"] });
    t.menuByKey();
    expect(screen.getByRole("menuitemradio", { name: "Arrow one way" }).getAttribute("aria-checked")).toBe(
      "true",
    );
    radio("Arrows both ways");
    t.menuByKey();
    radio("No arrows");
    t.menuByKey();
    click("Reverse direction");
    expect(t.saved.map((s) => s.label)).toEqual([
      "Change connection direction",
      "Change connection direction",
      "Reverse connection",
    ]);
    expect(t.last().doc.edges[0]).toEqual({ id: "e", fromNode: "b", toNode: "a", toEnd: "none" });
  });

  it("connects two selected cards once", () => {
    const t = mount({ cards: ["b", "c"] });
    t.menuByKey();
    click("Connect cards");
    expect(t.last().label).toBe("Connect cards");
    expect(t.last().doc.edges).toHaveLength(2);
    t.menuByKey();
    click("Connect cards");
    expect(t.saved).toHaveLength(1);
  });

  it("turns a text card into a note", async () => {
    const createNote = vi.fn(async () => "Ideas/An idea.md");
    const t = mount({ cards: ["a"], sources: { createNote } });
    t.menuByKey();
    click("Convert to note");
    await waitFor(() => expect(t.saved).toHaveLength(1));
    expect(createNote).toHaveBeenCalledWith("An idea");
    expect(t.last().label).toBe("Convert card to note");
    expect(t.card("a")).toMatchObject({ type: "file", file: "Ideas/An idea.md" });
    expect(t.card("a").text).toBeUndefined();
  });

  it("narrows a note card to a heading and back", async () => {
    const headingsOf = vi.fn(async () => ["Why it works"]);
    const t = mount({ cards: ["n"], sources: { headingsOf } });
    t.menuByKey();
    click("Show heading");
    fireEvent.click(await screen.findByRole("menuitemradio", { name: "Why it works" }));
    expect(t.card("n").subpath).toBe("#Why it works");
    expect(t.last().label).toBe("Narrow card to heading");
    t.menuByKey();
    click("Show heading");
    fireEvent.click(await screen.findByRole("menuitemradio", { name: "Whole note" }));
    expect(t.card("n").subpath).toBeUndefined();
    expect(t.last().label).toBe("Show whole note");
  });
});

describe("the menu and read only", () => {
  it("moves with the arrows, goes into and out of a list, and closes with Escape", async () => {
    const t = mount({ cards: ["a"] });
    t.menuByKey();
    const menu = screen.getByRole("menu", { name: "Selection" });
    const focused = () => document.activeElement!.textContent;
    expect(focused()).toContain("Edit text");
    fireEvent.keyDown(menu, { key: "ArrowUp" });
    expect(focused()).toContain("Zoom to selection");
    fireEvent.keyDown(menu, { key: "Home" });
    fireEvent.keyDown(menu, { key: "ArrowDown" });
    expect(focused()).toContain("Colour");
    fireEvent.keyDown(menu, { key: "ArrowRight" });
    expect((await screen.findByRole("menu", { name: "Colour" })).textContent).toContain("Purple");
    await waitFor(() => expect(focused()).toContain("No colour"));
    fireEvent.keyDown(menu, { key: "Escape" });
    screen.getByRole("menu", { name: "Selection" });
    fireEvent.keyDown(menu, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(t.saved).toHaveLength(0);
  });

  it("switches snapping from the toolbar and the menu", () => {
    const t = mount();
    button("Snap to grid");
    t.menu();
    click("Snap to cards");
    expect(t.spies.toggleSnap.mock.calls).toEqual([["grid"], ["cards"]]);
  });

  it("changes nothing when read only", () => {
    const t = mount({ cards: ["a", "b"], locked: true });
    t.press("t");
    t.press("g");
    t.menuByKey();
    expect(screen.queryByRole("menuitem", { name: "Delete" })).toBeNull();
    expect(screen.queryByRole("menuitem", { name: "Colour" })).toBeNull();
    expect((screen.getByRole("button", { name: "Add text card" }) as HTMLButtonElement).disabled).toBe(true);
    expect(t.saved).toHaveLength(0);
  });
});

describe("pure changes", () => {
  it("reads and writes connection ends with the format's defaults left out", () => {
    expect(directionOf(start.edges[0])).toBe("one");
    const both = setDirection(start, ["e"], "both");
    expect(both.edges[0]).toMatchObject({ fromEnd: "arrow" });
    expect(Object.keys(setDirection(both, ["e"], "one").edges[0])).toEqual(["id", "fromNode", "toNode"]);
    expect(reverse(start, ["gone"])).toBe(start);
  });

  it("takes only web addresses", () => {
    expect(webAddress(" http://localhost:3000 ")).toBe("http://localhost:3000");
    expect(webAddress("example.org:8080/a")).toBe("https://example.org:8080/a");
    for (const bad of ["", "two words", "file:///c:/x", "javascript:alert(1)", "nodot"])
      expect(webAddress(bad)).toBeNull();
  });

  it("keeps new cards in view, off each other, until there is no room", () => {
    const view = { x: 0, y: 0, width: 900, height: 600 };
    let board: CanvasDoc = { nodes: [], edges: [] };
    const add = (at = { x: 450, y: 300 }) => {
      const card = placed(board, "note", at, {}, `n${board.nodes.length}`, view);
      const clash = board.nodes.some(
        (n) =>
          card.x < n.x + n.width &&
          n.x < card.x + card.width &&
          card.y < n.y + n.height &&
          n.y < card.y + card.height,
      );
      expect(clash).toBe(false);
      board = { ...board, nodes: [...board.nodes, card] };
      return card;
    };
    for (let i = 0; i < 3; i++) expect(contains(view, add())).toBe(true);
    // Wanted at the lower edge, where the toolbar is: moved up only as far as needed.
    board = { nodes: [], edges: [] };
    expect(add({ x: 450, y: 590 })).toMatchObject({ x: 320, y: 380 });
    for (let i = 0; i < 9; i++) add();
    expect(contains(view, add())).toBe(false);
  });

  it("puts a new card on the grid", () => {
    expect(placed(start, "text", { x: 411, y: 397 }, {}, "z")).toMatchObject({ x: 280, y: 340, id: "z" });
  });

  it("puts a new card beside the cards already where it was asked for", () => {
    const first = placed(start, "text", { x: 1200, y: 800 }, {}, "p");
    const board = { ...start, nodes: [...start.nodes, first] };
    const second = placed(board, "text", { x: 1200, y: 800 }, {}, "q");
    const apart = second.x >= first.x + first.width || second.y >= first.y + first.height;
    expect(apart || second.x + second.width <= first.x || second.y + second.height <= first.y).toBe(true);
  });
});
