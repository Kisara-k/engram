// Recent activity, newest first: a request (one action that changed several things) is one row that
// opens to its changes, every other change is a row of its own. Each can be undone, and redone.
import { ChevronRight, Redo2, Trash2 } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  errorMessage,
  type ChangeRow,
  events,
  type RequestRow,
  subscribe,
  type UndoConflict,
  type UndoOutcome,
} from "../../core/api";
import { useStore } from "../../core/store";
import { ConfirmDialog, EmptyState, ErrorState, LoadingRows, RevealGroup } from "../../design/ui";
import { settle, takeBack } from "./actions";
import { ConflictDialog } from "./ConflictDialog";
import { describe, describeRow, rowsOf, shortName, subject, when, who } from "./text";
import "./history.css";
import { toast } from "../../theme-kit/ui/toast";
import { UndoButton } from "../../theme-kit/ui/UndoButton";

const PAGE = 100;
/** Enough to hold the requests a view is narrowed to, however old. */
const ALL = 100_000;

type Item = { at: string } & ({ request: RequestRow } | { row: ChangeRow });

/** Undo of a change, or Redo once it is undone. Beside the newest it always shows. */
function TakeBack(props: { undone: boolean; newest: boolean; disabled: boolean; onClick: () => void }) {
  const { undone, newest, ...button } = props;
  const look = newest ? "ghost" : "ghost reveal";
  if (!undone) return <UndoButton className={look} {...button} />;
  return (
    <button type="button" className={`btn small ${look}`} {...button}>
      <Redo2 aria-hidden /> Redo
    </button>
  );
}

