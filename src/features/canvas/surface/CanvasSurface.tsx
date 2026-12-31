// The canvas on xyflow. The document in the session is the truth; xyflow gets nodes and edges made
// from it, and every finished gesture goes back as one edit.
import {
  Background,
  BackgroundVariant,
  ConnectionMode,
  NodeChangeset,
  ReactFlow,
  ViewportPortal,
  useReactFlow,
  type Connection,
  type Edge,
  type OnEdgesChange,
  type OnNodesChange,
} from "@xyflow/react";
import { AlertTriangle } from "lucide-react";
import {
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type KeyboardEvent,
  type Ref,
} from "react";
import { EmptyState, ErrorState } from "../../../design/ui";
import {
  GRID,
  addEdge,
  bounds,
  changeLabel,
  createId,
  duplicate,
  moveNodes,
  removeItems,
  setRects,
  updateEdge,
  updateNode,
  type CanvasNode,
  type Guide,
  type Rect,
  type SnapOptions,
} from "../model";
import type { CanvasApi, CanvasSources } from "../tools/types";
import { useCanvasTools } from "../tools/useCanvasTools";
import { CardContext, nodeTypes, type CardEnv, type NotePreview } from "./cards";
import {
  dragGesture,
  edgeSides,
  resizeGesture,
  sidePoint,
  toFlowEdges,
  toFlowNodes,
  type CardNode,
  type NodeCache,
} from "./flow";
import { CanvasSession, type CanvasIO } from "./session";

export interface CanvasHandle {
  /** Saves what is being edited and resolves once it is on disk. */
  flush(): Promise<void>;
}

export interface CanvasViewProps extends CanvasIO, CanvasSources {
  /** Vault-relative path of the `.canvas` file. */
  path: string;
  /** The title and a plain excerpt of a note, or null when it is gone. */
  readNote?: (file: string, subpath?: string) => Promise<NotePreview | null>;
  /** An address the webview can load for an image of the vault. */
  imageUrl?: (file: string) => string | null;
  onOpenNote?: (file: string, subpath?: string) => void;
  onOpenLink?: (url: string) => void;
  /** Offered when the board cannot be shown: its file is where it is mended. */
  onShowFolder?: () => void;
  /** Raise this when the file may have changed: the watcher, another surface, a History undo. */
  revision?: number;
  /** Opens with nothing movable or editable; the user's own switch is added to this. */
  readOnly?: boolean;
  /** Snapping while moving and resizing, as first shown. Both are on unless switched off. */
  snap?: { grid?: boolean; cards?: boolean };
  ref?: Ref<CanvasHandle>;
}

type Editing = { kind: "card" | "group" | "edge"; id: string; original: string };
type Selection = { nodes: ReadonlySet<string>; edges: ReadonlySet<string> };

const NOTHING: Selection = { nodes: new Set(), edges: new Set() };
const NO_RECTS: ReadonlyMap<string, Rect> = new Map();
/** How near, in screen pixels, a card's line must be to snap to it. */
const REACH = 8;
const COPY_OFFSET = { dx: GRID * 2, dy: GRID * 2 };
/** Above this, cards outside the window are not drawn (and so not reached with Tab). */
const DRAW_ALL_UP_TO = 100;
const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

const MULTI_SELECT_KEYS = ["Shift", "Control", "Meta"];
// The right button opens the menu, so only the middle one drags the board (and the left one when
// nothing can be selected).
const DRAG_TO_PAN = [1];
const DRAG_TO_PAN_LOCKED = [0, 1];
// Room around what is fitted or added, more at the bottom so no card lands under the toolbar.
const ROOM = { x: GRID * 2, top: GRID * 2, bottom: GRID * 4 };
const FIT_PADDING = { x: `${ROOM.x}px`, top: `${ROOM.top}px`, bottom: `${ROOM.bottom}px` } as const;
const FIT_ON_OPEN = { padding: FIT_PADDING, maxZoom: 1 };
const notToItself = (c: { source: string; target: string }) => c.source !== c.target;

