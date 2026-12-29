// Every keyboard shortcut of the app, as the list behind "?" shows them. Whoever adds a shortcut adds
// it here; the keys themselves are handled where they work.

export interface Shortcut {
  /** Keys pressed together are joined by "+"; other ways to the same thing are separate entries. */
  keys: string[];
  does: string;
  /** The heading it stands under. */
  where: string;
}

export const SHORTCUTS: Shortcut[] = [
  { keys: ["Ctrl+K"], does: "Find or ask", where: "Everywhere" },
  { keys: ["Ctrl+N"], does: "New note", where: "Everywhere" },
  { keys: ["Ctrl+D"], does: "Today's journal entry", where: "Everywhere" },
  { keys: ["Alt+Left"], does: "Back, also with the mouse button", where: "Everywhere" },
  { keys: ["Alt+Right"], does: "Forward, also with the mouse button", where: "Everywhere" },
  { keys: ["Ctrl+Alt+E"], does: "Capture, in any program (change it in Settings)", where: "Everywhere" },
  { keys: ["Ctrl+Alt+Left"], does: "Show or hide the navigation", where: "Everywhere" },
  { keys: ["Ctrl+Alt+Right"], does: "Show or hide the connections", where: "Everywhere" },
  { keys: ["?"], does: "This list", where: "Everywhere" },

  { keys: ["Up", "Down"], does: "Choose a result", where: "Find or ask" },
  { keys: ["Enter"], does: "Open it", where: "Find or ask" },
  { keys: ["Ctrl+Enter"], does: "Open it beside the page", where: "Find or ask" },
  { keys: ["Tab", "Shift+Tab"], does: "Show only one kind", where: "Find or ask" },

  { keys: ["Ctrl+E"], does: "Switch between reading and editing", where: "On a page" },
  { keys: ["Ctrl+S"], does: "Save now", where: "On a page" },
  { keys: ["Ctrl+Click"], does: "Follow a link while editing", where: "On a page" },

  { keys: ["J"], does: "Next idea", where: "In a review" },
  { keys: ["K"], does: "Previous idea", where: "In a review" },
  { keys: ["Space"], does: "Keep or leave out", where: "In a review" },
  { keys: ["H"], does: "High importance", where: "In a review" },
  { keys: ["L"], does: "Low importance", where: "In a review" },
  { keys: ["E"], does: "Edit", where: "In a review" },
  { keys: ["Enter"], does: "Show the passage", where: "In a review" },
  { keys: ["Ctrl+Enter"], does: "Save the review", where: "In a review" },
  { keys: ["Ctrl+Z"], does: "Take back the last step", where: "In a review" },

  { keys: ["Up", "Down", "Left", "Right"], does: "Move through the cells", where: "In a table" },
  { keys: ["Enter"], does: "Open beside the page, or edit the cell", where: "In a table" },
  { keys: ["Ctrl+Enter"], does: "Open as a page", where: "In a table" },
  { keys: ["Tab"], does: "Next cell while editing", where: "In a table" },
  { keys: ["Space", "Ctrl+Click"], does: "Select, or take out of the selection", where: "In a table" },
  { keys: ["Shift+Up", "Shift+Down", "Shift+Click"], does: "Select a range", where: "In a table" },
  { keys: ["Ctrl+A"], does: "Select all", where: "In a table" },
  { keys: ["Esc"], does: "Clear the selection", where: "In a table" },

  { keys: ["Left", "Right"], does: "Close or open a level", where: "In the topics" },
  { keys: ["Enter"], does: "Open the topic", where: "In the topics" },
  { keys: ["F2"], does: "Rename the topic", where: "In the topics" },

  { keys: ["T"], does: "Add a text card", where: "On a board" },
  { keys: ["N"], does: "Add a note", where: "On a board" },
  { keys: ["L"], does: "Add a link", where: "On a board" },
  { keys: ["I"], does: "Add an image", where: "On a board" },
  { keys: ["G"], does: "Group", where: "On a board" },
  { keys: ["C"], does: "Colour", where: "On a board" },
  { keys: ["F2"], does: "Edit the card", where: "On a board" },
  { keys: ["Ctrl+Z", "Ctrl+Shift+Z"], does: "Undo, redo", where: "On a board" },
  { keys: ["Shift+1", "Shift+2"], does: "Zoom to fit all, or the selection", where: "On a board" },
];

/** The shortcuts under their headings, in the order of the list. */
export function byPlace(all: readonly Shortcut[]): [string, Shortcut[]][] {
  const places = new Map<string, Shortcut[]>();
  for (const one of all) places.set(one.where, [...(places.get(one.where) ?? []), one]);
  return [...places];
}
