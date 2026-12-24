// The look of the window: theme-kit's own client over the `theme` command (src-tauri/src/commands/theme.rs).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { createAppearance, tauriBackend } from "../theme-kit/appearance";

export const appearance = createAppearance(tauriBackend(invoke, listen));
