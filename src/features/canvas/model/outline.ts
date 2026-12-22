// A canvas as plain text, for the Assistant: groups with what they hold, cards, connections.
import { groupMembers } from "./geometry";
import type { CanvasDoc, CanvasNode } from "./types";

const oneLine = (text: string, limit: number) => {
  const flat = text.replace(/\s+/g, " ").trim();
  return flat.length > limit ? `${flat.slice(0, limit)}...` : flat;
};

function name(node: CanvasNode, limit: number): string {
  switch (node.type) {
    case "text":
      return `text "${oneLine(node.text ?? "", limit)}"`;
    case "file":
      return `file ${node.file ?? ""}${node.subpath ?? ""}`;
    case "link":
      return `link ${node.url ?? ""}`;
    case "group":
      return `group "${node.label ?? ""}"`;
    default:
      return `${node.type} card`;
  }
}

export function outline(doc: CanvasDoc, limit = 500): string {
  const byId = new Map(doc.nodes.map((n) => [n.id, n]));
  const lines = doc.nodes.map((node) => {
    if (node.type !== "group") return `- [${node.id}] ${name(node, limit)}`;
    const members = groupMembers(doc, node.id).map((m) => m.id);
    return `- [${node.id}] ${name(node, limit)} holds ${members.join(", ") || "nothing"}`;
  });
  const connections = doc.edges.map((edge) => {
    const end = (id: string) => (byId.has(id) ? `[${id}]` : `[${id}, missing]`);
    const back = edge.fromEnd === "arrow" ? "<" : "";
    const forward = (edge.toEnd ?? "arrow") === "arrow" ? ">" : "";
    const label = edge.label ? ` "${oneLine(edge.label, limit)}"` : "";
    return `- ${end(edge.fromNode)} ${back}-${forward} ${end(edge.toNode)}${label}`;
  });
  return [
    `Cards (${doc.nodes.length}):`,
    ...lines,
    `Connections (${doc.edges.length}):`,
    ...connections,
  ].join("\n");
}
