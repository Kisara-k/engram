// The one way a property changes from a page, a cell or a card: pending text is written first, so
// the change is made on what was typed, and every surface of the note takes the result.
import { api, type PropValue } from "../../../core/api";
import { useStore } from "../../../core/store";

export async function setProperty(path: string, key: string, value: PropValue | null): Promise<void> {
  const { flushPath, saved, refresh } = useStore.getState();
  await flushPath(path);
  const doc = await api.propertySet(path, key, value);
  saved(path, doc.content, doc.hash, Symbol("property"));
  await refresh();
}

/** The same, saying what went wrong; false when nothing was changed. */
export async function trySetProperty(path: string, key: string, value: PropValue | null): Promise<boolean> {
  try {
    await setProperty(path, key, value);
    return true;
  } catch (e) {
    useStore.getState().fail(e);
    return false;
  }
}
