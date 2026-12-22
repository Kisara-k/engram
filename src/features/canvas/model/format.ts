// Reading and writing `.canvas` files. The written form is Obsidian's: tabs, one item per line.
import type { CanvasDoc, CanvasEdge, CanvasNode } from "./types";

export class CanvasParseError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "CanvasParseError";
  }
}

type Fields = Record<string, unknown>;

const isObject = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const REQUIRED_TEXT: Record<string, string> = { text: "text", file: "file", link: "url" };

function items(root: Fields, key: "nodes" | "edges"): Fields[] {
  const value = root[key] ?? [];
  if (!Array.isArray(value) || !value.every(isObject))
    throw new CanvasParseError(`"${key}" is not a list of objects.`);
  const seen = new Set<unknown>();
  for (const [index, item] of value.entries()) {
    if (typeof item.id !== "string") throw new CanvasParseError(`${key}[${index}] has no id.`);
    if (seen.has(item.id)) throw new CanvasParseError(`${key} uses the id "${item.id}" twice.`);
    seen.add(item.id);
  }
  return value;
}

function checkNode(node: Fields) {
  const at = `Card "${String(node.id)}"`;
  if (typeof node.type !== "string") throw new CanvasParseError(`${at} has no type.`);
  for (const key of ["x", "y", "width", "height"])
    if (!Number.isFinite(node[key])) throw new CanvasParseError(`${at} has no number for "${key}".`);
  const needed = Object.keys(REQUIRED_TEXT).includes(node.type) ? REQUIRED_TEXT[node.type] : null;
  if (needed && typeof node[needed] !== "string") throw new CanvasParseError(`${at} has no "${needed}".`);
}

function checkEdge(edge: Fields) {
  for (const key of ["fromNode", "toNode"])
    if (typeof edge[key] !== "string")
      throw new CanvasParseError(`Connection "${String(edge.id)}" has no "${key}".`);
}

/** An empty file is an empty canvas. Throws `CanvasParseError` for anything that is not JSON Canvas. */
export function parseCanvas(source: string): CanvasDoc {
  const text = source.replace(/^\uFEFF/, "").trim();
  let root: unknown;
  try {
    root = text === "" ? {} : JSON.parse(text);
  } catch (error) {
    throw new CanvasParseError(`Not valid JSON: ${error instanceof Error ? error.message : String(error)}`);
  }
  if (!isObject(root)) throw new CanvasParseError("The file is not a JSON object.");
  const nodes = items(root, "nodes");
  const edges = items(root, "edges");
  nodes.forEach(checkNode);
  edges.forEach(checkEdge);
  return { ...root, nodes: nodes as CanvasNode[], edges: edges as CanvasEdge[] };
}

function list(values: unknown[]): string {
  if (values.length === 0) return "[]";
  return `[\n${values.map((v) => `\t\t${JSON.stringify(v)}`).join(",\n")}\n\t]`;
}

export function serializeCanvas(doc: CanvasDoc): string {
  const members = Object.entries(doc)
    .filter(([, value]) => value !== undefined)
    .map(([key, value]) => {
      const body = key === "nodes" || key === "edges" ? list(value as unknown[]) : JSON.stringify(value);
      return `\t${JSON.stringify(key)}:${body}`;
    });
  return `{\n${members.join(",\n")}\n}`;
}
