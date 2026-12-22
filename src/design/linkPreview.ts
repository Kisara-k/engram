// Which link the pointer rests on, for the one preview card of the window.
import { create } from "zustand";

export interface Preview {
  /** As written: `Note`, `Note#Heading`, `#^block`. */
  target: string;
  from: string;
  left: number;
  top: number;
  bottom: number;
}

export const usePreview = create<{ preview: Preview | null }>(() => ({ preview: null }));

let timer: number | undefined;

/** Shows the preview after a short rest on the link. */
export function showPreview(target: string, from: string, at: DOMRect) {
  window.clearTimeout(timer);
  timer = window.setTimeout(
    () => usePreview.setState({ preview: { target, from, left: at.left, top: at.top, bottom: at.bottom } }),
    350,
  );
}

/** Leaves time to move onto the card. */
export function hidePreview(delay = 150) {
  window.clearTimeout(timer);
  timer = window.setTimeout(() => usePreview.setState({ preview: null }), delay);
}

export const keepPreview = () => window.clearTimeout(timer);
