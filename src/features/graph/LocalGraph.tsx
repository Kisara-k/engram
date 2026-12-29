// The nearest neighbours of one item, small enough for the side panel. Folded it asks for nothing
// and draws nothing; open it rests once its nodes have settled.
import { ChevronDown, ChevronRight } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Graph, type GraphNode } from "../../core/api";
import { useStore } from "../../core/store";
import { useGroupColour } from "./colour";
import { GraphCanvas } from "./GraphCanvas";
import { nearest, relationText } from "./near";

const KEY = "engram.local-graph";
/** Every save changes the second brain: the graph is read again when that has been quiet. */
const QUIET = 1500;

export function LocalGraph(props: { path: string }) {
  const { path } = props;
  const revision = useStore((s) => s.revision);
  const [open, setOpen] = useState(() => localStorage.getItem(KEY) !== "folded");
  const [graph, setGraph] = useState<Graph | null>(null);
  const [hover, setHover] = useState<GraphNode | null>(null);
  const colour = useGroupColour();
  const drawn = useRef("");

  useEffect(() => {
    if (!open) return;
    let alive = true;
    const read = () =>
      api.graph().then(
        (all) => {
          if (!alive) return;
          const found = nearest(all, path);
          // The same picture is not laid out again.
          const now = JSON.stringify(found);
          if (now === drawn.current) return;
          drawn.current = now;
          setGraph(found);
          setHover(null);
        },
        () => {},
      );
    const timer = window.setTimeout(() => void read(), drawn.current ? QUIET : 0);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [open, path, revision]);

  const toggle = () => {
    localStorage.setItem(KEY, open ? "folded" : "open");
    setOpen(!open);
  };
  const show = useCallback((n: GraphNode) => void useStore.getState().open(n.id), []);

  const alone = graph !== null && graph.nodes.length < 2;
  return (
    <>
      <div className="section-label local-graph-head">
        <button type="button" className="local-graph-fold" aria-expanded={open} onClick={toggle}>
          {open ? <ChevronDown aria-hidden /> : <ChevronRight aria-hidden />} Nearby
        </button>
        {open && !alone && graph && (
          <button
            type="button"
            className="btn ghost small"
            onClick={() => void useStore.getState().go({ at: "graph", around: path })}
          >
            Open in graph
          </button>
        )}
      </div>
      {open && alone && <p className="hint conn-note">Nothing is connected with this yet.</p>}
      {open && graph && !alone && (
        <>
          <div className="local-graph">
            <GraphCanvas
              compact
              graph={graph}
              focus={path}
              colour={colour}
              onHover={setHover}
              onOpen={show}
            />
          </div>
          <p className="local-graph-said">
            {hover ? relationText(graph, path, hover) : "Point at a dot to see how it is connected."}
          </p>
        </>
      )}
    </>
  );
}