const byName = (file: string): NotePreview => ({
  title: file.slice(file.lastIndexOf("/") + 1).replace(/\.md$/i, ""),
  excerpt: "",
});

export function CanvasSurface(props: CanvasViewProps) {
  const flow = useReactFlow<CardNode>();
  const [session] = useState(() => new CanvasSession(props.path, { load: props.load, save: props.save }));
  const state = useSyncExternalStore(session.subscribe, session.getState);
  const doc = state.stack.present;

  const [userLock, setUserLock] = useState(false);
  const [snap, setSnap] = useState(() => ({
    grid: props.snap?.grid !== false,
    cards: props.snap?.cards !== false,
  }));
  /** Alt is held on a drag, which then leaves the cards and drops copies. */
  const copying = useRef(false);
  const locked = userLock || !!props.readOnly || state.conflict;
  const [selection, setSelection] = useState<Selection>(NOTHING);
  const [gesture, setGesture] = useState<{ rects: ReadonlyMap<string, Rect>; guides: Guide[] }>({
    rects: NO_RECTS,
    guides: [],
  });
  const [measured, setMeasured] = useState<ReadonlyMap<string, { width: number; height: number }>>(new Map());
  const [editing, setEditing] = useState<Editing | null>(null);
  const draft = useRef("");
  const rectsRef = useRef<ReadonlyMap<string, Rect>>(NO_RECTS);
  const rawResize = useRef<Rect | null>(null);
  const nudge = useRef({ dx: 0, dy: 0 });
  const wrapper = useRef<HTMLDivElement>(null);
  const [nodeCache] = useState<NodeCache>(() => new WeakMap());

  const showGesture = (rects: ReadonlyMap<string, Rect>, guides: Guide[] = []) => {
    rectsRef.current = rects;
    setGesture({ rects, guides });
  };

  const current = () => session.getState().stack.present;

  const commitRects = (verb: string) => {
    const rects = rectsRef.current;
    if (rects.size === 0) return;
    const before = current();
    const next = setRects(before, rects);
    const changed = next.nodes.filter((n, i) => n !== before.nodes[i]).length;
    showGesture(NO_RECTS);
    session.edit(next, changeLabel(verb, changed));
  };

  /** The document with the open editor's text put in, or null when there is nothing new. */
  const unfinished = () => {
    if (!editing || draft.current === editing.original) return null;
    const name = draft.current.trim() || undefined;
    const next =
      editing.kind === "card"
        ? updateNode(current(), editing.id, { text: draft.current })
        : editing.kind === "group"
          ? updateNode(current(), editing.id, { label: name })
          : updateEdge(current(), editing.id, { label: name });
    return next === current() ? null : next;
  };

  const finishEdit = () => {
    const next = unfinished();
    const labels = { card: "Edit card", group: "Rename group", edge: "Label connection" };
    if (next) session.edit(next, labels[editing!.kind]);
    setEditing(null);
  };

  const commitNudge = () => {
    if (!nudge.current.dx && !nudge.current.dy) return;
    nudge.current = { dx: 0, dy: 0 };
    commitRects("Move");
  };

  const flush = async () => {
    commitNudge();
    finishEdit();
    await session.flush();
  };
  useImperativeHandle(props.ref, () => ({ flush }));

  // Leaving the canvas saves what is open. The latest closure is kept for the cleanup.
  const leave = useRef(flush);
  useEffect(() => {
    leave.current = flush;
  });
  useEffect(() => {
    void session.open();
    return () => void leave.current().catch(() => {});
  }, [session]);

  const seenRevision = useRef(props.revision);
  useEffect(() => {
    if (seenRevision.current === props.revision) return;
    seenRevision.current = props.revision;
    void session.changedOnDisk(unfinished() ?? undefined).then((result) => {
      if (result !== "same") {
        setEditing(null);
        showGesture(NO_RECTS);
      }
    });
    // Only the revision matters; the rest is read at that moment.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.revision]);

  // Selected ids of cards that are gone (after delete or undo) count for nothing.
  const chosen = useMemo(
    () => ({
      nodes: new Set(doc.nodes.filter((n) => selection.nodes.has(n.id)).map((n) => n.id)),
      edges: new Set(doc.edges.filter((e) => selection.edges.has(e.id)).map((e) => e.id)),
    }),
    [doc, selection],
  );

  const nodes = useMemo(
    () => toFlowNodes(doc, { selected: chosen.nodes, rects: gesture.rects, measured }, nodeCache),
    [doc, chosen, gesture.rects, measured, nodeCache],
  );
  const edges = useMemo(() => toFlowEdges(doc, chosen.edges, gesture.rects), [doc, chosen, gesture.rects]);

  const snapping = (): SnapOptions => ({
    grid: snap.grid ? GRID : null,
    cards: snap.cards,
    threshold: REACH / flow.getZoom(),
  });

  const select = (kind: "nodes" | "edges", changes: { id: string; selected: boolean }[]) =>
    setSelection((old) => {
      const next = new Set(old[kind]);
      for (const c of changes) {
        if (c.selected) next.add(c.id);
        else next.delete(c.id);
      }
      return { ...old, [kind]: next };
    });

  const onNodesChange: OnNodesChange<CardNode> = (changeset) => {
    const changes = changeset instanceof NodeChangeset ? changeset.toArray() : [];
    const selects = changes.filter((c) => c.type === "select");
    if (selects.length > 0) select("nodes", selects);

    const sizes = changes.filter((c) => c.type === "dimensions");
    const found = sizes.filter((c) => c.resizing === undefined && c.dimensions);
    if (found.length > 0)
      setMeasured((old) => {
        const next = new Map(old);
        for (const c of found) next.set(c.id, c.dimensions!);
        return next;
      });
    if (locked) return;

    const positions = changes.filter((c) => c.type === "position");
    const resize = sizes.find((c) => c.resizing !== undefined);
    if (resize) {
      if (!resize.resizing) {
        rawResize.current = null;
        commitRects("Resize");
        return;
      }
      const card = current().nodes.find((n) => n.id === resize.id);
      if (!card || !resize.dimensions) return;
      const at = positions.find((c) => c.id === resize.id)?.position;
      const raw = { ...(rawResize.current ?? card), ...at, ...resize.dimensions };
      rawResize.current = { x: raw.x, y: raw.y, width: raw.width, height: raw.height };
      const result = resizeGesture(current(), resize.id, rawResize.current, snapping());
      showGesture(result.rects, result.guides);
      return;
    }

    const dragged = new Map(positions.flatMap((c) => (c.position ? [[c.id, c.position]] : [])));
    if (dragged.size === 0) return;
    const result = dragGesture(current(), dragged, snapping());
    showGesture(result.rects, result.guides);
    if (positions.every((c) => !c.dragging)) {
      if (copying.current) commitCopy();
      else commitRects("Move");
      copying.current = false;
    }
  };

  const commitCopy = () => {
    const rects = rectsRef.current;
    const before = current();
    showGesture(NO_RECTS);
    const lead = before.nodes.find((n) => rects.has(n.id));
    if (!lead) return;
    const to = rects.get(lead.id)!;
    const offset = { dx: to.x - lead.x, dy: to.y - lead.y };
    if (!offset.dx && !offset.dy) return;
    const copy = duplicate(before, rects.keys(), offset);
    session.edit(copy.doc, changeLabel("Duplicate", copy.ids.length));
    setSelection({ nodes: new Set(copy.ids), edges: new Set() });
  };

  const onEdgesChange: OnEdgesChange<Edge> = (changeset) => {
    const selects = changeset.toArray().filter((c) => c.type === "select");
    if (selects.length > 0) select("edges", selects);
  };

  const connect = (c: Connection) => {
    session.edit(
      addEdge(current(), {
        id: createId(),
        fromNode: c.source,
        fromSide: (c.sourceHandle ?? undefined) as "top" | undefined,
        toNode: c.target,
        toSide: (c.targetHandle ?? undefined) as "top" | undefined,
      }),
      "Connect cards",
    );
  };

  const reconnect = (edge: Edge, c: Connection) => {
    session.edit(
      updateEdge(current(), edge.id, {
        fromNode: c.source,
        fromSide: (c.sourceHandle ?? undefined) as "top" | undefined,
        toNode: c.target,
        toSide: (c.targetHandle ?? undefined) as "top" | undefined,
      }),
      "Change connection",
    );
  };

  const focusCard = (id: string) =>
    requestAnimationFrame(() =>
      wrapper.current
        ?.querySelector<HTMLElement>(`.react-flow__node[data-id="${CSS.escape(id)}"]`)
        ?.focus({ preventScroll: true }),
    );

  const startEdit = (kind: Editing["kind"], id: string, text: string) => {
    if (locked) return;
    finishEdit();
    draft.current = text;
    setEditing({ kind, id, original: text });
  };

  const activate = (card: CanvasNode) => {
    if (card.type === "text") {
      if (editing?.id !== card.id) startEdit("card", card.id, card.text ?? "");
    } else if (card.type === "group") {
      if (editing?.id !== card.id) startEdit("group", card.id, card.label ?? "");
    } else if (card.type === "file") props.onOpenNote?.(card.file!, card.subpath);
    else if (card.type === "link" && /^https?:\/\//i.test(card.url!)) props.onOpenLink?.(card.url!);
  };

  // The cards get one context value that changes only when what they show does, so a drag does not
  // re-render them all. Its functions call the latest closures through this ref.
  const latest = useRef({
    finishEdit,
    activate,
    readNote: props.readNote,
    imageUrl: props.imageUrl,
  });
  useEffect(() => {
    latest.current = { finishEdit, activate, readNote: props.readNote, imageUrl: props.imageUrl };
  });
  const revision = props.revision ?? 0;
  const editingId = editing && editing.kind !== "edge" ? editing.id : null;
  const env = useMemo<CardEnv>(
    () => ({
      locked,
      revision,
      editingId,
      draft: () => draft.current,
      setDraft: (value) => (draft.current = value),
      finishEdit: () => latest.current.finishEdit(),
      activate: (card) => latest.current.activate(card),
      readNote: (file, subpath) => latest.current.readNote?.(file, subpath) ?? Promise.resolve(byName(file)),
      imageUrl: (file) => latest.current.imageUrl?.(file) ?? null,
    }),
    [locked, revision, editingId],
  );

  const removeSelected = () => {
    const { nodes: cards, edges: lines } = chosen;
    if (cards.size + lines.size === 0) return;
    session.edit(removeItems(current(), cards, lines), changeLabel("Delete", cards.size, lines.size));
    setSelection(NOTHING);
    wrapper.current?.focus({ preventScroll: true });
  };

  const duplicateSelected = () => {
    if (chosen.nodes.size === 0) return;
    const copy = duplicate(current(), chosen.nodes, COPY_OFFSET);
    session.edit(copy.doc, changeLabel("Duplicate", copy.ids.length));
    setSelection({ nodes: new Set(copy.ids), edges: new Set() });
  };

  const fit = (ids?: ReadonlySet<string>) => {
    if (ids && ids.size === 0) return;
    void flow.fitView({
      nodes: ids && [...ids].map((id) => ({ id })),
      padding: FIT_PADDING,
      maxZoom: 1,
      minZoom: 0.1,
    });
  };

  const stepHistory = (step: "undo" | "redo") => {
    commitNudge();
    session[step]();
  };

  const editText = (id: string) => {
    const board = current();
    const card = board.nodes.find((n) => n.id === id);
    if (card?.type === "text") startEdit("card", id, card.text ?? "");
    else if (card?.type === "group") startEdit("group", id, card.label ?? "");
    else if (!card) {
      const line = board.edges.find((e) => e.id === id);
      if (line) startEdit("edge", id, line.label ?? "");
    }
  };

  const api: CanvasApi = {
    doc,
    current: () => {
      finishEdit();
      return current();
    },
    selection: chosen,
    locked,
    readOnly: userLock,
    readOnlyFixed: !!props.readOnly,
    canUndo: state.stack.past.length > 0,
    canRedo: state.stack.future.length > 0,
    snap,
    sources: {
      pickNote: props.pickNote,
      pickImage: props.pickImage,
      headingsOf: props.headingsOf,
      createNote: props.createNote,
    },
    edit: (next, label) => session.edit(next, label),
    select: (cards, lines = []) => setSelection({ nodes: new Set(cards), edges: new Set(lines) }),
    editText,
    view: () => {
      const box = wrapper.current!.getBoundingClientRect();
      const from = flow.screenToFlowPosition({ x: box.left + ROOM.x, y: box.top + ROOM.top });
      const to = flow.screenToFlowPosition({ x: box.right - ROOM.x, y: box.bottom - ROOM.bottom });
      return { ...from, width: to.x - from.x, height: to.y - from.y };
    },
    toBoard: (x, y) => flow.screenToFlowPosition({ x, y }),
    focus: (id) => {
      if (id) focusCard(id);
      else wrapper.current?.focus({ preventScroll: true });
    },
    fit,
    show: (rect) =>
      void flow.setCenter(rect.x + rect.width / 2, rect.y + rect.height / 2, { zoom: flow.getZoom() }),
    undo: () => stepHistory("undo"),
    redo: () => stepHistory("redo"),
    remove: removeSelected,
    duplicate: duplicateSelected,
    toggleReadOnly: () => {
      commitNudge();
      finishEdit();
      setUserLock((on) => !on);
    },
    toggleSnap: (kind) => setSnap((s) => ({ ...s, [kind]: !s[kind] })),
    openNote: (file, subpath) => props.onOpenNote?.(file, subpath),
    openLink: (url) => {
      if (/^https?:\/\//i.test(url)) props.onOpenLink?.(url);
    },
  };
  const tools = useCanvasTools(api);

  const selectAll = () =>
    setSelection({
      nodes: new Set(doc.nodes.map((n) => n.id)),
      edges: new Set(doc.edges.map((e) => e.id)),
    });

  // Ctrl+A selects the cards also when focus is outside the board (the rail, the pane's header), so
  // that it never selects the app's own text. A field, a dialog or the peek keeps its own.
  const selectAllLive = useRef(selectAll);
  useEffect(() => {
    selectAllLive.current = selectAll;
  });
  useEffect(() => {
    const onKey = (event: globalThis.KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      if (event.key.toLowerCase() !== "a" || event.defaultPrevented) return;
      const at = event.target as HTMLElement;
      const own =
        "input, textarea, select, [contenteditable='true'], .dialog-backdrop, .menu, .ui-side-panel";
      if (wrapper.current?.contains(at) || at.closest?.(own)) return;
      event.preventDefault();
      selectAllLive.current();
      wrapper.current?.focus({ preventScroll: true });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // A board that was just opened takes the keys.
  useEffect(() => {
    if (state.status === "loading" || document.activeElement !== document.body) return;
    wrapper.current?.focus({ preventScroll: true });
  }, [state.status]);

  const onKeyDown = (event: KeyboardEvent) => {
    const target = event.target as HTMLElement;
    if (editing && target.closest("textarea, input, .md-editor")) {
      // An Escape that closed the editor's completion list stops there.
      if (event.defaultPrevented) return;
      if (event.key === "Escape" || (event.key === "Enter" && editing.kind !== "card")) {
        event.preventDefault();
        event.stopPropagation();
        finishEdit();
        if (editing.kind !== "edge") focusCard(editing.id);
        else wrapper.current?.focus({ preventScroll: true });
      }
      return;
    }
    if (
      target.closest(
        "textarea, input, .md-editor, .canvas-banner, .canvas-notice, .canvas-menu, .dialog-backdrop",
      )
    )
      return;
    // On the toolbar, keys belong to its buttons; shortcuts with Ctrl still reach the board.
    if (target.closest(".canvas-bar") && !event.ctrlKey && !event.metaKey) return;
    if (tools.onKeyDown(event)) return;

    const handled = () => {
      event.preventDefault();
      event.stopPropagation();
    };
    const key = event.key.toLowerCase();
    if (event.ctrlKey || event.metaKey) {
      if (key === "z") stepHistory(event.shiftKey ? "redo" : "undo");
      else if (key === "y") stepHistory("redo");
      else if (key === "d") {
        if (!locked) duplicateSelected();
      } else if (key === "a") selectAll();
      else return;
      handled();
      return;
    }
    if (event.shiftKey && (event.code === "Digit1" || event.code === "Digit2")) {
      handled();
      fit(event.code === "Digit1" ? undefined : chosen.nodes);
    } else if (event.key in ARROWS && chosen.nodes.size > 0) {
      handled();
      if (locked) return;
      // Held keys add up and become one history entry when the key is let go.
      const [x, y] = ARROWS[event.key];
      const step = event.shiftKey ? 1 : GRID;
      nudge.current = { dx: nudge.current.dx + x * step, dy: nudge.current.dy + y * step };
      const next = moveNodes(current(), chosen.nodes, nudge.current.dx, nudge.current.dy);
      showGesture(new Map(next.nodes.filter((n, i) => n !== doc.nodes[i]).map((n) => [n.id, n])));
    } else if (event.key === "Delete" || event.key === "Backspace") {
      handled();
      if (!locked) removeSelected();
    } else if (event.key === "Escape") {
      handled();
      setSelection(NOTHING);
      wrapper.current?.focus({ preventScroll: true });
    } else if (event.key === "Enter" && !event.shiftKey) {
      // On a card not yet selected xyflow's own handler selects it; on a selected one, open it.
      const id = target.closest(".react-flow__node")?.getAttribute("data-id");
      const card = id ? doc.nodes.find((n) => n.id === id) : undefined;
      const line = target.closest(".react-flow__edge")?.getAttribute("data-id");
      if (card && chosen.nodes.has(card.id)) {
        handled();
        activate(card);
      } else if (line && chosen.edges.has(line)) {
        handled();
        editText(line);
      }
    }
  };

  const labelAt = () => {
    const edge = editing?.kind === "edge" ? doc.edges.find((e) => e.id === editing.id) : undefined;
    const from = edge && doc.nodes.find((n) => n.id === edge.fromNode);
    const to = edge && doc.nodes.find((n) => n.id === edge.toNode);
    if (!edge || !from || !to) return null;
    const sides = edgeSides(from, to, edge.fromSide, edge.toSide);
    const a = sidePoint(from, sides.fromSide);
    const b = sidePoint(to, sides.toSide);
    return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  };

  if (state.status === "loading")
    return (
      <div className="canvas-surface canvas-skeleton" role="status" aria-label="Loading board">
        <span />
        <span />
        <span />
      </div>
    );

  if (state.status === "error")
    return (
      <div className="canvas-surface" role="alert">
        <ErrorState
          title="This board cannot be shown."
          reason={state.error ?? undefined}
          actions={[
            { label: "Try again", onClick: () => void session.open() },
            ...(props.onShowFolder ? [{ label: "Show in folder", onClick: props.onShowFolder }] : []),
          ]}
        />
      </div>
    );

  const labelPlace = labelAt();
  const all =
    gesture.guides.length > 0
      ? bounds(nodes.map((n) => ({ ...n.position, width: n.width!, height: n.height! })))
      : null;
  return (
    <CardContext value={env}>
      <div
        ref={wrapper}
        className={`canvas-surface${locked ? " locked" : ""}`}
        tabIndex={-1}
        aria-label={`Board ${byName(props.path).title.replace(/\.canvas$/i, "")}`}
        onKeyDownCapture={onKeyDown}
        onContextMenu={tools.onContextMenu}
        onKeyUp={(e) => e.key in ARROWS && commitNudge()}
        onPointerUp={() => {
          // Dragging does not move focus by itself; the keys must work afterwards.
          if (!wrapper.current?.contains(document.activeElement))
            wrapper.current?.focus({ preventScroll: true });
        }}
      >
        <ReactFlow<CardNode>
          nodes={nodes}
          edges={edges}
          nodeTypes={nodeTypes}
          onNodesChange={onNodesChange}
          onEdgesChange={onEdgesChange}
          onConnect={connect}
          onReconnect={reconnect}
          onEdgeDoubleClick={(_, edge) => editText(edge.id)}
          onNodeDragStart={(e) => (copying.current = e.altKey)}
          onNodeDrag={(e) => (copying.current = e.altKey)}
          onSelectionDragStart={(e) => (copying.current = e.altKey)}
          onSelectionDrag={(e) => (copying.current = e.altKey)}
          isValidConnection={notToItself}
          connectionMode={ConnectionMode.Loose}
          nodesDraggable={!locked}
          nodesConnectable={!locked}
          edgesReconnectable={!locked}
          selectionOnDrag={!locked}
          panOnDrag={locked ? DRAG_TO_PAN_LOCKED : DRAG_TO_PAN}
          panOnScroll
          zoomOnDoubleClick={false}
          multiSelectionKeyCode={MULTI_SELECT_KEYS}
          selectionKeyCode={null}
          deleteKeyCode={null}
          elevateNodesOnSelect={false}
          onlyRenderVisibleElements={doc.nodes.length > DRAW_ALL_UP_TO}
          fitView
          fitViewOptions={FIT_ON_OPEN}
          minZoom={0.1}
          maxZoom={2}
          defaultMarkerColor="var(--t-text-3)"
        >
          <Background variant={BackgroundVariant.Dots} gap={GRID} color="var(--t-line)" />
          <ViewportPortal>
            {all &&
              gesture.guides.map((g) => (
                <div
                  key={`${g.axis}${g.at}`}
                  className={`canvas-guide ${g.axis}`}
                  style={
                    g.axis === "x"
                      ? { left: g.at, top: all.y, height: all.height }
                      : { top: g.at, left: all.x, width: all.width }
                  }
                />
              ))}
            {labelPlace && (
              <input
                className="canvas-label-input nodrag nopan nokey"
                style={{ left: labelPlace.x, top: labelPlace.y }}
                aria-label="Connection label"
                defaultValue={draft.current}
                autoFocus
                onChange={(e) => (draft.current = e.target.value)}
                onBlur={finishEdit}
              />
            )}
          </ViewportPortal>
        </ReactFlow>

        {(state.conflict || state.saveError) && (
          <div className="canvas-banner notice danger" role="alert">
            <AlertTriangle aria-hidden />
            {state.conflict ? (
              <>
                <p>This board changed elsewhere while it had unsaved changes.</p>
                <div className="notice-actions">
                  <button type="button" className="btn" onClick={() => session.useFile()}>
                    Use the other version
                  </button>
                  <button type="button" className="btn" onClick={() => session.keepMine()}>
                    Keep my version
                  </button>
                </div>
              </>
            ) : (
              <>
                <p>Not saved: {state.saveError}</p>
                <button type="button" className="btn" onClick={() => session.retry()}>
                  Try again
                </button>
              </>
            )}
          </div>
        )}

        {doc.nodes.length === 0 && (
          <div className="canvas-empty">
            <EmptyState action={locked ? undefined : { label: "Add a text card", onClick: tools.addText }}>
              No cards on this board yet.
            </EmptyState>
          </div>
        )}

        {tools.toolbar}
        {tools.overlays}
      </div>
    </CardContext>
  );
}
