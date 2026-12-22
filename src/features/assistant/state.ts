// What the view keeps while another one shows: the draft, the list and the answers saved as notes.
import { create } from "zustand";
import { api, type AssistantRequest } from "../../core/api";
import { useStore } from "../../core/store";

const PAGE = 50;

interface AssistantStore {
  draft: string;
  /** Files to send with the next instruction. */
  files: string[];
  requests: AssistantRequest[] | null;
  limit: number;
  /** Request id to the note its answer was saved as. */
  saved: Record<number, string>;
}

export const useAssistant = create<AssistantStore>(() => ({
  draft: "",
  files: [],
  requests: null,
  limit: PAGE,
  saved: {},
}));

let latest = 0;

export async function loadRequests(): Promise<void> {
  const ticket = ++latest;
  try {
    const requests = await api.requestsList(useAssistant.getState().limit);
    // A slower, older reply must not replace a newer one.
    if (ticket === latest) useAssistant.setState({ requests });
  } catch (e) {
    useStore.getState().fail(e);
  }
}

export function showOlder(): void {
  useAssistant.setState((s) => ({ limit: s.limit + PAGE }));
  void loadRequests();
}
