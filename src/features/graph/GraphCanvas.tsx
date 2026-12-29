// Force-directed graph on a canvas: pan, zoom, drag nodes, hover to highlight neighbours, click to open.
// Used full-size by the graph view and small by the connections panel.
import {
  forceCollide,
  forceLink,
  forceManyBody,
  forceSimulation,
  forceX,
  forceY,
  type Simulation,
  type SimulationLinkDatum,
  type SimulationNodeDatum,
} from "d3-force";
import { useEffect, useRef } from "react";
import type { Graph, GraphNode } from "../../core/api";
import { titleOf } from "../../core/text";
import { readColor } from "../../theme-kit/appearance";
import "./graph.css";

interface SimNode extends SimulationNodeDatum, GraphNode {
  r: number;
}
type SimLink = SimulationLinkDatum<SimNode> & { source: SimNode; target: SimNode; weight: number };

/** A stronger connection is a heavier line; a plain link is the lightest. */
const WEIGHT = { weak: 1, medium: 2, strong: 3 };

const COLOURS = {
  idea: "--app-kind-idea",
  source: "--app-kind-source",
  "source-text": "--app-kind-source",
  concept: "--app-kind-concept",
  question: "--app-kind-question",
  journal: "--app-kind-journal",
  note: "--app-kind-note",
  missing: "--app-kind-missing",
  text: "--t-text",
  muted: "--t-text-2",
  accent: "--t-accent-text",
  edge: "--t-text",
  halo: "--t-panel-solid",
};

/** The canvas draws with the same tokens as the style sheets, worked out by the browser. */
function palette(el: HTMLElement): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [name, token] of Object.entries(COLOURS)) out[name] = readColor(token);
  const { fontSize, fontFamily } = getComputedStyle(el);
  return { ...out, labelSize: fontSize, labelFont: fontFamily };
}

