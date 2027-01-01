// The line that says how a decision turned out, or puts the question off by a month.
import { useState } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { dayIn, dayName } from "./state";
import { toast } from "../../theme-kit/ui/toast";
import { undoing } from "../history/undo";

export function TurnedOut(props: { path: string }) {
  const { path } = props;
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const write = async (work: () => Promise<number | null>, said: string) => {
    const { flushAll, refresh, fail } = useStore.getState();
    setBusy(true);
    try {
      await flushAll();
      const request = await work();
      toast(said, "success", { undo: undoing(request) });
      await refresh();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };
  const later = () => {
    const day = dayIn(1);
    void write(() => api.decisionLater(path, day), `Asked again on ${dayName(day)}`);
  };
  return (
    <form
      className="turned-out"
      onSubmit={(e) => {
        e.preventDefault();
        if (text.trim()) void write(() => api.decisionTurnedOut(path, text), "Written in the decision");
      }}
    >
      <input
        className="input"
        aria-label="How it turned out"
        placeholder="In a line"
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <button type="submit" className="btn" disabled={busy || !text.trim()}>
        Save
      </button>
      <button type="button" className="btn ghost" disabled={busy} onClick={later}>
        Later
      </button>
    </form>
  );
}
