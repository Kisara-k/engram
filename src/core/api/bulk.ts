// One change to many items at once. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { TieRelation } from "./knowledge";
import type { PropValue } from "./properties";

export type BulkAction =
  | { do: "add_topic"; topic: string }
  | { do: "remove_topic"; topic: string }
  | { do: "move_topic"; from: string; to: string }
  /** `value` null takes the property off. */
  | { do: "property"; key: string; value: PropValue | null }
  | {
      do: "connect";
      to: string;
      relation: Exclude<TieRelation, "source" | "concept">;
      strength: "strong" | "medium" | "weak";
    }
  /** `content` is the whole board with the cards added; without a `path` a board is made. */
  | { do: "board"; path: string | null; name: string; content: string; base_hash: string | null }
  | { do: "trash" };

export interface BulkDone {
  /** Items changed; the others were so already. */
  changed: number;
  /** The history request holding the changes. */
  request: number;
  board: string | null;
  /** Why it stopped before its end; what was done until then is in the request. */
  stopped: string | null;
}

export const bulkApi = {
  bulkChange: (paths: string[], action: BulkAction) => invoke<BulkDone>("bulk_change", { paths, action }),
};
