// An item in the main area: its page, or its board, with what it connects to beside a page.
import { BookOpenText } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import { api, type Connections } from "../core/api";
import { isBoard, kindAt, useStore } from "../core/store";
import { IconButton } from "../design/ui";
import { ConnectionsPanel } from "../features/notes/ConnectionsPanel";
import { PageFrame } from "../features/pages/PageFrame";
import { ReaderView } from "../features/reader/ReaderView";
import { BoardView } from "./BoardView";

function Page(props: { path: string; actions?: ReactNode }) {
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
      <PageFrame path={path} missing={missing} actions={props.actions} />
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

/** A source's text is read; the note it is kept in is one press away. */
function SourceText(props: { path: string }) {
  const [raw, setRaw] = useState(false);
  if (!raw)
    return (
      <div className="main single">
        <ReaderView path={props.path} onRaw={() => setRaw(true)} />
      </div>
    );
  const read = (
    <IconButton label="Reading view" icon={<BookOpenText aria-hidden />} onClick={() => setRaw(false)} />
  );
  return <Page path={props.path} actions={read} />;
}

export function ItemView(props: { path: string }) {
  const { path } = props;
  const text = useStore((s) => kindAt(s.listing, path) === "source-text");
  if (isBoard(path)) return <BoardView key={path} path={path} />;
  return text ? <SourceText key={path} path={path} /> : <Page path={path} />;
}
