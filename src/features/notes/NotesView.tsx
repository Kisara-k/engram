// The notes workspace: list on the left, the note in the middle, its connections on the right.
import { useEffect, useMemo, useState } from "react";
import { api, type Connections } from "../../core/api";
import { useStore } from "../../core/store";
import { ConnectionsPanel } from "./ConnectionsPanel";
import { NoteView } from "./NoteView";
import { Sidebar } from "./Sidebar";
import "./notes.css";

export function NotesView(props: { hidden: boolean }) {
  const current = useStore((s) => s.current);
  const revision = useStore((s) => s.revision);
  const [connections, setConnections] = useState<Connections | null>(null);

  useEffect(() => {
    if (!current) return setConnections(null);
    let alive = true;
    api
      .connections(current)
      .then((c) => alive && setConnections(c))
      .catch(() => alive && setConnections(null));
    return () => {
      alive = false;
    };
  }, [current, revision]);

  const missing = useMemo(
    () => new Set((connections?.outgoing ?? []).filter((o) => !o.path).map((o) => o.target.toLowerCase())),
    [connections],
  );

  return (
    <div className="main notes" hidden={props.hidden}>
      <Sidebar />
      <NoteView missing={missing} />
      <ConnectionsPanel connections={connections} />
    </div>
  );
}
