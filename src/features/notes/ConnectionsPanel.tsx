// Right panel for the open note: a small local graph, backlinks, outgoing links, unlinked
// mentions, related notes (with AI suggestions) and the heading outline.
import { Link2, LoaderCircle, Plus, Sparkles } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { api, type Connections, type Graph, type Suggestion } from "../../core/api";
import { useStore } from "../../core/store";
import { linkMention, localGraph } from "../../core/text";
import { KindDot } from "../../design/ui";
import { GraphCanvas } from "../graph/GraphCanvas";
import { openModels } from "../models/state";

type Tab = "links" | "related" | "outline";

export function ConnectionsPanel(props: { connections: Connections | null }) {
  const current = useStore((s) => s.current);
  const revision = useStore((s) => s.revision);
  const aiReady = useStore((s) => s.info?.ai_ready ?? false);
  const insertLink = useStore((s) => s.insertLink);
  const { open, openTarget, refresh, toast, fail } = useStore.getState();
  const c = props.connections;

  const [tab, setTab] = useState<Tab>("links");
  const [graph, setGraph] = useState<Graph | null>(null);
  const [suggestions, setSuggestions] = useState<Suggestion[] | null>(null);
  const [thinking, setThinking] = useState(false);
  const [added, setAdded] = useState<Set<string>>(new Set());

  useEffect(() => {
    api
      .graph()
      .then(setGraph)
      .catch(() => setGraph(null));
  }, [revision]);
  useEffect(() => {
    setSuggestions(null);
    setAdded(new Set());
  }, [current]);

  const local = useMemo(() => (graph && current ? localGraph(graph, current, 1) : null), [graph, current]);

  if (!current || !c) {
    return (
      <aside className="panel glass side-panel" aria-label="Connections">
        <div className="panel-head">
          <span className="panel-title">Connections</span>
        </div>
        <p className="hint" style={{ padding: "0 14px" }}>
          Open a note to see what it connects to.
        </p>
      </aside>
    );
  }

  const add = (name: string, path: string, reason?: string) => {
    insertLink?.(name, reason);
    setAdded((old) => new Set(old).add(path));
  };

  const linkMentionIn = async (path: string, name: string) => {
    try {
      const doc = await api.read(path);
      const mine = current.split("/").pop()!.replace(/\.md$/, "");
      const next = linkMention(doc.content, mine);
      if (!next) return toast(`No plain mention of "${mine}" was found in ${name}.`);
      await api.save(path, next, doc.hash);
      await refresh();
      toast(`Linked the mention in "${name}".`, "ok");
    } catch (e) {
      fail(e);
    }
  };

  const suggest = async () => {
    setThinking(true);
    try {
      await useStore.getState().flush?.();
      setSuggestions(await api.suggest(current));
    } catch (e) {
      fail(e);
    } finally {
      setThinking(false);
    }
  };

  return (
    <aside className="panel glass side-panel" aria-label="Connections">
      <div className="panel-head">
        <span className="panel-title">Connections</span>
      </div>
      <div className="tabs" role="tablist">
        <button type="button" role="tab" aria-selected={tab === "links"} onClick={() => setTab("links")}>
          Links <span className="count">{c.backlinks.length + c.outgoing.length}</span>
        </button>
        <button type="button" role="tab" aria-selected={tab === "related"} onClick={() => setTab("related")}>
          Related <span className="count">{c.related.length}</span>
        </button>
        <button type="button" role="tab" aria-selected={tab === "outline"} onClick={() => setTab("outline")}>
          Outline
        </button>
      </div>
      <div className="panel-body" role="tabpanel">
        {tab === "links" && (
          <>
            {local && local.nodes.length > 1 && (
              <div className="mini-graph">
                <GraphCanvas
                  graph={local}
                  focus={current}
                  compact
                  onOpen={(n) => (n.missing ? void openTarget(n.name, current) : open(n.id))}
                />
              </div>
            )}
            <div className="section-label">
              Linked from <span className="count">{c.backlinks.length}</span>
            </div>
            {c.backlinks.length === 0 && (
              <p className="hint" style={{ padding: "0 6px" }}>
                No note links here yet.
              </p>
            )}
            {c.backlinks.map((b, i) => (
              <button
                key={`${b.path}:${b.line}:${i}`}
                type="button"
                className="conn"
                onClick={() => open(b.path)}
              >
                <span className="conn-title">
                  <KindDot kind={b.kind} />
                  <span className="ellipsis">{b.name}</span>
                </span>
                <span className="conn-context">
                  {b.context.replace(/\[\[([^\]|]+\|)?([^\]]+)\]\]/g, "$2")}
                </span>
              </button>
            ))}
            <div className="section-label">
              Links to <span className="count">{c.outgoing.length}</span>
            </div>
            {c.outgoing.length === 0 && (
              <p className="hint" style={{ padding: "0 6px" }}>
                This note links nowhere. Type [[ to add a link.
              </p>
            )}
            {c.outgoing.map((o) => (
              <button
                key={o.target}
                type="button"
                className="conn"
                onClick={() => void openTarget(o.target, current)}
              >
                <span className="conn-title">
                  <KindDot kind={o.kind ?? "missing"} />
                  <span className="ellipsis">{o.name}</span>
                  {!o.path && <span className="chip">not created</span>}
                </span>
              </button>
            ))}
            {c.mentions.length > 0 && (
              <>
                <div className="section-label">
                  Mentions without a link <span className="count">{c.mentions.length}</span>
                </div>
                {c.mentions.map((m) => (
                  <div key={m.path} className="conn-row">
                    <button type="button" className="conn" onClick={() => open(m.path)}>
                      <span className="conn-title">
                        <KindDot kind={m.kind} />
                        <span className="ellipsis">{m.name}</span>
                      </span>
                      <span className="conn-context">{m.context}</span>
                    </button>
                    <button
                      type="button"
                      className="icon-button tiny"
                      aria-label={`Turn the mention in ${m.name} into a link`}
                      title="Turn the mention into a link"
                      onClick={() => void linkMentionIn(m.path, m.name)}
                    >
                      <Link2 aria-hidden />
                    </button>
                  </div>
                ))}
              </>
            )}
          </>
        )}

        {tab === "related" && (
          <>
            <div className="section-label">Similar notes, not linked yet</div>
            {c.related.length === 0 && (
              <p className="hint" style={{ padding: "0 6px" }}>
                Nothing similar found yet. This fills in as the vault grows.
              </p>
            )}
            {c.related.map((r) => (
              <div key={r.path} className="conn-row">
                <button type="button" className="conn" onClick={() => open(r.path)}>
                  <span className="conn-title">
                    <KindDot kind={r.kind} />
                    <span className="ellipsis">{r.name}</span>
                  </span>
                  <span className="conn-context">{[...new Set(r.reasons)].slice(0, 3).join(", ")}</span>
                </button>
                <button
                  type="button"
                  className="icon-button tiny"
                  disabled={added.has(r.path) || !insertLink}
                  aria-label={`Add a link to ${r.name}`}
                  title="Add a link under Related"
                  onClick={() => add(r.name, r.path)}
                >
                  <Plus aria-hidden />
                </button>
              </div>
            ))}
            <div className="section-label">Suggested by the model</div>
            {!aiReady ? (
              <p className="hint" style={{ padding: "0 6px" }}>
                No model is chosen for the Assistant task, which suggests connections with reasons.
                <br />
                <button
                  type="button"
                  className="soft-button small"
                  style={{ marginTop: 8 }}
                  onClick={openModels}
                >
                  Open Settings on Models
                </button>
              </p>
            ) : (
              <>
                {suggestions?.map((s) => (
                  <div key={s.path} className="conn-row">
                    <button type="button" className="conn" onClick={() => open(s.path)}>
                      <span className="conn-title">
                        <span className="ellipsis">{s.name}</span>
                      </span>
                      <span className="conn-context">{s.reason}</span>
                    </button>
                    <button
                      type="button"
                      className="icon-button tiny"
                      disabled={added.has(s.path) || !insertLink}
                      aria-label={`Add a link to ${s.name} with this reason`}
                      title="Add the link with its reason"
                      onClick={() => add(s.name, s.path, s.reason)}
                    >
                      <Plus aria-hidden />
                    </button>
                  </div>
                ))}
                {suggestions?.length === 0 && (
                  <p className="hint" style={{ padding: "0 6px 6px" }}>
                    The model found no convincing connection.
                  </p>
                )}
                <div style={{ padding: "4px 6px" }}>
                  <button type="button" className="soft-button small" disabled={thinking} onClick={suggest}>
                    {thinking ? <LoaderCircle className="spin" aria-hidden /> : <Sparkles aria-hidden />}
                    {thinking ? "Thinking" : suggestions ? "Suggest again" : "Suggest connections"}
                  </button>
                </div>
              </>
            )}
          </>
        )}

        {tab === "outline" &&
          (c.headings.length === 0 ? (
            <p className="hint" style={{ padding: "8px 6px" }}>
              This note has no headings.
            </p>
          ) : (
            c.headings.map((h, i) => (
              <button
                key={`${h.line}:${i}`}
                type="button"
                className="outline-row"
                style={{ paddingLeft: 8 + (h.level - 1) * 12 }}
                onClick={() => {
                  window.dispatchEvent(new CustomEvent("engram:goto-line", { detail: h.line }));
                  const shown = document.querySelectorAll(".note-body .reader :is(h1, h2, h3, h4, h5, h6)");
                  shown[i]?.scrollIntoView({ block: "start", behavior: "smooth" });
                }}
              >
                {h.text}
              </button>
            ))
          ))}
      </div>
    </aside>
  );
}
