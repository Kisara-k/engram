// The vault as a graph, with filters by text, type, and scope (whole vault or around the open note).
import { Network } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, type Graph, type GraphNode } from "../../core/api";
import { KIND_LABEL, kindColor, useStore } from "../../core/store";
import { localGraph } from "../../core/text";
import { Empty } from "../../design/ui";
import { GraphCanvas } from "./GraphCanvas";
import "./graph.css";

const LEGEND = ["idea", "source", "concept", "journal", "note"];

export function GraphView() {
  const revision = useStore((s) => s.revision);
  const current = useStore((s) => s.current);
  const currentName = useStore((s) => s.listing.notes.find((n) => n.path === s.current)?.name);
  const { open, openTarget, fail } = useStore.getState();

  const [graph, setGraph] = useState<Graph | null>(null);
  const [query, setQuery] = useState("");
  const [off, setOff] = useState<Set<string>>(new Set(["source-text"]));
  const [showMissing, setShowMissing] = useState(false);
  const [hideLoose, setHideLoose] = useState(false);
  const [scope, setScope] = useState<"all" | "local">("all");
  const [depth, setDepth] = useState(2);
  const [hover, setHover] = useState<GraphNode | null>(null);

  useEffect(() => {
    api.graph().then(setGraph).catch(fail);
  }, [revision, fail]);

  const counts = useMemo(() => {
    const out: Record<string, number> = {};
    for (const n of graph?.nodes ?? []) out[n.kind] = (out[n.kind] ?? 0) + 1;
    return out;
  }, [graph]);

  const shown = useMemo(() => {
    if (!graph) return null;
    const base = scope === "local" && current ? localGraph(graph, current, depth) : graph;
    const keep = new Set(
      base.nodes
        .filter((n) => (n.missing ? showMissing : !off.has(n.kind)) && !(hideLoose && n.degree === 0))
        .map((n) => n.id),
    );
    return {
      nodes: base.nodes.filter((n) => keep.has(n.id)),
      edges: base.edges.filter(([a, b]) => keep.has(a) && keep.has(b)),
    };
  }, [graph, scope, current, depth, off, showMissing, hideLoose]);

  if (!graph || !shown) return <div className="main single" />;
  if (graph.nodes.length === 0) {
    return (
      <div className="main single">
        <section className="panel glass">
          <Empty icon={<Network aria-hidden />} title="Nothing to draw yet">
            <p>Notes appear here as dots, and every [[link]] between them as a line.</p>
          </Empty>
        </section>
      </div>
    );
  }

  const toggle = (kind: string) =>
    setOff((old) => {
      const next = new Set(old);
      if (!next.delete(kind)) next.add(kind);
      return next;
    });

  return (
    <div className="main single">
      <section className="graph-wrap glass" aria-label="Graph">
        <GraphCanvas
          graph={shown}
          focus={current}
          dim={query.trim().toLowerCase()}
          onHover={setHover}
          onOpen={(n) => (n.missing ? void openTarget(n.name, current ?? "") : open(n.id))}
        />
        <div className="graph-controls glass">
          <input
            className="input"
            placeholder="Find in graph"
            aria-label="Find in graph"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div className="segmented" role="group" aria-label="Scope">
            <button type="button" aria-pressed={scope === "all"} onClick={() => setScope("all")}>
              Whole vault
            </button>
            <button
              type="button"
              aria-pressed={scope === "local"}
              disabled={!current}
              title={currentName ? `Notes near "${currentName}"` : "Open a note first"}
              onClick={() => setScope("local")}
            >
              Around open note
            </button>
          </div>
          {scope === "local" && (
            <label className="field">
              Distance: {depth} {depth === 1 ? "link" : "links"}
              <input
                type="range"
                min={1}
                max={4}
                value={depth}
                onChange={(e) => setDepth(Number(e.target.value))}
              />
            </label>
          )}
          <div className="legend" role="group" aria-label="Note types shown">
            {LEGEND.map((kind) => (
              <button key={kind} type="button" aria-pressed={!off.has(kind)} onClick={() => toggle(kind)}>
                <span className="dot" style={{ background: kindColor(kind) }} aria-hidden />
                {KIND_LABEL[kind]}
                <span className="count">{counts[kind] ?? 0}</span>
              </button>
            ))}
          </div>
          <label className="check-row">
            <input type="checkbox" checked={showMissing} onChange={(e) => setShowMissing(e.target.checked)} />
            Notes not created yet
          </label>
          <label className="check-row">
            <input type="checkbox" checked={!off.has("source-text")} onChange={() => toggle("source-text")} />
            Source texts
          </label>
          <label className="check-row">
            <input type="checkbox" checked={hideLoose} onChange={(e) => setHideLoose(e.target.checked)} />
            Hide notes without links
          </label>
        </div>
        <div className="graph-info glass" role="status">
          {hover
            ? `${hover.name} · ${hover.missing ? "not created yet" : (KIND_LABEL[hover.kind] ?? hover.kind)} · ${hover.degree} ${hover.degree === 1 ? "link" : "links"}`
            : `${shown.nodes.length} notes, ${shown.edges.length} links. Scroll to zoom, drag to move, double-click to fit.`}
        </div>
      </section>
    </div>
  );
}
