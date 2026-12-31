// The tools of the board: the toolbar, the menus, the keys and the two small dialogs.
import {
  AlertTriangle,
  AlignStartVertical,
  FileText,
  Focus,
  Grid3x3,
  Group,
  Image,
  Link2,
  Lock,
  LockOpen,
  Magnet,
  Maximize,
  Palette,
  Redo2,
  Type,
  Undo2,
  X,
} from "lucide-react";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from "react";
import { LinkDialog } from "./LinkDialog";
import {
  align,
  arrange,
  changeLabel,
  contains,
  createId,
  distribute,
  groupAround,
  textToNote,
  type AlignMode,
  type CanvasDoc,
  type CanvasNode,
  type Layout,
} from "../model";
import * as act from "./actions";
import { Menu, type MenuItem } from "./Menu";
import type { CanvasApi, Point } from "./types";

const COLOURS = ["Red", "Orange", "Yellow", "Green", "Cyan", "Purple"];
const IMAGE = /\.(png|jpe?g|gif|webp|svg|bmp|avif)$/i;
const ALIGN: [AlignMode, string][] = [
  ["left", "Align left"],
  ["center", "Align centre"],
  ["right", "Align right"],
  ["top", "Align top"],
  ["middle", "Align middle"],
  ["bottom", "Align bottom"],
];
const LAYOUTS: [Layout, string][] = [
  ["row", "Arrange in a row"],
  ["column", "Arrange in a column"],
  ["grid", "Arrange in a grid"],
];

type MenuKind = "board" | "selection" | "colour" | "arrange";

/** Which menu is open. Its rows are made on each render, from the selection as it then is. */
interface OpenMenu {
  kind: MenuKind;
  /** Where it opens, inside the board; `above` puts its bottom there, clear of the toolbar. */
  at: Point;
  above?: boolean;
  /** The place on the board where something added from it goes. */
  spot: Point;
}

const MENU_NAMES = { board: "Board", selection: "Selection", colour: "Colour", arrange: "Align and arrange" };

const reason = (error: unknown) => (error instanceof Error ? error.message : String(error));
const isNote = (card: CanvasNode) => card.type === "file" && /\.md$/i.test(card.file ?? "");

export interface CanvasTools {
  toolbar: ReactNode;
  /** The open menu, dialog and message. */
  overlays: ReactNode;
  /** True when the key was one of the tools'. */
  onKeyDown(event: KeyboardEvent): boolean;
  onContextMenu(event: MouseEvent<HTMLElement>): void;
  addText(): void;
}

