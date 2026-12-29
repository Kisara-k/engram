// The keys of a waiting review. They work on the idea that has the focus, and never while a field,
// a list or a panel over the review has it.
import { type RefObject, useEffect, useRef } from "react";

export interface ReviewKeys {
  tick: (id: number) => void;
  importance: (id: number, importance: "high" | "low") => void;
  edit: (id: number) => void;
  passage: (id: number) => void;
  save: () => void;
  undo: () => void;
}

const FIELD =
  'textarea, select, input:not([type="checkbox"]), [contenteditable="true"], [role="combobox"], [role="listbox"]';
const OVER = '[aria-modal="true"], .ui-side-panel.overlay';
/** What Space and Enter already press. */
const PRESSED = "button, a, summary, input";

export function focusIdea(within: HTMLElement | null, id: number) {
  const row = within?.querySelector<HTMLElement>(`[data-idea="${id}"]`);
  row?.focus({ preventScroll: true });
  row?.scrollIntoView({ block: "nearest" });
}

export function useReviewKeys(within: RefObject<HTMLElement | null>, active: boolean, keys: ReviewKeys) {
  const latest = useRef(keys);
  useEffect(() => {
    latest.current = keys;
  });
  useEffect(() => {
    if (!active) return;
    // Where to go on from when the focus has left the ideas.
    let last: number | null = null;

    const onKey = (e: KeyboardEvent) => {
      const box = within.current;
      const target = e.target as HTMLElement;
      if (!box || e.defaultPrevented || e.altKey || e.shiftKey || e.isComposing) return;
      if (target !== document.body && !box.contains(target)) return;
      if (document.querySelector(OVER)) return;
      const row = target.closest<HTMLElement>("[data-idea]");
      if (e.key === "Escape" && row && row !== target) {
        e.preventDefault();
        row.focus();
        return;
      }
      if (target.closest(FIELD)) return;
      const key = e.key.length === 1 ? e.key.toLowerCase() : e.key;
      const does = latest.current;
      const id = row ? Number(row.dataset.idea) : null;

      const mod = e.ctrlKey || e.metaKey;
      const step = mod ? undefined : { j: 1, ArrowDown: 1, k: -1, ArrowUp: -1 }[key];
      if (step) {
        const ids = [...box.querySelectorAll<HTMLElement>("[data-idea]")].map((r) => Number(r.dataset.idea));
        const at = ids.indexOf(id ?? last ?? -1);
        const next = ids[at < 0 ? 0 : Math.max(0, Math.min(ids.length - 1, at + step))];
        if (next === undefined) return;
        e.preventDefault();
        focusIdea(box, next);
        return;
      }
      const pressed = target.closest(PRESSED);
      let work: (() => void) | undefined;
      if (mod) work = { z: does.undo, Enter: does.save }[key];
      else if (id === null) return;
      else if (key === "h" || key === "l") work = () => does.importance(id, key === "h" ? "high" : "low");
      else if (key === "e") work = () => does.edit(id);
      else if (key === " " && !pressed) work = () => does.tick(id);
      else if (key === "Enter" && (!pressed || target.matches('input[type="checkbox"]')))
        work = () => does.passage(id);
      if (!work) return;
      e.preventDefault();
      if (!e.repeat) work();
    };
    const onFocus = (e: FocusEvent) => {
      const row = (e.target as HTMLElement).closest?.<HTMLElement>("[data-idea]");
      if (row) last = Number(row.dataset.idea);
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("focusin", onFocus);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("focusin", onFocus);
    };
  }, [active, within]);
}
