// Typed client for the Rust core. Mirrors src-tauri/src/commands/; nothing else calls invoke.
import { appApi, appEvents } from "./app";
import { notesApi, notesEvents } from "./notes";
import { searchApi } from "./search";
import { aiApi, aiEvents } from "./ai";
import { historyApi, historyEvents } from "./history";
import { requestsApi, requestsEvents } from "./requests";
import { settingsApi, settingsEvents } from "./settings";
import { propertiesApi } from "./properties";
import { tagsApi } from "./tags";
import { itemsApi } from "./items";
import { viewsApi } from "./views";

export * from "./app";
export * from "./notes";
export * from "./search";
export * from "./ai";
export * from "./history";
export * from "./requests";
export * from "./settings";
export * from "./properties";
export * from "./tags";
export * from "./items";
export * from "./views";

export const api = {
  ...appApi,
  ...notesApi,
  ...searchApi,
  ...aiApi,
  ...historyApi,
  ...requestsApi,
  ...settingsApi,
  ...propertiesApi,
  ...tagsApi,
  ...itemsApi,
  ...viewsApi,
};

export const events = {
  ...appEvents,
  ...notesEvents,
  ...aiEvents,
  ...historyEvents,
  ...requestsEvents,
  ...settingsEvents,
};
