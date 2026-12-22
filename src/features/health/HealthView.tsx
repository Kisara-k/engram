// Health: figures and lists of what needs attention (links to notes that do
// not exist, notes nothing links to, empty notes, notes without tags).
import { FilePlus2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { api, errorMessage, type Health, type NoteMeta } from "../../core/api";
import { useStore } from "../../core/store";
import { relativeTime, titleOf } from "../../core/text";
import { EmptyState, ErrorState, KindDot, LoadingRows } from "../../design/ui";
import "./health.css";

const LIMIT = 40;

function Group(props: { title: string; count: number; hint: string; children: ReactNode }) {
  if (props.count === 0) return null;
  return (
    <div className="card">
      <div className="card-head">
        <h3 className="grow">
          {props.title} <span className="count">{props.count.toLocaleString()}</span>
        </h3>
      </div>
      <p className="hint">{props.hint}</p>
      <div>{props.children}</div>
      {props.count > LIMIT && <p className="hint">Showing the first {LIMIT}.</p>}
    </div>
  );
}

function NoteRows(props: { notes: NoteMeta[] }) {
  const open = useStore((s) => s.open);
  return (
    <>
      {props.notes.slice(0, LIMIT).map((n) => (
        <div key={n.path} className="list-row">
          <KindDot kind={n.kind} />
          <button type="button" className="link grow" onClick={() => void open(n.path)}>
            {titleOf(n.name, n.kind)}
          </button>
          <span className="count">{relativeTime(n.mtime)}</span>
        </div>
      ))}
    </>
  );
}

export function HealthView() {
  const revision = useStore((s) => s.revision);
  const { open, openTarget } = useStore.getState();
  const [health, setHealth] = useState<Health | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    api.health().then(
      (found) => {
        setHealth(found);
        setProblem(null);
      },
      (e) => setProblem(errorMessage(e)),
    );
  }, [revision, attempt]);

  if (!health || problem)
    return (
      <div className="main single">
        <section className="panel glass" aria-label="Health">
          <div className="page">
            <div className="page-inner">
              <div className="page-head">
                <h2>Health</h2>
              </div>
              {problem ? (
                <ErrorState
                  title="The health of your second brain cannot be shown."
                  reason={problem}
                  actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
                />
              ) : (
                <LoadingRows />
              )}
            </div>
          </div>
        </section>
      </div>
    );
  const clean =
    health.unresolved.length + health.orphans.length + health.empty.length + health.untagged.length === 0;

  return (
    <div className="main single">
      <section className="panel glass" aria-label="Health">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>Health</h2>
              <p>What your second brain holds, and the loose ends worth tidying so ideas stay connected.</p>
            </div>
            <div className="tiles">
              <div className="tile">
                <strong>{health.stats.notes.toLocaleString()}</strong>
                <span>notes</span>
              </div>
              <div className="tile">
                <strong>{health.stats.links.toLocaleString()}</strong>
                <span>links</span>
              </div>
              <div className="tile">
                <strong>{health.stats.words.toLocaleString()}</strong>
                <span>words</span>
              </div>
              <div className="tile">
                <strong>{health.stats.tags.toLocaleString()}</strong>
                <span>topics</span>
              </div>
            </div>

            {clean && (
              <div className="card">
                <EmptyState>
                  Nothing needs attention: every link leads somewhere and every note is connected.
                </EmptyState>
              </div>
            )}

            <Group
              title="Links to notes that do not exist"
              count={health.unresolved.length}
              hint="Create the note, or open a note that links to it and fix the link."
            >
              {health.unresolved.slice(0, LIMIT).map((u) => {
                // A note that links twice is named once.
                const sources = [...new Map(u.sources.map((s) => [s.path, s])).values()];
                return (
                  <div key={u.target} className="list-row">
                    <KindDot kind="missing" />
                    <span className="grow ellipsis">
                      {u.target}
                      <span className="count"> linked from </span>
                      {sources.slice(0, 3).map((s, i) => (
                        <span key={`${s.path}:${i}`}>
                          {i > 0 && <span className="count">, </span>}
                          <button
                            type="button"
                            className="link health-inline"
                            onClick={() => void open(s.path)}
                          >
                            {s.name}
                          </button>
                        </span>
                      ))}
                      {sources.length > 3 && <span className="count"> and {sources.length - 3} more</span>}
                    </span>
                    <button
                      type="button"
                      className="quiet-button small"
                      onClick={() => void openTarget(u.target, sources[0]?.path ?? "")}
                    >
                      <FilePlus2 aria-hidden /> Create
                    </button>
                  </div>
                );
              })}
            </Group>
            <Group
              title="Notes nothing links to"
              count={health.orphans.length}
              hint="These notes have no links in or out. Open one and connect it from the panel beside it."
            >
              <NoteRows notes={health.orphans} />
            </Group>
            <Group
              title="Empty notes"
              count={health.empty.length}
              hint="Notes with a title and nothing else."
            >
              <NoteRows notes={health.empty} />
            </Group>
            <Group
              title="Notes without topics"
              count={health.untagged.length}
              hint="Topics are optional. Write a #tag in a note to put it in one."
            >
              <NoteRows notes={health.untagged} />
            </Group>
          </div>
        </div>
      </section>
    </div>
  );
}