/** Calls back when the look changes: theme-kit replaces its style sheet or marks the page. */
function onLook(changed: () => void) {
  const watch = new MutationObserver(changed);
  watch.observe(document.head, { childList: true });
  watch.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "style"] });
  return () => watch.disconnect();
}

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}
const overlaps = (a: Box, others: Box[]) =>
  others.some((b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h);

export function GraphCanvas(props: {
  graph: Graph;
  /** Node drawn as the centre of attention. */
  focus?: string | null;
  /** Lowercased text; nodes whose name does not contain it are dimmed. */
  dim?: string;
  compact?: boolean;
  /** The colour of a node's group; its kind's colour otherwise. */
  colour?: (node: GraphNode) => string | undefined;
  onOpen: (node: GraphNode) => void;
  onHover?: (node: GraphNode | null) => void;
  /** Width at the left that a panel covers; the graph is fitted beside it. */
  inset?: number;
  /** Height at the foot that the legend covers. */
  foot?: number;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const live = useRef(props);
  live.current = props;
  // Positions survive data updates so the picture does not jump when a note is saved.
  const positions = useRef(new Map<string, { x: number; y: number }>());
  const redraw = useRef<() => void>(() => {});
  const refit = useRef<() => void>(() => {});

  useEffect(() => {
    const el = canvas.current;
    if (!el) return;
    const ctx = el.getContext("2d");
    if (!ctx) return;
    const compact = !!props.compact;
    let colors = palette(el);
    const nodes: SimNode[] = props.graph.nodes.map((n, i) => {
      const known = positions.current.get(n.id);
      const angle = i * 2.399963;
      const spread = 18 * Math.sqrt(i + 1);
      return {
        ...n,
        r: (compact ? 3.5 : 4) + Math.min(9, Math.sqrt(n.degree) * 1.6),
        x: known?.x ?? Math.cos(angle) * spread,
        y: known?.y ?? Math.sin(angle) * spread,
      };
    });
    const byId = new Map(nodes.map((n) => [n.id, n]));
    const links: SimLink[] = props.graph.edges
      .filter(([a, b]) => byId.has(a) && byId.has(b))
      .map(([a, b, strength]) => ({
        source: byId.get(a)!,
        target: byId.get(b)!,
        weight: strength ? WEIGHT[strength] : 0,
      }));
    const near = new Map<string, Set<string>>();
    for (const l of links) {
      (near.get(l.source.id) ?? near.set(l.source.id, new Set()).get(l.source.id)!).add(l.target.id);
      (near.get(l.target.id) ?? near.set(l.target.id, new Set()).get(l.target.id)!).add(l.source.id);
    }

    const sim: Simulation<SimNode, SimLink> = forceSimulation(nodes)
      .force(
        "link",
        forceLink<SimNode, SimLink>(links)
          .distance(compact ? 46 : 92)
          .strength(0.45),
      )
      .force(
        "charge",
        forceManyBody<SimNode>()
          .strength(compact ? -110 : -260)
          .distanceMax(420),
      )
      .force("x", forceX<SimNode>(0).strength(0.045))
      .force("y", forceY<SimNode>(0).strength(0.045))
      .force(
        "collide",
        forceCollide<SimNode>((n) => n.r + (compact ? 3 : 12)),
      )
      .stop();
    const fresh = nodes.some((n) => !positions.current.has(n.id));
    if (fresh) sim.tick(Math.min(260, 60 + nodes.length));

    const view = { x: 0, y: 0, k: 1 };
    let width = 0;
    let height = 0;
    let hovered: SimNode | null = null;
    let frame = 0;
    // Once the view was moved by hand, it is no longer fitted by itself.
    let touched = false;

    const fit = () => {
      if (nodes.length === 0 || width === 0) return;
      const xs = nodes.map((n) => n.x ?? 0);
      const ys = nodes.map((n) => n.y ?? 0);
      const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
      const pad = compact ? 56 : 90;
      const inset = live.current.inset ?? 0;
      const room = width - inset;
      const tall = height - (live.current.foot ?? 0);
      const k = Math.min(
        compact ? 1.4 : 1.6,
        (room - pad) / Math.max(40, maxX - minX),
        (tall - pad) / Math.max(40, maxY - minY),
      );
      view.k = Math.max(0.08, k);
      view.x = inset + room / 2 - ((minX + maxX) / 2) * view.k;
      view.y = tall / 2 - ((minY + maxY) / 2) * view.k;
    };

    const draw = () => {
      frame = 0;
      const { dim, focus } = live.current;
      const ratio = window.devicePixelRatio || 1;
      ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
      ctx.clearRect(0, 0, width, height);
      ctx.translate(view.x, view.y);
      ctx.scale(view.k, view.k);
      const active = hovered?.id ?? null;
      const around = active ? near.get(active) : null;
      const faded = (n: SimNode) =>
        active ? n.id !== active && !around?.has(n.id) : !!dim && !n.name.toLowerCase().includes(dim);

      for (const l of links) {
        ctx.lineWidth = Math.max(1, l.weight * 1.4) / view.k;
        const lit = active && (l.source.id === active || l.target.id === active);
        ctx.strokeStyle = lit ? colors.accent : colors.edge;
        ctx.globalAlpha = lit
          ? 0.75
          : active || (dim && (faded(l.source) || faded(l.target)))
            ? 0.04
            : 0.13 + l.weight * 0.09;
        ctx.beginPath();
        ctx.moveTo(l.source.x!, l.source.y!);
        ctx.lineTo(l.target.x!, l.target.y!);
        ctx.stroke();
      }
      for (const n of nodes) {
        ctx.globalAlpha = faded(n) ? 0.16 : 1;
        ctx.beginPath();
        ctx.arc(n.x!, n.y!, n.r, 0, Math.PI * 2);
        if (n.missing) {
          ctx.strokeStyle = colors.missing;
          ctx.lineWidth = 1.4 / view.k;
          ctx.setLineDash([3 / view.k, 3 / view.k]);
          ctx.stroke();
          ctx.setLineDash([]);
        } else {
          ctx.fillStyle = live.current.colour?.(n) ?? colors[n.kind] ?? colors.note;
          ctx.fill();
        }
        if (n.id === focus || n.id === active) {
          ctx.strokeStyle = colors.text;
          ctx.lineWidth = 2 / view.k;
          ctx.beginPath();
          ctx.arc(n.x!, n.y!, n.r + 3 / view.k, 0, Math.PI * 2);
          ctx.stroke();
        }
      }
      // Labels: always for the focus, the hovered node and its neighbours; for the rest when zoomed in
      // far enough that they do not pile up.
      const size = parseFloat(colors.labelSize) / view.k;
      ctx.font = `${size}px ${colors.labelFont}`;
      ctx.textAlign = "center";
      ctx.textBaseline = "top";
      const roomy = view.k > (compact ? 0.75 : 1.15) || nodes.length <= (compact ? 16 : 40);
      // A label that would lie over one already drawn waits for the pointer or a closer view. The
      // hovered node and the focus come first, then neighbours, then the best connected.
      const rank = (n: SimNode) =>
        (n.id === active ? 3e9 : n.id === focus ? 2e9 : around?.has(n.id) ? 1e9 : 0) + n.degree;
      const taken: Box[] = [];
      for (const n of [...nodes].sort((a, b) => rank(b) - rank(a))) {
        const special = n.id === focus || n.id === active || around?.has(n.id);
        // Zoomed out, only well-connected notes keep a label.
        if (!special && (faded(n) || (!roomy && n.degree < 6))) continue;
        const name = titleOf(n.name, n.kind);
        const most = compact ? 24 : 34;
        const label = name.length > most ? `${name.slice(0, most - 2)}…` : name;
        const wide = ctx.measureText(label).width;
        // In the small picture a name keeps inside it.
        const from = (4 - view.x) / view.k;
        const to = (width - 4 - view.x) / view.k - wide;
        const left = n.x! - wide / 2;
        const x = compact ? Math.max(from, Math.min(to, left)) : left;
        const box = { x, y: n.y! + n.r + 3 / view.k, w: wide, h: size * 1.25 };
        if (n.id !== active && n.id !== focus && overlaps(box, taken)) continue;
        taken.push(box);
        ctx.globalAlpha = faded(n) ? 0.2 : special ? 1 : 0.82;
        ctx.lineWidth = 3 / view.k;
        ctx.strokeStyle = colors.halo;
        ctx.strokeText(label, x + wide / 2, box.y);
        ctx.fillStyle = special ? colors.text : colors.muted;
        ctx.fillText(label, x + wide / 2, box.y);
      }
      ctx.globalAlpha = 1;
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(draw);
    };
    redraw.current = schedule;
    refit.current = () => {
      fit();
      schedule();
    };

    const resize = () => {
      const rect = el.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) return;
      width = rect.width;
      height = rect.height;
      const ratio = window.devicePixelRatio || 1;
      el.width = Math.round(width * ratio);
      el.height = Math.round(height * ratio);
      if (!touched) fit();
      schedule();
    };
    const observer = new ResizeObserver(resize);
    // In device pixels, so that a change of zoom counts where the size on the page stays the same.
    observer.observe(el, { box: "device-pixel-content-box" });
    resize();

    sim.on("tick", () => {
      for (const n of nodes) positions.current.set(n.id, { x: n.x!, y: n.y! });
      schedule();
    });
    // The nodes still settle after the first fit: fit once more when they rest, unless the view was
    // already moved by hand.
    const touch = (e: Event) => {
      if (!compact || e.type !== "wheel" || (e as WheelEvent).ctrlKey) touched = true;
    };
    el.addEventListener("pointerdown", touch);
    el.addEventListener("wheel", touch, { passive: true });
    sim.on("end", () => {
      if (touched) return;
      fit();
      schedule();
    });
    if (fresh) sim.alpha(0.12).restart();
    for (const n of nodes) positions.current.set(n.id, { x: n.x!, y: n.y! });

    const stopLook = onLook(() => {
      colors = palette(el);
      schedule();
    });

    const toWorld = (e: MouseEvent) => {
      const rect = el.getBoundingClientRect();
      return { x: (e.clientX - rect.left - view.x) / view.k, y: (e.clientY - rect.top - view.y) / view.k };
    };
    const pick = (e: MouseEvent): SimNode | null => {
      const p = toWorld(e);
      let best: SimNode | null = null;
      let bestD = Infinity;
      for (const n of nodes) {
        const d = Math.hypot(n.x! - p.x, n.y! - p.y);
        if (d < n.r + 6 / view.k && d < bestD) {
          best = n;
          bestD = d;
        }
      }
      return best;
    };

    let drag: {
      node: SimNode | null;
      startX: number;
      startY: number;
      moved: boolean;
      vx: number;
      vy: number;
    } | null = null;
    const onDown = (e: MouseEvent) => {
      if (e.button !== 0) return;
      drag = { node: pick(e), startX: e.clientX, startY: e.clientY, moved: false, vx: view.x, vy: view.y };
      el.classList.add("dragging");
    };
    const onMove = (e: MouseEvent) => {
      if (drag) {
        const dx = e.clientX - drag.startX;
        const dy = e.clientY - drag.startY;
        if (Math.abs(dx) + Math.abs(dy) > 3) drag.moved = true;
        if (drag.node && drag.moved) {
          const p = toWorld(e);
          drag.node.fx = p.x;
          drag.node.fy = p.y;
          sim.alphaTarget(0.25).restart();
        } else if (!drag.node) {
          view.x = drag.vx + dx;
          view.y = drag.vy + dy;
          schedule();
        }
        return;
      }
      if (e.target !== el) return;
      const over = pick(e);
      if (over !== hovered) {
        hovered = over;
        el.style.cursor = over ? "pointer" : "";
        live.current.onHover?.(over);
        schedule();
      }
    };
    const onUp = (e: MouseEvent) => {
      if (!drag) return;
      const { node, moved } = drag;
      drag = null;
      el.classList.remove("dragging");
      if (node) {
        node.fx = null;
        node.fy = null;
        sim.alphaTarget(0);
        if (!moved && e.target === el) live.current.onOpen(node);
      }
    };
    const onWheel = (e: WheelEvent) => {
      // The small one lies in a panel that scrolls: only with Ctrl is the wheel its own.
      if (compact && !e.ctrlKey) return;
      e.preventDefault();
      const rect = el.getBoundingClientRect();
      const [mx, my] = [e.clientX - rect.left, e.clientY - rect.top];
      const k = Math.min(5, Math.max(0.06, view.k * Math.exp(-e.deltaY * 0.0014)));
      view.x = mx - ((mx - view.x) / view.k) * k;
      view.y = my - ((my - view.y) / view.k) * k;
      view.k = k;
      schedule();
    };
    const onLeave = () => {
      if (hovered) {
        hovered = null;
        live.current.onHover?.(null);
        schedule();
      }
    };
    const onDouble = () => {
      fit();
      schedule();
    };
    el.addEventListener("mousedown", onDown);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    el.addEventListener("wheel", onWheel, { passive: false });
    el.addEventListener("mouseleave", onLeave);
    el.addEventListener("dblclick", onDouble);
    return () => {
      sim.stop();
      observer.disconnect();
      stopLook();
      el.removeEventListener("pointerdown", touch);
      el.removeEventListener("wheel", touch);
      cancelAnimationFrame(frame);
      el.removeEventListener("mousedown", onDown);
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      el.removeEventListener("wheel", onWheel);
      el.removeEventListener("mouseleave", onLeave);
      el.removeEventListener("dblclick", onDouble);
    };
  }, [props.graph, props.compact]);

  useEffect(() => redraw.current(), [props.dim, props.focus, props.colour]);
  useEffect(() => refit.current(), [props.inset]);

  const count = props.graph.nodes.length;
  return (
    <canvas
      ref={canvas}
      className="graph-canvas"
      role="img"
      aria-label={`Graph of ${count} ${count === 1 ? "note" : "notes"} and ${props.graph.edges.length} links`}
    />
  );
}
