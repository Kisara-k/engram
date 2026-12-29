// Search, connections, graph, link resolution and health. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { Strength } from "./ai";
import type { TieRelation } from "./knowledge";
import type { NoteMeta } from "./notes";

export interface LinkRef {
  path: string;
  name: string;
  kind: string;
  line: number;
  context: string;
}
export interface Outgoing {
  target: string;
  path: string | null;
  name: string;
  kind: string | null;
}
export interface Related {
  path: string;
  name: string;
  kind: string;
  score: number;
  reasons: string[];
  linked: boolean;
}
export interface Heading {
  level: number;
  text: string;
  line: number;
}
export interface Connections {
  backlinks: LinkRef[];
  outgoing: Outgoing[];
  mentions: LinkRef[];
  related: Related[];
  headings: Heading[];
}
export interface SearchHit {
  path: string;
  name: string;
  kind: string;
  snippet: string;
  /** The passage of a reading copy the match is in (library search only). */
  block?: string;
  /** The heading the excerpt stands under. */
  section?: string;
  /** The best place the words were found in. */
  matched: "title" | "alias" | "heading" | "text";
  /** False when it holds only some of the words. */
  all_words: boolean;
  /** Found by words spelled nearly like those typed. */
  near?: boolean;
  /** A newer idea took its place (`superseded_by`). */
  replaced?: boolean;
}
export interface GraphNode {
  id: string;
  name: string;
  kind: string;
  tags: string[];
  degree: number;
  missing: boolean;
}
export interface Graph {
  nodes: GraphNode[];
  /** Source, target and the strongest connection the source writes to it, with its relation. */
  edges: [string, string, (Strength | null)?, (TieRelation | null)?][];
}
export interface Health {
  unresolved: { target: string; sources: LinkRef[] }[];
  orphans: NoteMeta[];
  empty: NoteMeta[];
  untagged: NoteMeta[];
  stats: { notes: number; links: number; words: number; tags: number };
}

export const searchApi = {
  search: (query: string, limit = 30) => invoke<SearchHit[]>("search", { query, limit }),
  librarySearch: (query: string, limit = 30) => invoke<SearchHit[]>("library_search", { query, limit }),
  connections: (path: string) => invoke<Connections>("connections", { path }),
  graph: () => invoke<Graph>("graph"),
  health: () => invoke<Health>("health"),
  resolve: (target: string, from: string) => invoke<string | null>("resolve_link", { target, from }),
};
