// An item in the main area: its page, or its board, with what it connects to beside a page.
import { useEffect, useMemo, useState } from "react";
import { api, type Connections } from "../core/api";
import { isBoard, useStore } from "../core/store";
import { ConnectionsPanel } from "../features/notes/ConnectionsPanel";
import { PageFrame } from "../features/pages/PageFrame";
import { BoardView } from "./BoardView";

function Page(props: { path: string }) {
  const { path } = props;
  const revision = useStore((s) => s.revision);
  const right = useStore((s) => s.panels.right);
  const narrow = useStore((s) => s.narrow);
  const [connections, setConnections] = useState<{ path: string; found: Connections } | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .connections(path)
      .then((found) => alive && setConnections({ path, found }))
      .catch(() => alive && setConnections(null));
    return () => {
      alive = false;
    };
  }, [path, revision]);

  const found = connections?.path === path ? connections.found : null;
  const missing = useMemo(
    () => new Set((found?.outgoing ?? []).filter((o) => !o.path).map((o) => o.target.toLowerCase())),
    [found],
  );

  return (
    <div className={`main item${right ? "" : " no-side"}`}>
      <PageFrame path={path} missing={missing} />
      {right && (
        <div
          className="side"
          onKeyDown={(e) => {
            // Lying over the page, it closes like any overlay.
            if (e.key === "Escape" && narrow) useStore.getState().togglePanel("right");
          }}
        >
          <ConnectionsPanel key={path} path={path} connections={found} />
        </div>
      )}
    </div>
  );
}

export function ItemView(props: { path: string }) {
  return isBoard(props.path) ? <BoardView key={props.path} path={props.path} /> : <Page path={props.path} />;
}
