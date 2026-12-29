// Keeps an idea in mind or stops, from its page and from the card: pending text is written first,
// and every surface of the note takes the result.
import { api } from "../../core/api";
import { useStore } from "../../core/store";

export async function keepInMind(path: string, keep: boolean): Promise<boolean> {
  const { flushPath, saved, refresh, fail } = useStore.getState();
  try {
    await flushPath(path);
    const doc = await api.rememberKeep(path, keep);
    saved(path, doc.content, doc.hash, Symbol("property"));
    await refresh();
    return true;
  } catch (e) {
    fail(e);
    return false;
  }
}
