// On the page of a kept briefing: what became new since it was written, and adding it.
import { useEffect, useState } from "react";
import { api, type NoteDoc, type Since } from "../../core/api";
import { useStore } from "../../core/store";
import "./briefing.css";
import { toast } from "../../theme-kit/ui/toast";
import { undoing } from "../history/undo";

const text = (doc: NoteDoc, key: string) => doc.properties.find((p) => p.key === key)?.value.value;

/** A briefing Engram wrote and the owner kept. */
export const isKept = (doc: NoteDoc) => text(doc, "written_by") === "engram" && !!text(doc, "briefing");

const ideas = (n: number) => (n === 1 ? "1 idea" : `${n} ideas`);

/** "3 ideas are new since then, 1 has changed." Empty when nothing happened. */
export function sinceText(since: Since): string {
  const parts: string[] = [];
  const say = (n: number, one: string, many: string) => {
    if (n === 0) return;
    const count = parts.length === 0 ? ideas(n) : String(n);
    parts.push(`${count} ${n === 1 ? one : many}${parts.length === 0 ? " since then" : ""}`);
  };
  say(since.new.length, "is new", "are new");
  say(since.changed.length, "has changed", "have changed");
  say(since.gone.length, "is gone", "are gone");
  return parts.length ? `${parts.join(", ")}.` : "";
}

export function KeptBriefing(props: { path: string }) {
  const { path } = props;
  const revision = useStore((s) => s.revision);
  const [since, setSince] = useState<Since | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    api.briefingSince(path).then(
      (found) => alive && setSince(found),
      () => alive && setSince(null),
    );
    return () => {
      alive = false;
    };
  }, [path, revision]);

  const said = since && sinceText(since);
  if (!said) return null;

  const update = async () => {
    const { flushPath, fail } = useStore.getState();
    setBusy(true);
    try {
      await flushPath(path);
      const request = await api.briefingUpdate(path);
      toast("What is new was added, under today's date.", "success", { undo: undoing(request) });
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  return (
    <div className="brief-since">
      <span>{said}</span>
      <button type="button" className="btn small" disabled={busy} onClick={() => void update()}>
        Update
      </button>
    </div>
  );
}
