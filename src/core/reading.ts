// Where the reader stopped in long texts, so that they go on there. Kept on this computer only.

export interface ReadingPlace {
  path: string;
  /** The paragraph at the top of the view, as in `^p12`, without the mark. */
  block: string;
  /** How much of the text lies above it, 0 to 1. */
  part: number;
  /** Milliseconds since 1970. */
  at: number;
}

const KEY = "engram.reading";
const KEPT = 50;

/** Every kept place, the latest first. */
export function readingPlaces(): ReadingPlace[] {
  try {
    const stored: unknown = JSON.parse(globalThis.localStorage?.getItem(KEY) ?? "[]");
    return Array.isArray(stored) ? (stored as ReadingPlace[]).filter((p) => typeof p?.path === "string") : [];
  } catch {
    return [];
  }
}

export const readingPlace = (path: string) => readingPlaces().find((p) => p.path === path) ?? null;

const write = (places: ReadingPlace[]) =>
  globalThis.localStorage?.setItem(KEY, JSON.stringify(places.slice(0, KEPT)));

export function keepReadingPlace(place: ReadingPlace) {
  write([place, ...readingPlaces().filter((p) => p.path !== place.path)]);
}

/** Drops the place: the text was finished, or the reader does not want to go on. */
export function dropReadingPlace(path: string) {
  write(readingPlaces().filter((p) => p.path !== path));
}

const READ_KEY = "engram.read";
const READ_KEPT = 500;

/** The texts read to their end, the latest first. */
export function finishedTexts(): string[] {
  try {
    const stored: unknown = JSON.parse(globalThis.localStorage?.getItem(READ_KEY) ?? "[]");
    return Array.isArray(stored) ? stored.filter((p) => typeof p === "string") : [];
  } catch {
    return [];
  }
}

/** The end was reached: there is no place to go on at any more. */
export function finishReading(path: string) {
  dropReadingPlace(path);
  const all = [path, ...finishedTexts().filter((p) => p !== path)].slice(0, READ_KEPT);
  globalThis.localStorage?.setItem(READ_KEY, JSON.stringify(all));
}

/**
 * Where to go on in a source of several texts, given in their order: the latest place, else the first
 * text not read yet after the last one that was. Null when nothing was begun, or all is read.
 */
export function continueReading(paths: string[]): { path: string; place: ReadingPlace | null } | null {
  const place = readingPlaces().find((p) => paths.includes(p.path));
  if (place) return { path: place.path, place };
  const finished = finishedTexts();
  const last = finished.find((p) => paths.includes(p));
  if (last === undefined) return null;
  const next = paths.slice(paths.indexOf(last) + 1).find((p) => !finished.includes(p));
  return next === undefined ? null : { path: next, place: null };
}