export function HistoryView() {
  const go = useStore((s) => s.go);
  const brainRoot = useStore((s) => s.info?.brain?.root);
  const listing = useStore((s) => s.listing);
  const only = useStore((s) => s.historyOnly);
  const [limit, setLimit] = useState(PAGE);
  const [items, setItems] = useState<Item[] | null>(null);
  const [more, setMore] = useState(false);
  const [singles, setSingles] = useState<Record<number, ChangeRow>>({});
  const [open, setOpen] = useState<Record<number, ChangeRow[]>>({});
  const [conflicts, setConflicts] = useState<UndoConflict[]>([]);
  const [erasing, setErasing] = useState<ChangeRow | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const openIds = useRef<number[]>([]);
  openIds.current = only ?? Object.keys(open).map(Number);

  const load = useCallback(async () => {
    try {
      const [requests, rows] = await Promise.all([
        api.historyRequests(only ? ALL : limit),
        api.historyChanges({ limit }),
      ]);
      const expanded = await Promise.all(
        openIds.current.map(async (id) => [id, await api.historyChanges({ request: id })] as const),
      );
      // Beyond the oldest loose row read, rows are missing; older requests wait for the next page.
      const floor = rows.length === limit ? rows[rows.length - 1].at : "";
      const all: Item[] = only
        ? requests.filter((r) => only.includes(r.id)).map((request) => ({ at: request.at, request }))
        : [
            ...requests.filter((r) => r.at >= floor).map((request) => ({ at: request.at, request })),
            ...rows.filter((r) => r.request === null).map((row) => ({ at: row.at, row })),
          ];
      setItems(all.sort((a, b) => b.at.localeCompare(a.at)));
      // The row of a one-change request is told by its change.
      setSingles(Object.fromEntries(rows.flatMap((r) => (r.request === null ? [] : [[r.request, r]]))));
      setMore(!only && (rows.length === limit || requests.length === limit));
      setOpen(Object.fromEntries(expanded));
      setProblem(null);
    } catch (e) {
      setProblem(errorMessage(e));
    }
  }, [limit, only]);

  useEffect(() => {
    void load();
    return subscribe(events.historyChanged(() => void load()));
  }, [load, brainRoot]);

  const run = async (work: () => Promise<UndoOutcome>, rows: ChangeRow[]) => {
    setBusy(true);
    const outcome = await takeBack(work, rows);
    setBusy(false);
    if (!outcome) return;
    if (outcome.conflicts.length > 0) setConflicts(outcome.conflicts);
    else toast("Done", "success");
    await load();
  };

  const toggle = async (id: number) => {
    if (open[id]) {
      setOpen(({ [id]: _closed, ...rest }) => rest);
      return;
    }
    try {
      const rows = await api.historyChanges({ request: id });
      setOpen((old) => ({ ...old, [id]: rows }));
    } catch (e) {
      useStore.getState().fail(e);
    }
  };

  const undoRequest = async (request: RequestRow) => {
    const rows = await api.historyChanges({ request: request.id });
    const left = rows.filter((r) => r.undone_by === null);
    // Erased changes cannot be undone; the others still can.
    const work = left.some((r) => r.erased)
      ? () => api.historyUndoSome(left.filter((r) => !r.erased).map((r) => r.id))
      : () => api.historyUndoRequest(request.id);
    await run(work, left);
  };

  /** Undoes the undo. */
  const redo = async (rows: ChangeRow[]) => {
    const ids = rows.flatMap((r) => r.undone_by ?? []);
    const undos = await api.historyChanges({});
    await run(
      () => api.historyUndoSome(ids),
      undos.filter((r) => ids.includes(r.id)),
    );
  };

  const guard = (work: Promise<unknown>) => void work.catch(useStore.getState().fail);

  const keep = async (choice: "current" | "wanted") => {
    try {
      await api.historyResolve(conflicts[0], choice);
      await settle();
      setConflicts((all) => all.slice(1));
      await load();
    } catch (e) {
      setConflicts([]);
      useStore.getState().fail(e);
    }
  };

  const erase = async (row: ChangeRow) => {
    try {
      await api.historyErase(row.id, true);
      toast("Erased from the history", "success");
      await load();
    } catch (e) {
      useStore.getState().fail(e);
    }
  };

  const changeRow = (rows: ChangeRow[], newest = false) => {
    const row = rows[0];
    const several = rows.length > 1;
    const undone = row.undone_by !== null;
    const path = row.target.id;
    const openable =
      row.target.kind === "note" && [...listing.notes, ...listing.files].some((n) => n.path === path);
    const words = describeRow(rows);
    const name = shortName(row);
    const named = openable && words.endsWith(name);
    return (
      <RevealGroup key={row.id} className={`list-row history-row ${undone ? "undone" : ""}`}>
        <span className="grow history-what">
          <span className="history-title" title={subject(row)}>
            {named ? (
              <>
                {words.slice(0, -name.length)}
                <button type="button" className="link" onClick={() => void useStore.getState().open(path)}>
                  {name}
                </button>
              </>
            ) : (
              words
            )}
          </span>
          <span className="count">
            {who(row.origin)}, {when(row.at)}
            {undone && ", undone"}
            {row.erased && ", erased"}
          </span>
        </span>
        {!row.erased && (
          <>
            <TakeBack
              undone={undone}
              newest={newest}
              disabled={busy}
              onClick={() =>
                guard(
                  undone
                    ? redo(rows)
                    : run(
                        () =>
                          several
                            ? api.historyUndoSome(rows.map((r) => r.id))
                            : api.historyUndoChange(row.id),
                        rows,
                      ),
                )
              }
            />
            {!several && (
              <button
                type="button"
                className="btn ghost icon reveal"
                aria-label={`Erase for good: ${subject(row)}`}
                title="Erase for good"
                disabled={busy}
                onClick={() => setErasing(row)}
              >
                <Trash2 aria-hidden />
              </button>
            )}
          </>
        )}
      </RevealGroup>
    );
  };

  const requestRow = (request: RequestRow, newest: boolean) => {
    const rows = open[request.id];
    const undone = request.undone === request.changes;
    const single = request.changes === 1 ? singles[request.id] : undefined;
    const title =
      single && (request.origin === "user" || request.text.startsWith("Undo"))
        ? describe(single)
        : request.text.replace(/^Undo: /, "Undid: ");
    return (
      <div key={`r${request.id}`}>
        <RevealGroup className={`list-row history-row ${undone ? "undone" : ""}`}>
          <button
            type="button"
            className="history-toggle with-mark grow"
            aria-expanded={Boolean(rows)}
            onClick={() => void toggle(request.id)}
          >
            <ChevronRight className="chevron" aria-hidden />
            <span className="history-what">
              <span className="history-title">{title}</span>
              <span className="count">
                {who(request.origin)}, {when(request.at)}, {request.changes}{" "}
                {request.changes === 1 ? "change" : "changes"}
                {undone ? ", undone" : request.undone > 0 && ", partly undone"}
              </span>
            </span>
          </button>
          <TakeBack
            undone={undone}
            newest={newest}
            disabled={busy}
            onClick={() =>
              guard(undone ? api.historyChanges({ request: request.id }).then(redo) : undoRequest(request))
            }
          />
        </RevealGroup>
        {rows && <div className="history-changes">{rowsOf(rows).map((r) => changeRow(r))}</div>}
      </div>
    );
  };

  return (
    <div className="main single">
      <section className="panel card flush" aria-label="History">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>{only ? "Changes of one request" : "History"}</h2>
              <p>
                {only
                  ? "Undo one change, or all of them. Undo keeps what you wrote afterwards."
                  : "What changed in your second brain and in the settings. Undo keeps what you wrote afterwards."}
              </p>
            </div>
            {only && (
              <div className="line">
                <button type="button" className="btn small" onClick={() => void go({ at: "history" })}>
                  Show all history
                </button>
              </div>
            )}
            {problem ? (
              <ErrorState
                title="The history cannot be shown."
                reason={problem}
                actions={[{ label: "Try again", onClick: () => void load() }]}
              />
            ) : !items ? (
              <LoadingRows />
            ) : items.length === 0 ? (
              <div className="card inset">
                <EmptyState>Nothing is recorded yet. Changes appear here as you make them.</EmptyState>
              </div>
            ) : (
              <div className="card inset">
                <div>
                  {items.map((item, i) =>
                    "request" in item ? requestRow(item.request, i === 0) : changeRow([item.row], i === 0),
                  )}
                </div>
                {more && (
                  <button type="button" className="btn ghost" onClick={() => setLimit(limit + PAGE)}>
                    Show older
                  </button>
                )}
              </div>
            )}
          </div>
        </div>
      </section>
      {conflicts.length > 0 && (
        <ConflictDialog
          conflict={conflicts[0]}
          onKeep={(choice) => void keep(choice)}
          onClose={() => setConflicts([])}
        />
      )}
      {erasing && (
        <ConfirmDialog
          title="Erase this change for good?"
          action="Erase for good"
          onConfirm={() => erase(erasing)}
          onClose={() => setErasing(null)}
        >
          The recorded text of "{subject(erasing)}" is removed from the history, with copies of it in other
          entries. This cannot be undone. The note or setting itself stays as it is.
        </ConfirmDialog>
      )}
    </div>
  );
}
