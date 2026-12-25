// What the tools need from the canvas surface, and what the shell hands in from outside it.
import type { CanvasDoc, Rect } from "../model";

/** Wired by the shell. An action whose source is missing is not offered. */
export interface CanvasSources {
  /** Asks the person for a note; null when they cancel. */
  pickNote?: () => Promise<string | null>;
  /** Asks the person for an image; null when they cancel. */
  pickImage?: () => Promise<string | null>;
  /** The headings of a note, in order, without their marks. */
  headingsOf?: (file: string) => Promise<string[]>;
  /** Makes a note with this text and resolves to its path. */
  createNote?: (text: string) => Promise<string | null>;
}

export interface Point {
  x: number;
  y: number;
}

export interface Selection {
  nodes: ReadonlySet<string>;
  edges: ReadonlySet<string>;
}

/** The surface as the tools see it. */
export interface CanvasApi {
  /** The board as shown. */
  doc: CanvasDoc;
  /** The board with the text still being typed put in: what an edit starts from. */
  current(): CanvasDoc;
  selection: Selection;
  /** Nothing can change: the person's switch, the shell's, or an open conflict. */
  locked: boolean;
  /** The person's read-only switch, and whether the shell has fixed it on. */
  readOnly: boolean;
  readOnlyFixed: boolean;
  canUndo: boolean;
  canRedo: boolean;
  snap: { grid: boolean; cards: boolean };
  sources: CanvasSources;
  /** One gesture: one undo step and one save named `label`. */
  edit(doc: CanvasDoc, label: string): void;
  select(nodes: Iterable<string>, edges?: Iterable<string>): void;
  /** Opens the text of a card, the name of a group or the label of a connection. */
  editText(id: string): void;
  /** What can be seen of the board, clear of the toolbar, and a screen point, in board coordinates. */
  view(): Rect;
  toBoard(clientX: number, clientY: number): Point;
  /** Puts the keyboard on a card, or on the board. */
  focus(card?: string): void;
  fit(ids?: ReadonlySet<string>): void;
  /** Moves the board, at the same zoom, until `rect` is in the middle. */
  show(rect: Rect): void;
  undo(): void;
  redo(): void;
  remove(): void;
  duplicate(): void;
  toggleReadOnly(): void;
  toggleSnap(kind: "grid" | "cards"): void;
  openNote(file: string, subpath?: string): void;
  openLink(url: string): void;
}
