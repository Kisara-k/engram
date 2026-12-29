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
