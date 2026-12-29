// Typed client for the Rust core. Mirrors src-tauri/src/commands/; nothing else calls invoke.
import { appApi, appEvents } from "./app";
import { notesApi, notesEvents } from "./notes";
import { searchApi } from "./search";
import { aiApi } from "./ai";
import { historyApi, historyEvents } from "./history";
import { requestsApi, requestsEvents } from "./requests";
import { settingsApi, settingsEvents } from "./settings";
import { propertiesApi } from "./properties";
import { tagsApi } from "./tags";
import { itemsApi } from "./items";
import { brainApi, brainEvents } from "./brain";
import { knowledgeApi } from "./knowledge";
import { collectionsApi } from "./collections";
import { entriesApi } from "./entries";
import { briefingApi } from "./briefing";
import { rememberApi } from "./remember";
import { tiesApi } from "./ties";
import { decideApi } from "./decide";
import { readerApi } from "./reader";
import { outsideApi, outsideEvents } from "./outside";
import { bulkApi } from "./bulk";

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
export * from "./brain";
export * from "./knowledge";
export * from "./collections";
export * from "./entries";
export * from "./briefing";
export * from "./remember";
export * from "./ties";
export * from "./decide";
export * from "./reader";
export * from "./outside";
export * from "./bulk";

export const api = {
  ...briefingApi,
  ...rememberApi,
  ...decideApi,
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
  ...brainApi,
  ...knowledgeApi,
  ...collectionsApi,
  ...entriesApi,
  ...tiesApi,
  ...readerApi,
  ...outsideApi,
  ...bulkApi,
};

export const events = {
  ...appEvents,
  ...brainEvents,
  ...notesEvents,
  ...historyEvents,
  ...requestsEvents,
  ...settingsEvents,
  ...outsideEvents,
};
