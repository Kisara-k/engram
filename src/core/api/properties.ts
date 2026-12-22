// Typed frontmatter properties. Part of the typed client in ./index.ts.
import { invoke } from "@tauri-apps/api/core";
import type { NoteDoc } from "./notes";

export type PropType = "text" | "number" | "checkbox" | "date" | "datetime" | "list" | "tags";
export type PropValue =
  | { type: "text" | "date" | "datetime"; value: string }
  | { type: "number"; value: number }
  | { type: "checkbox"; value: boolean }
  | { type: "list" | "tags"; value: string[] };
export interface Property {
  key: string;
  value: PropValue;
  /** False for nested values and text over several lines; `value` is then the source text. */
  editable: boolean;
}
export interface PropertyInfo {
  key: string;
  type: PropType;
  count: number;
  /** The kinds of the items that carry it. */
  used_by?: string[];
}

export const propertiesApi = {
  /** `value` null removes the property. */
  propertySet: (path: string, key: string, value: PropValue | null) =>
    invoke<NoteDoc>("property_set", { path, key, value }),
  propertiesCatalogue: () => invoke<PropertyInfo[]>("properties_catalogue"),
};
