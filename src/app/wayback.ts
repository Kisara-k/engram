// Going back or forward shows a place as it was left: scrolled as before, with the chosen row. The
// views know nothing of it: what scrolls is told by its class, a row by its `data-row` path.
import { type RefObject, useEffect } from "react";
import { type Place, useStore } from "../core/store";

interface Left {
  /** What was scrolled: its class, which of those it is, and how far. */
  scrolled: { name: string; nth: number; top: number; left: number }[];
  /** Finds the chosen row, or what else had the keyboard. */
  chosen: ((stage: HTMLElement) => HTMLElement | null) | null;
}

/** By visit: going to a place anew makes a new object, stepping back shows the same one again. */
const visits = new WeakMap<Place, Left>();

const PEEK = ".ui-side-panel";
/** Long enough for a page to load; after it, or when the user scrolls, the page is left alone. */
const PATIENCE = 3000;
/** Frames everything must have stayed in place, as text above may still grow. */
const SETTLED = 20;
/** From here on the user moves things. */
const TAKEN_OVER = ["wheel", "pointerdown", "keydown"];

const same = (stage: HTMLElement, name: string) =>
  [...stage.querySelectorAll<HTMLElement>(`.${CSS.escape(name)}`)].filter((el) => !el.closest(PEEK));

function chosenIn(stage: HTMLElement): Left["chosen"] {
  const active = document.activeElement;
  const inside = active instanceof HTMLElement && stage.contains(active) && !active.closest(PEEK);
  // A row shown in the peek stays chosen while the peek has the keyboard.
  const row =
    (inside && active.closest<HTMLElement>("[data-row]")) ||
    stage.querySelector<HTMLElement>('[data-row][aria-selected="true"], [data-row].peeked');
  if (row) {
    const path = CSS.escape(row.dataset.row ?? "");
    const cell = inside ? active.closest<HTMLElement>("[data-cell]")?.dataset.cell?.split(":")[1] : undefined;
    return (now) => {
      const found = now.querySelector(`[data-row="${path}"]`);
      return found?.querySelector<HTMLElement>(`[data-cell$=":${cell ?? 0}"], button`) ?? null;
    };
  }
  if (!inside) return null;
  const { tag } = active.dataset;
  if (tag) return (now) => now.querySelector<HTMLElement>(`[data-tag="${CSS.escape(tag)}"]`);
  if (!active.matches("button, a")) return null;
  const said = (el: Element) => el.getAttribute("aria-label") ?? el.textContent;
  const [kind, words] = [active.tagName, said(active)];
  const before = [...stage.querySelectorAll<HTMLElement>(kind)].filter((el) => said(el) === words);
  const nth = before.indexOf(active);
  return (now) =>
    [...now.querySelectorAll<HTMLElement>(kind)].filter((el) => said(el) === words)[nth] ?? null;
}

function leave(stage: HTMLElement): Left {
  const scrolled = [...stage.querySelectorAll<HTMLElement>("*")]
    .filter((el) => (el.scrollTop > 0 || el.scrollLeft > 0) && el.classList.length > 0 && !el.closest(PEEK))
    .map((el) => {
      const name = el.classList[0];
      return { name, nth: same(stage, name).indexOf(el), top: el.scrollTop, left: el.scrollLeft };
    });
  return { scrolled, chosen: chosenIn(stage) };
}

/** Puts everything back as soon as it is there; returns how to stop. */
function restore(stage: HTMLElement, left: Left): () => void {
  const until = performance.now() + PATIENCE;
  let still = 0;
  let focused = left.chosen === null;
  let frame = 0;
  const stop = () => {
    cancelAnimationFrame(frame);
    for (const event of TAKEN_OVER) window.removeEventListener(event, takenOver, true);
  };
  // The Alt of Alt+Left may still be held.
  const takenOver = (e: Event) =>
    !(e instanceof KeyboardEvent && ["Alt", "Control", "Shift", "Meta"].includes(e.key)) && stop();
  const step = () => {
    let moved = false;
    for (const { name, nth, top, left: across } of left.scrolled) {
      const el = same(stage, name)[nth];
      if (!el) {
        moved = true;
        continue;
      }
      if (Math.abs(el.scrollTop - top) < 1 && Math.abs(el.scrollLeft - across) < 1) continue;
      moved = true;
      el.scrollTop = top;
      el.scrollLeft = across;
    }
    if (!focused) {
      const active = document.activeElement;
      const free = !active || active === document.body || !active.isConnected;
      const target = left.chosen?.(stage);
      if (target && free) target.focus({ preventScroll: true });
      focused = Boolean(target) || !free;
    }
    still = moved || !focused ? 0 : still + 1;
    if (still >= SETTLED || performance.now() > until) return stop();
    frame = requestAnimationFrame(step);
  };
  for (const event of TAKEN_OVER) window.addEventListener(event, takenOver, true);
  frame = requestAnimationFrame(step);
  return stop;
}

export function useWayBack(stage: RefObject<HTMLElement | null>) {
  useEffect(() => {
    let stop = () => {};
    // Told of the new place before React draws it: the page being left is still there to look at.
    const end = useStore.subscribe((now, before) => {
      if (now.place === before.place || !stage.current) return;
      stop();
      visits.set(before.place, leave(stage.current));
      const left = visits.get(now.place);
      stop = left ? restore(stage.current, left) : () => {};
    });
    return () => {
      stop();
      end();
    };
  }, [stage]);
}
