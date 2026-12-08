// Vault health: figures for the vault and lists of what needs attention (links to notes that do
// not exist, notes nothing links to, empty notes, notes without tags).
import { FilePlus2, HeartPulse } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { api, type Health, type NoteMeta } from "../../core/api";
import { useStore } from "../../core/store";
import { relativeTime } from "../../core/text";
import { Empty, KindDot } from "../../design/ui";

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
          <button type="button" className="link grow" onClick={() => open(n.path)}>
            {n.name}
          </button>
          <span className="count">{n.folder || "vault root"}</span>
          <span className="count">{relativeTime(n.mtime)}</span>
        </div>
      ))}
    </>
  );
}

export function HealthView() {
  const revision = useStore((s) => s.revision);
  const { open, openTarget, fail } = useStore.getState();
  const [health, setHealth] = useState<Health | null>(null);

  useEffect(() => {
    api.health().then(setHealth).catch(fail);
  }, [revision, fail]);

  if (!health) return <div className="main single" />;
  const clean =
    health.unresolved.length + health.orphans.length + health.empty.length + health.untagged.length === 0;

  return (
    <div className="main single">
      <section className="panel glass" aria-label="Vault health">
        <div className="page">
          <div className="page-inner">
            <div className="page-head">
              <h2>Vault health</h2>
              <p>What the vault holds, and the loose ends worth tidying so ideas stay connected.</p>
            </div>
            <div className="tiles">
              <div className="tile">
                <b>{health.stats.notes.toLocaleString()}</b>
                <span>notes</span>
              </div>
              <div className="tile">
                <b>{health.stats.links.toLocaleString()}</b>
                <span>links</span>
              </div>
              <div className="tile">
                <b>{health.stats.words.toLocaleString()}</b>
                <span>words</span>
              </div>
              <div className="tile">
                <b>{health.stats.tags.toLocaleString()}</b>
                <span>tags</span>
              </div>
            </div>

            {clean && (
              <div className="card">
                <Empty icon={<HeartPulse aria-hidden />} title="Nothing needs attention">
                  <p>Every link leads somewhere and every note is connected.</p>
                </Empty>
              </div>
            )}

            <Group
              title="Links to notes that do not exist"
              count={health.unresolved.length}
              hint="Create the note, or open a note that links to it and fix the link."
            >
              {health.unresolved.slice(0, LIMIT).map((u) => (
                <div key={u.target} className="list-row">
                  <KindDot kind="missing" />
                  <span className="grow ellipsis">
                    <b>{u.target}</b>
                    <span className="count"> linked from </span>
                    {u.sources.slice(0, 3).map((s, i) => (
                      <span key={`${s.path}:${i}`}>
                        {i > 0 && <span className="count">, </span>}
                        <button
                          type="button"
                          className="link"
                          style={{ display: "inline" }}
                          onClick={() => open(s.path)}
                        >
                          {s.name}
                        </button>
                      </span>
                    ))}
                    {u.sources.length > 3 && <span className="count"> and {u.sources.length - 3} more</span>}
                  </span>
                  <button
                    type="button"
                    className="quiet-button small"
                    onClick={() => void openTarget(u.target, u.sources[0]?.path ?? "")}
                  >
                    <FilePlus2 aria-hidden /> Create
                  </button>
                </div>
              ))}
            </Group>
            <Group
              title="Notes nothing links to"
              count={health.orphans.length}
              hint="These notes have no links in or out. Open one and use the Related tab to connect it."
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
              title="Notes without tags"
              count={health.untagged.length}
              hint="Tags are optional. They help when filtering the note list and the graph."
            >
              <NoteRows notes={health.untagged} />
            </Group>
          </div>
        </div>
      </section>
    </div>
  );
}
