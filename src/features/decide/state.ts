// What deciding holds outside its views: the request that is running and words not saved yet, so that
// both survive a look at another screen.
import { create } from "zustand";
import { api, type Decided } from "../../core/api";
import { useStore } from "../../core/store";
import { toast } from "../../theme-kit/ui/toast";
import { undoing } from "../history/undo";

/** When to look back at a choice. */
export type LookBack = "none" | "month" | "quarter" | "date";
export interface ChoiceDraft {
  choice: string;
  why: string;
  when: LookBack;
  day: string;
}

interface Deciding {
  question: string;
  starting: boolean;
  /** The decisions being looked at again, by path. */
  again: string[];
  drafts: Record<string, ChoiceDraft>;
}

export const useDeciding = create<Deciding>(() => ({ question: "", starting: false, again: [], drafts: {} }));

/** Makes the note, then shows it, or says it is ready when the owner went elsewhere. */
export async function start(text: string) {
  const { fail, refresh, go } = useStore.getState();
  useDeciding.setState({ starting: true });
  let done: Decided;
  try {
    done = await api.decisionStart(text);
  } catch (e) {
    return fail(e);
  } finally {
    useDeciding.setState({ starting: false });
  }
  useDeciding.setState({ question: "" });
  await refresh();
  const { place } = useStore.getState();
  const show = () => void go({ at: "decisions", path: done.path });
  if (place.at === "decisions" && !place.path) show();
  else
    toast("What your notes say about your decision is ready.", "success", {
      action: { label: "Open", run: show },
    });
  if (done.said) toast(done.said, "info");
}

export async function lookAgain(path: string) {
  const { fail, refresh, flushAll } = useStore.getState();
  useDeciding.setState((s) => ({ again: [...s.again, path] }));
  try {
    await flushAll();
    const { added, said, request } = await api.decisionLookAgain(path);
    await refresh();
    if (added > 0)
      toast(`Added ${added} ${added === 1 ? "line" : "lines"} from your notes.`, "success", {
        undo: undoing(request),
      });
    else if (!said) toast("Your notes say nothing new on this.", "info");
    if (said) toast(said, "info");
  } catch (e) {
    fail(e);
  } finally {
    useDeciding.setState((s) => ({ again: s.again.filter((p) => p !== path) }));
  }
}

const iso = (d: Date) =>
  [d.getFullYear(), String(d.getMonth() + 1).padStart(2, "0"), String(d.getDate()).padStart(2, "0")].join(
    "-",
  );

/** The day `months` from `from`; the last of the month where the month is shorter. */
export function dayIn(months: number, from = new Date()): string {
  const last = new Date(from.getFullYear(), from.getMonth() + months + 1, 0);
  return iso(new Date(last.getFullYear(), last.getMonth(), Math.min(from.getDate(), last.getDate())));
}

export const dayName = (day: string) =>
  new Date(`${day}T00:00:00`).toLocaleDateString(undefined, { dateStyle: "long" });

const SEEN_KEY = "engram.decisions.seen";
/** After this many days on Home without an answer, a decision is not brought up again. */
const DAYS = 3;

type Seen = Record<string, string[]>;
function seenDays(): Seen {
  try {
    const stored: unknown = JSON.parse(globalThis.localStorage?.getItem(SEEN_KEY) ?? "{}");
    return stored && typeof stored === "object" ? (stored as Seen) : {};
  } catch {
    return {};
  }
}

/** The one of these to ask about today, if any, noting that it was shown. */
export function toAsk<T extends { path: string; look_back: string | null }>(
  due: T[],
  today = iso(new Date()),
): T | null {
  const seen = seenDays();
  const key = (d: T) => `${d.path} ${d.look_back}`;
  const daysOf = (d: T) => (Array.isArray(seen[key(d)]) ? seen[key(d)] : []);
  const ask = [...due]
    .sort((a, b) => (a.look_back ?? "").localeCompare(b.look_back ?? ""))
    .find((d) => daysOf(d).includes(today) || daysOf(d).length < DAYS);
  // Only what is still due is remembered.
  const kept: Seen = {};
  for (const d of due) {
    const days = daysOf(d);
    const next = d === ask && !days.includes(today) ? [...days, today] : days;
    if (next.length > 0) kept[key(d)] = next;
  }
  globalThis.localStorage?.setItem(SEEN_KEY, JSON.stringify(kept));
  return ask ?? null;
}
