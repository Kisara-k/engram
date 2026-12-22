// The undo stack of one open canvas: one step per gesture.

export interface Step<T> {
  state: T;
  /** The label of the gesture that led from this state to the next one. */
  label: string;
}

export interface UndoStack<T> {
  past: Step<T>[];
  present: T;
  future: Step<T>[];
}

export const createUndoStack = <T>(present: T): UndoStack<T> => ({ past: [], present, future: [] });

/** Records a gesture. An unchanged state records nothing; a new gesture drops the redo steps. */
export function commit<T>(stack: UndoStack<T>, next: T, label: string, limit = 200): UndoStack<T> {
  if (next === stack.present) return stack;
  const past = [...stack.past, { state: stack.present, label }].slice(-limit);
  return { past, present: next, future: [] };
}

export function undo<T>(stack: UndoStack<T>): { stack: UndoStack<T>; label: string } | null {
  const step = stack.past[stack.past.length - 1];
  if (!step) return null;
  return {
    stack: {
      past: stack.past.slice(0, -1),
      present: step.state,
      future: [{ state: stack.present, label: step.label }, ...stack.future],
    },
    label: step.label,
  };
}

export function redo<T>(stack: UndoStack<T>): { stack: UndoStack<T>; label: string } | null {
  const [step, ...future] = stack.future;
  if (!step) return null;
  return {
    stack: {
      past: [...stack.past, { state: stack.present, label: step.label }],
      present: step.state,
      future,
    },
    label: step.label,
  };
}
