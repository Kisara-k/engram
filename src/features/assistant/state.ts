// What the view keeps while another one shows: the draft and the list.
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
  /** The answers being written, by request. */
  writing: Record<number, string>;
  /** Replies typed and not sent, by request. */
  replies: Record<number, string>;
}

export const useAssistant = create<AssistantStore>(() => ({
  draft: "",
  files: [],
  requests: null,
  limit: PAGE,
  writing: {},
  replies: {},
}));

let latest = 0;

export async function loadRequests(): Promise<void> {
  const ticket = ++latest;
  try {
    const requests = await api.requestsList(useAssistant.getState().limit);
    // A slower, older reply must not replace a newer one.
    if (ticket !== latest) return;
    const running = new Set(requests.filter((r) => r.state === "running").map((r) => r.id));
    useAssistant.setState((s) => ({
      requests,
      writing: Object.fromEntries(Object.entries(s.writing).filter(([id]) => running.has(Number(id)))),
    }));
  } catch (e) {
    useStore.getState().fail(e);
  }
}

export function showWriting(e: { id: number; text: string }): void {
  useAssistant.setState((s) => ({ writing: { ...s.writing, [e.id]: e.text } }));
}

export function typeReply(id: number, text: string): void {
  useAssistant.setState((s) => ({ replies: { ...s.replies, [id]: text } }));
}

export function showOlder(): void {
  useAssistant.setState((s) => ({ limit: s.limit + PAGE }));
  void loadRequests();
}
