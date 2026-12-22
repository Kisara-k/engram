// The second brain as a graph: narrowed by topic, kind and text, coloured by group, with a
// connection drawn by its strength.
import { SlidersHorizontal } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, type Graph, type GraphNode, type TagNode } from "../../core/api";
import { errorMessage } from "../../core/api/app";
import { KIND_LABEL, kindColor, lastItem, useStore } from "../../core/store";
import { localGraph, titleOf } from "../../core/text";
import { EmptyState, ErrorState, LoadingRows } from "../../design/ui";
import { GraphCanvas } from "./GraphCanvas";
import { Groups } from "./Groups";
import "./graph.css";

const LEGEND = ["idea", "source", "concept", "question", "journal", "note"];
/** The open panel and its margins (graph.css). */
const PANEL_WIDTH = 294;

const flatten = (nodes: TagNode[]): string[] => nodes.flatMap((n) => [n.tag, ...flatten(n.children)]);
const under = (node: GraphNode, topic: string) => {
  const wanted = topic.toLowerCase();
  return node.tags.some((t) => t.toLowerCase() === wanted || t.toLowerCase().startsWith(`${wanted}/`));
};

export function GraphView() {
  const revision = useStore((s) => s.revision);
  const current = useStore(lastItem);
  const currentName = useStore((s) => s.listing.notes.find((n) => n.path === lastItem(s))?.name);
  const { open, openTarget } = useStore.getState();

  const [graph, setGraph] = useState<Graph | null>(null);
  const [query, setQuery] = useState("");
  const [off, setOff] = useState<Set<string>>(new Set(["source-text"]));
  const [showMissing, setShowMissing] = useState(false);
  const [hideLoose, setHideLoose] = useState(false);
  const [scope, setScope] = useState<"all" | "local">("all");
  const [depth, setDepth] = useState(2);
  const [hover, setHover] = useState<GraphNode | null>(null);
  const [topics, setTopics] = useState<string[]>([]);
  const [topic, setTopic] = useState("");
  const [panel, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let live = true;
    Promise.all([api.graph(), api.tagsTree()])
      .then(([found, tree]) => {
        if (!live) return;
        setGraph(found);
        setTopics(flatten(tree));
        setError(null);
      })
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [revision, attempt]);

  const groups = useStore((s) => s.info?.settings.graph_groups);
  const colour = useMemo(
    () => (node: GraphNode) =>
      groups?.find((g) => (g.kind === "type" ? node.kind === g.value : under(node, g.value)))?.color,
    [groups],
  );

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
        .filter(
          (n) =>
            (n.missing ? showMissing : !off.has(n.kind)) &&
            !(hideLoose && n.degree === 0) &&
            (!topic || under(n, topic)),
        )
        .map((n) => n.id),
    );
    return {
      nodes: base.nodes.filter((n) => keep.has(n.id)),
      edges: base.edges.filter(([a, b]) => keep.has(a) && keep.has(b)),
    };
  }, [graph, scope, current, depth, off, showMissing, hideLoose, topic]);

  if (error)
    return (
      <div className="main single">
        <section className="panel glass" aria-label="Graph">
          <ErrorState
            title="The graph could not be loaded."
            reason={error}
            actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
          />
        </section>
      </div>
    );
  if (!graph || !shown)
    return (
      <div className="main single">
        <section className="panel glass" aria-label="Graph">
          <LoadingRows label="Loading the graph" />
        </section>
      </div>
    );
  if (graph.nodes.length === 0) {
    return (
      <div className="main single">
        <section className="panel glass" aria-label="Graph">
          <EmptyState
            action={{
              label: "Add a source",
              primary: true,
              onClick: () => void useStore.getState().go({ at: "add_source" }),
            }}
          >
            What you add appears here as dots, and every connection as a line.
          </EmptyState>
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
          colour={colour}
          focus={current}
          dim={query.trim().toLowerCase()}
          onHover={setHover}
          inset={panel ? PANEL_WIDTH : 0}
          foot={panel ? 0 : 40}
          onOpen={(n) => void (n.missing ? openTarget(n.name, current ?? "") : open(n.id))}
        />
        <button
          type="button"
          className="soft-button graph-toggle glass"
          aria-expanded={panel}
          aria-controls="graph-controls"
          onClick={() => setOpen(!panel)}
        >
          <SlidersHorizontal aria-hidden /> Filters and colours
        </button>
        <div className="graph-controls glass" id="graph-controls" hidden={!panel}>
          <label className="field">
            Topic
            <select value={topic} onChange={(e) => setTopic(e.target.value)}>
              <option value="">All topics</option>
              {topics.map((tag) => (
                <option key={tag} value={tag}>
                  {tag}
                </option>
              ))}
            </select>
          </label>
          <input
            className="input"
            placeholder="Find in graph"
            aria-label="Find in graph"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div className="segmented" role="group" aria-label="Scope">
            <button type="button" aria-pressed={scope === "all"} onClick={() => setScope("all")}>
              Everything
            </button>
            <button
              type="button"
              aria-pressed={scope === "local"}
              disabled={!current}
              title={currentName ? `Notes near "${currentName}"` : "Open a note first"}
              onClick={() => setScope("local")}
            >
              Around last note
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
          <div className="legend" role="group" aria-label="Kinds shown">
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
            Linked but not written
          </label>
          <label className="check-row">
            <input type="checkbox" checked={!off.has("source-text")} onChange={() => toggle("source-text")} />
            Source texts
          </label>
          <label className="check-row">
            <input type="checkbox" checked={hideLoose} onChange={(e) => setHideLoose(e.target.checked)} />
            Hide what is not connected
          </label>
          <Groups topics={topics} />
        </div>
        {!panel && (
          <ul className="graph-legend glass" aria-label="Legend">
            {LEGEND.filter((kind) => !off.has(kind) && (counts[kind] ?? 0) > 0).map((kind) => (
              <li key={kind}>
                <span className="dot" style={{ background: kindColor(kind) }} aria-hidden />
                {KIND_LABEL[kind]}
              </li>
            ))}
          </ul>
        )}
        <div className="graph-info glass" role="status">
          {hover
            ? `${titleOf(hover.name, hover.kind)} · ${hover.missing ? "not created yet" : (KIND_LABEL[hover.kind] ?? hover.kind)} · ${hover.degree} ${hover.degree === 1 ? "connection" : "connections"}`
            : shown.nodes.length === 0
              ? "Nothing matches these filters."
              : `${shown.nodes.length} shown, ${shown.edges.length} connections. Heavier lines are stronger.`}
        </div>
      </section>
    </div>
  );
}
