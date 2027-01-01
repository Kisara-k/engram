import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { api, type ChangeRow, type UndoConflict } from "../../core/api";
import { useStore } from "../../core/store";
import { currentToasts } from "../../theme-kit/ui/toast";
import { undoing } from "./undo";

const row = (over: Partial<ChangeRow> = {}) =>
  ({ id: 1, request: 7, target: { kind: "note", id: "A.md" }, undone_by: null, ...over }) as ChangeRow;
const showChanges = vi.fn(async () => {});

beforeEach(() => {
  vi.stubGlobal("window", globalThis);
  vi.spyOn(api, "start").mockResolvedValue({} as never);
  useStore.setState({ flushAll: async () => {}, refresh: async () => {}, setInfo: () => {}, showChanges });
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  showChanges.mockClear();
});

it("offers no Undo when nothing was recorded", () => {
  expect(undoing(null)).toBeUndefined();
});

it("takes the request back, and does nothing once it is undone", async () => {
  const rows = vi.spyOn(api, "historyChanges").mockResolvedValue([row()]);
  const undo = vi
    .spyOn(api, "historyUndoRequest")
    .mockResolvedValue({ request: 8, undone: [1], conflicts: [] });
  await undoing(7)!();
  expect(undo).toHaveBeenCalledExactlyOnceWith(7);
  expect(currentToasts().at(-1)?.text).toBe("Undone");

  rows.mockResolvedValue([row({ undone_by: 8 })]);
  await undoing(7)!();
  expect(undo).toHaveBeenCalledTimes(1);
});

it("shows the change in the history when it was changed again since", async () => {
  vi.spyOn(api, "historyChanges").mockResolvedValue([row()]);
  const conflicts = [{ change: 1 } as UndoConflict];
  vi.spyOn(api, "historyUndoRequest").mockResolvedValue({ request: 8, undone: [], conflicts });
  await undoing(7)!();
  expect(showChanges).toHaveBeenCalledWith([7]);
});
