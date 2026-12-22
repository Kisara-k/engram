// What the vault offers to completion and to link resolution, from the store's listing.
import { useMemo } from "react";
import { KIND_LABEL, useStore } from "../../../core/store";
import type { EditorNames } from "./completion.ts";
import { targetResolver } from "./links.ts";

export function useVaultNames(): { names: EditorNames; exists: (target: string) => boolean } {
  const listing = useStore((s) => s.listing);
  return useMemo(
    () => ({
      names: {
        notes: listing.notes
          .filter((n) => n.kind !== "source-text")
          .map((n) => ({ name: n.name, detail: n.folder || KIND_LABEL[n.kind] || "" })),
        tags: listing.tags.map((tag) => tag.tag),
      },
      exists: targetResolver(listing.notes, listing.files),
    }),
    [listing],
  );
}