export function useCanvasTools(api: CanvasApi): CanvasTools {
  const [menu, setMenu] = useState<OpenMenu | null>(null);
  const [linkAt, setLinkAt] = useState<Point | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);
  // The surface's functions as they are now, for what finishes after a picker has been answered.
  const latest = useRef(api);
  useEffect(() => {
    latest.current = api;
  });

  const { locked, sources, selection, doc } = api;
  const cards = doc.nodes.filter((n) => selection.nodes.has(n.id));
  const lines = doc.edges.filter((e) => selection.edges.has(e.id));
  const some = cards.length + lines.length > 0;

  const layable = act.outermost(doc, selection.nodes).size > 1;

  const centre = (): Point => {
    const view = latest.current.view();
    return { x: view.x + view.width / 2, y: view.y + view.height / 2 };
  };

  const apply = (next: CanvasDoc, label: string) => latest.current.edit(next, label);

  const insert = (kind: keyof typeof act.SIZES, at: Point, fields: Partial<CanvasNode>, label: string) => {
    const now = latest.current;
    if (now.locked) return null;
    const board = now.current();
    const view = now.view();
    const card = act.placed(board, kind, at, fields, createId(), view);
    apply(act.addCard(board, card), label);
    if (kind !== "group" && !contains(view, card)) now.show(card);
    now.select([card.id]);
    return card.id;
  };

  const addText = (at = centre()) => {
    const id = insert("text", at, { text: "" }, "Add card");
    if (id) latest.current.editText(id);
  };

  /** Asks the shell for something, and says so when that fails. */
  const ask = async <T,>(what: string, run: () => Promise<T>): Promise<T | null> => {
    setProblem(null);
    try {
      return await run();
    } catch (error) {
      setProblem(`${what}: ${reason(error)}`);
      return null;
    }
  };

  const addPicked = async (kind: "note" | "image", at: Point) => {
    const pick = kind === "note" ? sources.pickNote : sources.pickImage;
    if (!pick || locked) return;
    const file = await ask(kind === "note" ? "No note was added" : "No image was added", pick);
    const id = file ? insert(kind, at, { file }, `Add ${kind} card`) : null;
    latest.current.focus(id ?? undefined);
  };

  const askLink = (at = centre()) => {
    if (locked) return;
    setProblem(null);
    setLinkAt(at);
  };

  const addLink = (text: string, at: Point) => {
    const url = act.webAddress(text);
    if (!url) {
      setProblem(`Not a web address: ${text}`);
      return;
    }
    const id = insert("link", at, { url }, "Add link card");
    // After the dialog has given the keyboard back to what opened it.
    if (id) requestAnimationFrame(() => latest.current.focus(id));
  };

  const group = (at = centre()) => {
    if (locked) return;
    if (cards.length === 0) {
      const id = insert("group", at, {}, "Add group");
      if (id) latest.current.editText(id);
      return;
    }
    const made = groupAround(api.current(), selection.nodes, "");
    if (!made.id) return;
    apply(made.doc, changeLabel("Group", cards.length));
    latest.current.select([made.id]);
    latest.current.editText(made.id);
  };

  const change = (verb: string, run: (board: CanvasDoc) => CanvasDoc, count = cards.length) => {
    if (!locked) apply(run(api.current()), changeLabel(verb, count));
  };

  const convert = async (card: CanvasNode) => {
    const create = sources.createNote;
    if (!create || locked) return;
    const text = api.current().nodes.find((n) => n.id === card.id)?.text ?? "";
    const file = await ask("The note was not created", () => create(text));
    const now = latest.current;
    if (file && !now.locked) apply(textToNote(now.current(), card.id, file), "Convert card to note");
    now.focus(card.id);
  };

  const headings = async (card: CanvasNode): Promise<MenuItem[]> => {
    const found = await ask("The headings could not be read", () => sources.headingsOf!(card.file!));
    const set = (heading: string | null) => () => {
      const now = latest.current;
      apply(
        act.narrow(now.current(), card.id, heading),
        heading === null ? "Show whole note" : "Narrow card to heading",
      );
      now.focus(card.id);
    };
    const shown = card.subpath?.slice(1) ?? null;
    return [
      { label: "Whole note", radio: true, checked: shown === null, run: set(null) },
      ...(found ?? []).map((h): MenuItem => ({ label: h, radio: true, checked: shown === h, run: set(h) })),
      ...(found?.length === 0 ? [{ label: "This note has no headings", disabled: true }] : []),
    ];
  };

  // Menus.

  const colourItems = (): MenuItem[] => {
    const chosen = new Set([...cards, ...lines].map((item) => item.color));
    const row = (label: string, color: string | undefined, swatch: string): MenuItem => ({
      label,
      swatch,
      radio: true,
      checked: chosen.size === 1 && chosen.has(color),
      run: () => {
        if (!locked)
          apply(
            act.colour(api.current(), selection.nodes, selection.edges, color),
            changeLabel("Colour", cards.length, lines.length),
          );
        api.focus(cards.length === 1 ? cards[0].id : undefined);
      },
    });
    return [
      row("No colour", undefined, "transparent"),
      ...COLOURS.map((name, i) => row(name, String(i + 1), `var(--canvas-preset-${i + 1})`)),
    ];
  };

  const arrangeItems = (): MenuItem[] => {
    const ids = act.outermost(doc, selection.nodes);
    const two = ids.size < 2;
    const three = ids.size < 3;
    return [
      ...ALIGN.map(([mode, label]): MenuItem => ({
        label,
        disabled: two,
        run: () => change("Align", (board) => align(board, ids, mode)),
      })),
      { separator: true },
      {
        label: "Space evenly across",
        disabled: three,
        run: () => change("Distribute", (board) => distribute(board, ids, "x")),
      },
      {
        label: "Space evenly down",
        disabled: three,
        run: () => change("Distribute", (board) => distribute(board, ids, "y")),
      },
      { separator: true },
      ...LAYOUTS.map(([layout, label]): MenuItem => ({
        label,
        disabled: two,
        run: () => change("Arrange", (board) => arrange(board, ids, layout)),
      })),
    ];
  };

  const viewItems = (): MenuItem[] => [
    { label: "Zoom to fit", keys: "Shift+1", run: () => api.fit() },
    {
      label: "Zoom to selection",
      keys: "Shift+2",
      disabled: cards.length === 0,
      run: () => api.fit(selection.nodes),
    },
    { separator: true },
    { label: "Snap to grid", checked: api.snap.grid, run: () => api.toggleSnap("grid") },
    { label: "Snap to cards", checked: api.snap.cards, run: () => api.toggleSnap("cards") },
    {
      label: "Read only",
      checked: api.readOnly || api.readOnlyFixed,
      disabled: api.readOnlyFixed,
      run: () => api.toggleReadOnly(),
    },
  ];

  const boardItems = (at: Point): MenuItem[] => {
    const edits: MenuItem[] = [
      { label: "Add text card", keys: "T", run: () => addText(at) },
      ...(sources.pickNote ? [{ label: "Add note", keys: "N", run: () => void addPicked("note", at) }] : []),
      { label: "Add link", keys: "L", run: () => askLink(at) },
      ...(sources.pickImage
        ? [{ label: "Add image", keys: "I", run: () => void addPicked("image", at) }]
        : []),
      { label: "Add empty group", run: () => emptyGroup(at) },
      { separator: true },
      { label: "Undo", keys: "Ctrl+Z", disabled: !api.canUndo, run: () => api.undo() },
      { label: "Redo", keys: "Ctrl+Shift+Z", disabled: !api.canRedo, run: () => api.redo() },
      { separator: true },
    ];
    return [
      ...(locked ? [] : edits),
      {
        label: "Select all",
        keys: "Ctrl+A",
        run: () => {
          api.select(
            doc.nodes.map((n) => n.id),
            doc.edges.map((e) => e.id),
          );
          api.focus();
        },
      },
      ...viewItems(),
    ];
  };

  const emptyGroup = (at: Point) => {
    const id = insert("group", at, {}, "Add group");
    if (id) latest.current.editText(id);
  };

  const selectionItems = (): MenuItem[] => {
    const one = cards.length === 1 && lines.length === 0 ? cards[0] : null;
    const items: MenuItem[] = [];
    if (one?.type === "text" && !locked) {
      items.push({ label: "Edit text", keys: "F2", run: () => api.editText(one.id) });
      if (sources.createNote) items.push({ label: "Convert to note", run: () => void convert(one) });
    }
    if (one && isNote(one)) {
      items.push({ label: "Open note", run: () => api.openNote(one.file!, one.subpath) });
      if (sources.headingsOf && !locked) items.push({ label: "Show heading", more: () => headings(one) });
    }
    if (one?.type === "file" && IMAGE.test(one.file ?? ""))
      items.push({ label: "Open image", run: () => api.openNote(one.file!) });
    if (one?.type === "link") items.push({ label: "Open link", run: () => api.openLink(one.url!) });
    if (one?.type === "group" && !locked)
      items.push({ label: "Rename group", keys: "F2", run: () => api.editText(one.id) });

    if (!locked) {
      if (cards.length === 2) {
        const [a, b] = [...selection.nodes].filter((id) => cards.some((c) => c.id === id));
        items.push({
          label: "Connect cards",
          run: () => {
            apply(act.connect(api.current(), a, b), "Connect cards");
            api.focus();
          },
        });
      }
      if (lines.length > 0) {
        const ids = selection.edges;
        const same = new Set(lines.map(act.directionOf));
        const direction = (value: act.Direction, label: string): MenuItem => ({
          label,
          radio: true,
          checked: same.size === 1 && same.has(value),
          run: () => {
            apply(act.setDirection(api.current(), ids, value), "Change connection direction");
            api.focus();
          },
        });
        if (lines.length === 1 && cards.length === 0)
          items.push({ label: "Edit label", keys: "F2", run: () => api.editText(lines[0].id) });
        items.push(
          { separator: true },
          direction("one", "Arrow one way"),
          direction("both", "Arrows both ways"),
          direction("none", "No arrows"),
          {
            label: "Reverse direction",
            run: () => {
              apply(act.reverse(api.current(), ids), "Reverse connection");
              api.focus();
            },
          },
          { separator: true },
        );
      }
      if (some) items.push({ label: "Colour", keys: "C", more: colourItems });
      if (cards.length > 0) {
        items.push({ label: "Group", keys: "G", run: () => group() });
        if (layable) items.push({ label: "Align and arrange", more: arrangeItems });
        items.push({ label: "Duplicate", keys: "Ctrl+D", run: () => api.duplicate() });
      }
      items.push({ separator: true }, { label: "Delete", keys: "Del", run: () => api.remove() });
    }
    if (cards.length > 0)
      items.push({ label: "Zoom to selection", keys: "Shift+2", run: () => api.fit(selection.nodes) });
    return items;
  };

  // Where menus come from.

  const place = (clientX: number, clientY: number): Point => {
    const box = root.current?.closest(".canvas-surface")?.getBoundingClientRect();
    return { x: clientX - (box?.x ?? 0), y: clientY - (box?.y ?? 0) };
  };

  const open = (kind: MenuKind, screen: Point, above = false) =>
    setMenu({
      kind,
      above,
      at: place(screen.x, screen.y),
      spot: latest.current.toBoard(screen.x, screen.y),
    });

  const onContextMenu = (event: MouseEvent<HTMLElement>) => {
    const target = event.target as HTMLElement;
    if (target.closest("textarea, input, .canvas-menu, .canvas-bar, .canvas-banner, .dialog-backdrop"))
      return;
    event.preventDefault();
    const card = target.closest(".react-flow__node")?.getAttribute("data-id");
    const line = target.closest(".react-flow__edge")?.getAttribute("data-id");
    if (card && !selection.nodes.has(card)) api.select([card]);
    else if (line && !selection.edges.has(line)) api.select([], [line]);
    const onSelection = !!(card || line || target.closest(".react-flow__nodesselection"));
    open(onSelection ? "selection" : "board", { x: event.clientX, y: event.clientY });
  };

  /** Opens the menu by key, at the focused card or connection, else in the middle. */
  const menuByKey = (target: HTMLElement) => {
    const item = target.closest<HTMLElement>(".react-flow__node, .react-flow__edge");
    const id = item?.getAttribute("data-id");
    const isCard = item?.classList.contains("react-flow__node");
    if (id && !(isCard ? selection.nodes : selection.edges).has(id))
      api.select(isCard ? [id] : [], isCard ? [] : [id]);
    const box = (item ?? target.closest(".canvas-surface") ?? target).getBoundingClientRect();
    const screen = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    open(id || some ? "selection" : "board", screen);
  };

  /** A menu opened by a toolbar button, above it. */
  const drop = (kind: MenuKind) => (event: MouseEvent<HTMLElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    open(kind, { x: box.x, y: box.y }, true);
  };

  const closeMenu = useCallback((how: "back" | "chosen" | "outside") => {
    setMenu(null);
    if (how === "outside") return;
    // To the card or the board, so the keys work again.
    const now = latest.current;
    const [first] = now.selection.nodes;
    now.focus(how === "back" && now.selection.nodes.size === 1 ? first : undefined);
  }, []);

  const onKeyDown = (event: KeyboardEvent) => {
    const target = event.target as HTMLElement;
    if (event.key === "ContextMenu" || (event.key === "F10" && event.shiftKey)) {
      menuByKey(target);
    } else if (event.ctrlKey || event.metaKey || event.altKey) {
      return false;
    } else if (event.key === "F2") {
      const id = target.closest(".react-flow__node, .react-flow__edge")?.getAttribute("data-id");
      const only = [...selection.nodes, ...selection.edges];
      const chosen = id ?? (only.length === 1 ? only[0] : undefined);
      if (!chosen || locked) return false;
      api.editText(chosen);
    } else if (locked || event.shiftKey || event.repeat) {
      return false;
    } else {
      const key = event.key.toLowerCase();
      if (key === "t") addText();
      else if (key === "n" && sources.pickNote) void addPicked("note", centre());
      else if (key === "l") askLink();
      else if (key === "i" && sources.pickImage) void addPicked("image", centre());
      else if (key === "g") group();
      else if (key === "c" && some) {
        const box = (target.closest(".react-flow__node") ?? root.current!).getBoundingClientRect();
        open("colour", { x: box.x, y: box.y });
      } else return false;
    }
    event.preventDefault();
    event.stopPropagation();
    return true;
  };

  const tool = (
    name: string,
    icon: ReactNode,
    onClick: (e: MouseEvent<HTMLElement>) => void,
    options: { keys?: string; disabled?: boolean; pressed?: boolean; menu?: boolean } = {},
  ) => (
    <button
      type="button"
      className="btn ghost icon"
      title={options.keys ? `${name} (${options.keys})` : name}
      aria-label={name}
      aria-pressed={options.pressed}
      aria-haspopup={options.menu ? "menu" : undefined}
      disabled={options.disabled}
      onClick={onClick}
    >
      {icon}
    </button>
  );

  const toolbar = (
    <div ref={root} className="canvas-bar" role="toolbar" aria-label="Board tools">
      {tool("Add text card", <Type aria-hidden />, () => addText(), { keys: "T", disabled: locked })}
      {sources.pickNote &&
        tool("Add note", <FileText aria-hidden />, () => void addPicked("note", centre()), {
          keys: "N",
          disabled: locked,
        })}
      {tool("Add link", <Link2 aria-hidden />, () => askLink(), { keys: "L", disabled: locked })}
      {sources.pickImage &&
        tool("Add image", <Image aria-hidden />, () => void addPicked("image", centre()), {
          keys: "I",
          disabled: locked,
        })}
      {tool(cards.length ? "Group selection" : "Add group", <Group aria-hidden />, () => group(), {
        keys: "G",
        disabled: locked,
      })}
      <span className="canvas-bar-gap" />
      {tool("Colour", <Palette aria-hidden />, drop("colour"), {
        keys: "C",
        disabled: locked || !some,
        menu: true,
      })}
      {tool("Align and arrange", <AlignStartVertical aria-hidden />, drop("arrange"), {
        disabled: locked || !layable,
        menu: true,
      })}
      <span className="canvas-bar-gap" />
      {tool("Undo", <Undo2 aria-hidden />, () => api.undo(), {
        keys: "Ctrl+Z",
        disabled: locked || !api.canUndo,
      })}
      {tool("Redo", <Redo2 aria-hidden />, () => api.redo(), {
        keys: "Ctrl+Shift+Z",
        disabled: locked || !api.canRedo,
      })}
      <span className="canvas-bar-gap" />
      {tool("Zoom to fit", <Maximize aria-hidden />, () => api.fit(), { keys: "Shift+1" })}
      {tool("Zoom to selection", <Focus aria-hidden />, () => api.fit(selection.nodes), {
        keys: "Shift+2",
        disabled: cards.length === 0,
      })}
      {tool("Snap to grid", <Grid3x3 aria-hidden />, () => api.toggleSnap("grid"), {
        pressed: api.snap.grid,
      })}
      {tool("Snap to cards", <Magnet aria-hidden />, () => api.toggleSnap("cards"), {
        pressed: api.snap.cards,
      })}
      {tool(
        "Read only",
        api.readOnly || api.readOnlyFixed ? <Lock aria-hidden /> : <LockOpen aria-hidden />,
        () => api.toggleReadOnly(),
        { pressed: api.readOnly || api.readOnlyFixed, disabled: api.readOnlyFixed },
      )}
    </div>
  );

  const overlays = (
    <>
      {menu && (
        <Menu
          key={`${menu.kind} ${menu.at.x} ${menu.at.y}`}
          label={MENU_NAMES[menu.kind]}
          items={
            menu.kind === "board"
              ? boardItems(menu.spot)
              : menu.kind === "selection"
                ? selectionItems()
                : menu.kind === "colour"
                  ? colourItems()
                  : arrangeItems()
          }
          at={menu.at}
          above={menu.above}
          onClose={closeMenu}
        />
      )}
      {linkAt && (
        <LinkDialog
          onSubmit={(text) => addLink(text, linkAt)}
          onClose={() => {
            setLinkAt(null);
            latest.current.focus();
          }}
        />
      )}
      {problem && (
        <div className="canvas-notice notice danger" role="alert">
          <AlertTriangle aria-hidden />
          <p>{problem}</p>
          <button
            type="button"
            className="btn ghost icon small"
            aria-label="Dismiss"
            onClick={() => {
              setProblem(null);
              latest.current.focus();
            }}
          >
            <X aria-hidden />
          </button>
        </div>
      )}
    </>
  );

  return { toolbar, overlays, onKeyDown, onContextMenu, addText: () => addText() };
}
