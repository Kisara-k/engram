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
import { AlertTriangle, Frame, Lock, LockOpen, Maximize, Redo2, Scan, Undo2 } from "lucide-react";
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
import { Empty } from "../../../design/ui";
import {
  GRID,
  addEdge,
  addNodes,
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

export interface CanvasViewProps extends CanvasIO {
  /** Vault-relative path of the `.canvas` file. */
  path: string;
  /** The title and a plain excerpt of a note, or null when it is gone. */
  readNote?: (file: string, subpath?: string) => Promise<NotePreview | null>;
  /** An address the webview can load for an image of the vault. */
  imageUrl?: (file: string) => string | null;
  onOpenNote?: (file: string, subpath?: string) => void;
  onOpenLink?: (url: string) => void;
  /** Raise this when the file may have changed: the watcher, another surface, a History undo. */
  revision?: number;
  /** Opens with nothing movable or editable; the user's own switch is added to this. */
  readOnly?: boolean;
  /** Snapping while moving and resizing. Both are on unless switched off. */
  snap?: { grid?: boolean; cards?: boolean };
  ref?: Ref<CanvasHandle>;
}

type Editing = { kind: "card" | "edge"; id: string; original: string };
type Selection = { nodes: ReadonlySet<string>; edges: ReadonlySet<string> };

const NOTHING: Selection = { nodes: new Set(), edges: new Set() };
const NO_RECTS: ReadonlyMap<string, Rect> = new Map();
/** How near, in screen pixels, a card's line must be to snap to it. */
const REACH = 8;
const COPY_OFFSET = { dx: GRID * 2, dy: GRID * 2 };
const NEW_CARD = { width: 260, height: 120 };
/** Above this, cards outside the window are not drawn (and so not reached with Tab). */
const DRAW_ALL_UP_TO = 100;
const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

const MULTI_SELECT_KEYS = ["Shift", "Control", "Meta"];
const DRAG_TO_PAN = [1, 2];
const FIT_ON_OPEN = { padding: 0.1, maxZoom: 1 };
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
    const next =
      editing.kind === "card"
        ? updateNode(current(), editing.id, { text: draft.current })
        : updateEdge(current(), editing.id, { label: draft.current.trim() || undefined });
    return next === current() ? null : next;
  };

  const finishEdit = () => {
    const next = unfinished();
    if (next) session.edit(next, editing?.kind === "edge" ? "Label connection" : "Edit card");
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
    grid: props.snap?.grid === false ? null : GRID,
    cards: props.snap?.cards !== false,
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
    if (positions.every((c) => !c.dragging)) commitRects("Move");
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

  const startEdit = (kind: "card" | "edge", id: string, text: string) => {
    if (locked) return;
    finishEdit();
    draft.current = text;
    setEditing({ kind, id, original: text });
  };

  const activate = (card: CanvasNode) => {
    if (card.type === "text") {
      if (editing?.id !== card.id) startEdit("card", card.id, card.text ?? "");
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
  const editingId = editing?.kind === "card" ? editing.id : null;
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

  const addCard = () => {
    const box = wrapper.current!.getBoundingClientRect();
    const at = flow.screenToFlowPosition({ x: box.x + box.width / 2, y: box.y + box.height / 2 });
    const card: CanvasNode = {
      id: createId(),
      type: "text",
      text: "",
      x: Math.round((at.x - NEW_CARD.width / 2) / GRID) * GRID,
      y: Math.round((at.y - NEW_CARD.height / 2) / GRID) * GRID,
      ...NEW_CARD,
    };
    session.edit(addNodes(current(), [card]), "Add card");
    setSelection({ nodes: new Set([card.id]), edges: new Set() });
    startEdit("card", card.id, "");
  };

  const fit = (ids?: ReadonlySet<string>) => {
    if (ids && ids.size === 0) return;
    void flow.fitView({
      nodes: ids && [...ids].map((id) => ({ id })),
      padding: 0.1,
      maxZoom: 1,
      minZoom: 0.1,
    });
  };

  const stepHistory = (step: "undo" | "redo") => {
    commitNudge();
    session[step]();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const target = event.target as HTMLElement;
    if (editing && target.closest("textarea, input")) {
      if (event.key === "Escape" || (event.key === "Enter" && editing.kind === "edge")) {
        event.preventDefault();
        event.stopPropagation();
        finishEdit();
        if (editing.kind === "card") focusCard(editing.id);
        else wrapper.current?.focus({ preventScroll: true });
      }
      return;
    }
    if (target.closest("textarea, input, .canvas-bar, .canvas-banner")) return;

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
      } else if (key === "a")
        setSelection({
          nodes: new Set(doc.nodes.map((n) => n.id)),
          edges: new Set(doc.edges.map((e) => e.id)),
        });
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
    } else if (event.key === "Enter") {
      // On a card not yet selected xyflow's own handler selects it; on a selected one, open it.
      const id = target.closest(".react-flow__node")?.getAttribute("data-id");
      const card = id ? doc.nodes.find((n) => n.id === id) : undefined;
      const line = target.closest(".react-flow__edge")?.getAttribute("data-id");
      if (card && chosen.nodes.has(card.id)) {
        handled();
        activate(card);
      } else if (line && chosen.edges.has(line)) {
        handled();
        editLabel(line);
      }
    }
  };

  const editLabel = (id: string) => startEdit("edge", id, doc.edges.find((e) => e.id === id)?.label ?? "");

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
      <div className="canvas-surface canvas-skeleton" role="status" aria-label="Loading canvas">
        <span />
        <span />
        <span />
      </div>
    );

  if (state.status === "error")
    return (
      <div className="canvas-surface" role="alert">
        <Empty icon={<AlertTriangle aria-hidden />} title="This canvas cannot be shown">
          <p>{state.error}</p>
          <button type="button" className="soft-button" onClick={() => void session.open()}>
            Try again
          </button>
        </Empty>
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
        aria-label={`Canvas ${byName(props.path).title.replace(/\.canvas$/i, "")}`}
        onKeyDownCapture={onKeyDown}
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
          onEdgeDoubleClick={(_, edge) => editLabel(edge.id)}
          isValidConnection={notToItself}
          connectionMode={ConnectionMode.Loose}
          nodesDraggable={!locked}
          nodesConnectable={!locked}
          edgesReconnectable={!locked}
          selectionOnDrag={!locked}
          panOnDrag={locked ? true : DRAG_TO_PAN}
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
          defaultMarkerColor="var(--faint)"
        >
          <Background variant={BackgroundVariant.Dots} gap={GRID} color="var(--line)" />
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
          <div className="canvas-banner" role="alert">
            <AlertTriangle aria-hidden />
            {state.conflict ? (
              <>
                <span>This canvas changed on disk while it had unsaved changes.</span>
                <button type="button" className="soft-button" onClick={() => session.useFile()}>
                  Use the file
                </button>
                <button type="button" className="soft-button" onClick={() => session.keepMine()}>
                  Keep my version
                </button>
              </>
            ) : (
              <>
                <span>Not saved: {state.saveError}</span>
                <button type="button" className="soft-button" onClick={() => session.retry()}>
                  Try again
                </button>
              </>
            )}
          </div>
        )}

        {doc.nodes.length === 0 && (
          <div className="canvas-empty">
            <Empty icon={<Frame aria-hidden />} title="No cards on this canvas yet">
              {!locked && (
                <button type="button" className="soft-button" onClick={addCard}>
                  Add a text card
                </button>
              )}
            </Empty>
          </div>
        )}

        <div className="canvas-bar" role="toolbar" aria-label="Canvas view">
          <button
            type="button"
            className="icon-button"
            title="Zoom to fit (Shift+1)"
            aria-label="Zoom to fit"
            onClick={() => fit()}
          >
            <Maximize aria-hidden />
          </button>
          <button
            type="button"
            className="icon-button"
            title="Zoom to selection (Shift+2)"
            aria-label="Zoom to selection"
            disabled={chosen.nodes.size === 0}
            onClick={() => fit(chosen.nodes)}
          >
            <Scan aria-hidden />
          </button>
          <button
            type="button"
            className="icon-button"
            title="Undo (Ctrl+Z)"
            aria-label="Undo"
            disabled={locked || state.stack.past.length === 0}
            onClick={() => stepHistory("undo")}
          >
            <Undo2 aria-hidden />
          </button>
          <button
            type="button"
            className="icon-button"
            title="Redo (Ctrl+Shift+Z)"
            aria-label="Redo"
            disabled={locked || state.stack.future.length === 0}
            onClick={() => stepHistory("redo")}
          >
            <Redo2 aria-hidden />
          </button>
          <button
            type="button"
            className="icon-button"
            title={userLock ? "Allow changes" : "Read only"}
            aria-label="Read only"
            aria-pressed={userLock}
            disabled={props.readOnly}
            onClick={() => {
              commitNudge();
              finishEdit();
              setUserLock(!userLock);
            }}
          >
            {userLock ? <Lock aria-hidden /> : <LockOpen aria-hidden />}
          </button>
        </div>
      </div>
    </CardContext>
  );
}
