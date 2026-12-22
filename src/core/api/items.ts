// Notes, canvases and views as files. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";

export type ItemKind = "note" | "canvas" | "base";
export interface ItemMeta {
  path: string;
  name: string;
  folder: string;
  kind: ItemKind;
  mtime: number;
}
export interface ItemDoc {
  path: string;
  kind: ItemKind;
  content: string;
  hash: string;
  mtime: number;
}

export const itemsApi = {
  itemRead: (path: string) => invoke<ItemDoc>("item_read", { path }),
  /** A `label` makes the write its own history entry. A null `baseHash` overwrites. */
  itemSave: (path: string, content: string, baseHash: string | null, label: string | null = null) =>
    invoke<ItemDoc>("item_save", { path, content, baseHash, label }),
  itemCreate: (folder: string, name: string, kind: ItemKind, content: string | null = null) =>
    invoke<string>("item_create", { folder, name, kind, content }),
};
