// JSON Canvas 1.0 (https://jsoncanvas.org/spec/1.0/). The objects read from a file are kept as
// they are, so fields and card types the app does not know survive a save.

/** A preset "1" to "6" or a hex colour "#RRGGBB". */
export type CanvasColor = string;
export type Side = "top" | "right" | "bottom" | "left";
export type EdgeEnd = "none" | "arrow";
export type BackgroundStyle = "cover" | "ratio" | "repeat";

export interface CanvasNode {
  id: string;
  /** "text", "file", "link" or "group"; anything else is kept and shown as an unknown card. */
  type: string;
  x: number;
  y: number;
  width: number;
  height: number;
  color?: CanvasColor;
  text?: string;
  file?: string;
  subpath?: string;
  url?: string;
  label?: string;
  background?: string;
  backgroundStyle?: BackgroundStyle;
  [field: string]: unknown;
}

export interface CanvasEdge {
  id: string;
  fromNode: string;
  toNode: string;
  fromSide?: Side;
  toSide?: Side;
  /** Absent means "none". */
  fromEnd?: EdgeEnd;
  /** Absent means "arrow". */
  toEnd?: EdgeEnd;
  color?: CanvasColor;
  label?: string;
  [field: string]: unknown;
}

/** The order of `nodes` is the z-order, first at the bottom. */
export interface CanvasDoc {
  nodes: CanvasNode[];
  edges: CanvasEdge[];
  [field: string]: unknown;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}
