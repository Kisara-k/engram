// One open canvas: loading, the undo stack, saving each gesture, and changes made on disk.
import {
  CanvasParseError,
  commit,
  createUndoStack,
  parseCanvas,
  redo,
  serializeCanvas,
  undo,
  type CanvasDoc,
  type UndoStack,
} from "../model";

/** Wired to the engine by the shell. `save` records one History entry named `label`. */
export interface CanvasIO {
  load(path: string): Promise<string>;
  save(path: string, text: string, label: string): Promise<void>;
}

export interface CanvasState {
  status: "loading" | "ready" | "error";
  /** Why the canvas could not be loaded or read. */
  error: string | null;
  stack: UndoStack<CanvasDoc>;
  saveError: string | null;
  /** The file changed on disk while this canvas held something unsaved. */
  conflict: boolean;
}

export type DiskChange = "same" | "adopted" | "conflict" | "unreadable";

const message = (error: unknown) =>
  error instanceof CanvasParseError
    ? "The file is damaged or is not a board. It is left as it is."
    : error instanceof Error
      ? error.message
      : String(error);
const EMPTY: CanvasDoc = { nodes: [], edges: [] };

export class CanvasSession {
  private state: CanvasState = {
    status: "loading",
    error: null,
    stack: createUndoStack(EMPTY),
    saveError: null,
    conflict: false,
  };
  private listeners = new Set<() => void>();
  /** The text the file is known to hold: what was last loaded or saved. */
  private written = "";
  private theirs: string | null = null;
  private queue: Promise<void> = Promise.resolve();

  constructor(
    readonly path: string,
    private io: CanvasIO,
  ) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };
  getState = () => this.state;

  private set(patch: Partial<CanvasState>) {
    this.state = { ...this.state, ...patch };
    for (const listener of this.listeners) listener();
  }

  async open(): Promise<void> {
    this.set({ status: "loading", error: null });
    try {
      this.adopt(await this.io.load(this.path));
    } catch (error) {
      this.set({ status: "error", error: message(error) });
    }
  }

  /** Takes the file's text as the canvas. The undo steps go: they would undo the outside change. */
  private adopt(text: string) {
    const doc = parseCanvas(text);
    this.written = text;
    this.theirs = null;
    this.set({
      status: "ready",
      error: null,
      stack: createUndoStack(doc),
      saveError: null,
      conflict: false,
    });
  }

  /** One gesture: one undo step and one save. */
  edit(doc: CanvasDoc, label: string): void {
    if (this.state.status !== "ready" || this.state.conflict) return;
    const stack = commit(this.state.stack, doc, label);
    if (stack === this.state.stack) return;
    this.set({ stack });
    this.write(label);
  }

  undo(): void {
    this.step(undo, "Undo");
  }
  redo(): void {
    this.step(redo, "Redo");
  }
  private step(move: typeof undo<CanvasDoc>, verb: string) {
    if (this.state.status !== "ready" || this.state.conflict) return;
    const result = move(this.state.stack);
    if (!result) return;
    this.set({ stack: result.stack });
    this.write(`${verb}: ${result.label}`);
  }

  private write(label: string) {
    const text = serializeCanvas(this.state.stack.present);
    this.queue = this.queue.then(async () => {
      try {
        await this.io.save(this.path, text, label);
        this.written = text;
        if (this.state.saveError) this.set({ saveError: null });
      } catch (error) {
        this.set({ saveError: message(error) });
      }
    });
  }

  /** Resolves once every gesture is on disk; rejects when the last save failed. */
  async flush(): Promise<void> {
    await this.queue;
    if (this.state.conflict) throw new Error("The board changed elsewhere; choose which version to keep.");
    if (this.state.saveError) throw new Error(this.state.saveError);
  }

  retry(): void {
    if (this.state.saveError) this.write("Save canvas");
  }

  /**
   * To be called when the watcher or another surface reports the file. The canvas's own save reads
   * back as the text it wrote and reloads nothing. `unfinished` holds an edit not yet committed.
   */
  async changedOnDisk(unfinished?: CanvasDoc): Promise<DiskChange> {
    if (this.state.status !== "ready") {
      await this.open();
      return "adopted";
    }
    await this.queue;
    let text: string;
    let doc: CanvasDoc;
    try {
      text = await this.io.load(this.path);
      if (text === this.written) return this.state.conflict ? "conflict" : "same";
      doc = parseCanvas(text);
    } catch (error) {
      this.set({ status: "error", error: message(error) });
      return "unreadable";
    }
    if (serializeCanvas(doc) === serializeCanvas(this.state.stack.present) && !unfinished) {
      this.written = text;
      this.set({ saveError: null, conflict: false });
      return "same";
    }
    if (unfinished || this.state.saveError || this.state.conflict) {
      this.theirs = text;
      const stack = unfinished ? commit(this.state.stack, unfinished, "Edit card") : this.state.stack;
      this.set({ stack, conflict: true });
      return "conflict";
    }
    this.adopt(text);
    return "adopted";
  }

  useFile(): void {
    if (this.theirs !== null) this.adopt(this.theirs);
  }

  keepMine(): void {
    if (this.theirs === null) return;
    this.written = this.theirs;
    this.theirs = null;
    this.set({ conflict: false, saveError: null });
    this.write("Keep this version");
  }
}
