// The colour of a node by the owner's groups, the same in the graph and in the small one.
import { useMemo } from "react";
import type { GraphNode } from "../../core/api";
import { useStore } from "../../core/store";

export const under = (node: GraphNode, topic: string) => {
  const wanted = topic.toLowerCase();
  return node.tags.some((t) => t.toLowerCase() === wanted || t.toLowerCase().startsWith(`${wanted}/`));
};

/** The colour of a node's group; undefined for its kind's own. */
export function useGroupColour() {
  const groups = useStore((s) => s.info?.settings.graph_groups);
  return useMemo(
    () => (node: GraphNode) =>
      groups?.find((g) => (g.kind === "type" ? node.kind === g.value : under(node, g.value)))?.color,
    [groups],
  );
}
