// The part of the graph a small picture has room for, and what a line in it says. Pure.
import type { Graph, GraphNode, TieRelation } from "../../core/api";
import { localGraph, titleOf } from "../../core/text";

const WEIGHT = { weak: 1, medium: 2, strong: 3 };

/** The item with its nearest neighbours, `limit` nodes at most: linked ones first, the strongest
 * before the others, then what those link to, the best connected first. */
export function nearest(graph: Graph, focus: string, limit = 14): Graph {
  const around = localGraph(graph, focus, 2);
  const nodes = new Map(around.nodes.filter((n) => !n.missing).map((n) => [n.id, n]));
  const own = nodes.get(focus);
  if (!own) return { nodes: [], edges: [] };
  const direct = new Map<string, number>();
  for (const [a, b, strength] of around.edges) {
    const other = a === focus ? b : b === focus ? a : null;
    if (other) direct.set(other, Math.max(direct.get(other) ?? 0, strength ? WEIGHT[strength] : 0));
  }
  const rank = (n: GraphNode) => (direct.has(n.id) ? 1e6 * (1 + direct.get(n.id)!) : 0) + n.degree;
  const others = [...nodes.values()]
    .filter((n) => n.id !== focus)
    .sort((a, b) => rank(b) - rank(a) || a.id.localeCompare(b.id))
    .slice(0, limit - 1);
  const keep = new Set([focus, ...others.map((n) => n.id)]);
  // What is left of a second step without the first one would hang in the air.
  for (const n of others)
    if (
      !direct.has(n.id) &&
      !around.edges.some(
        ([a, b]) =>
          (a === n.id && direct.has(b) && keep.has(b)) || (b === n.id && direct.has(a) && keep.has(a)),
      )
    )
      keep.delete(n.id);
  return {
    nodes: [own, ...others].filter((n) => keep.has(n.id)),
    edges: around.edges.filter(([a, b]) => keep.has(a) && keep.has(b)),
  };
}

const VERBS: Record<TieRelation, string> = {
  supports: "supports",
  contradicts: "contradicts",
  example_of: "is an example of",
  applies_to: "applies to",
  source: "comes from",
  concept: "shares the concept",
};

/** How a node is connected with the item the picture is about. */
export function relationText(graph: Graph, focus: string, node: GraphNode): string {
  const name = titleOf(node.name, node.kind);
  if (node.id === focus) return name;
  const said: string[] = [];
  let linked = false;
  for (const [a, b, strength, relation] of graph.edges) {
    const out = a === focus && b === node.id;
    if (!out && !(a === node.id && b === focus)) continue;
    linked = true;
    if (!relation) continue;
    const verb = VERBS[relation];
    said.push(`${out ? `This ${verb} ${name}` : `${name} ${verb} this`}${strength ? ` (${strength})` : ""}`);
  }
  if (said.length > 0) return `${said.join(". ")}.`;
  if (linked) return `Linked with ${name}.`;
  const near = new Set(graph.edges.flatMap(([a, b]) => (a === node.id ? [b] : b === node.id ? [a] : [])));
  const between = graph.nodes.find(
    (n) =>
      near.has(n.id) &&
      graph.edges.some(([a, b]) => (a === focus && b === n.id) || (b === focus && a === n.id)),
  );
  return between ? `${name}, through ${titleOf(between.name, between.kind)}.` : name;
}
