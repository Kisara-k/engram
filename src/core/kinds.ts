// The kinds of notes the owner keeps beside the fixed ones, as the settings list them.
import { useMemo } from "react";
import type { KindDef, Settings } from "./api/settings";
import { useStore } from "./store";

/** Built-in kinds that can be taken off the list and put back. */
export const REMOVABLE = ["question", "journal"];

export const capitalised = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

/** The name of a kind's folder and list. */
export function pluralOf(name: string): string {
  if (name === "journal") return "Journal";
  const word = capitalised(name);
  if (/[^aeiou]y$/i.test(word)) return `${word.slice(0, -1)}ies`;
  return /(s|x|z|ch|sh)$/i.test(word) ? `${word}es` : `${word}s`;
}

/** The owner's own kinds. */
export const ownKinds = (settings: Settings | undefined): KindDef[] =>
  (settings?.kinds ?? []).filter((k) => !REMOVABLE.includes(k.name));

export function useOwnKinds(): KindDef[] {
  const settings = useStore((s) => s.info?.settings);
  return useMemo(() => ownKinds(settings), [settings]);
}

/** Every kind a note can have, ideas first. */
export function useNoteKinds(): string[] {
  const kinds = useStore((s) => s.info?.settings.kinds);
  return useMemo(() => {
    const kept = kinds?.map((k) => k.name) ?? REMOVABLE;
    const own = kept.filter((name) => !REMOVABLE.includes(name));
    return ["idea", ...own, "source", "concept", ...REMOVABLE.filter((k) => kept.includes(k)), "note"];
  }, [kinds]);
}
