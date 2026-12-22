// The tag tree and tag changes. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";

export interface TagNode {
  /** The whole name, `a/b`. */
  tag: string;
  /** The last level, `b`. */
  name: string;
  /** Notes with exactly this tag. */
  own: number;
  /** Notes with this tag or one below it. */
  count: number;
  children: TagNode[];
}

export const tagsApi = {
  tagsTree: () => invoke<TagNode[]>("tags_tree"),
  tagRename: (from: string, to: string) =>
    invoke<{ notes: number; request: number }>("tag_rename", { from, to }),
};
