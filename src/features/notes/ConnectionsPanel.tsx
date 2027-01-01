// The right panel of an item: what is common to all kinds. Where it is linked from, where it is
// only mentioned, its outline and the boards that show it.
import { Link2 } from "lucide-react";
import { type CSSProperties, useEffect, useState } from "react";
import { api, type Connections, type ItemRef, type PageContext } from "../../core/api";
import { drawnLines } from "../../core/markdown/drawn.ts";
import { kindAt, useStore } from "../../core/store";
import { contextText, linkMention, titleOf } from "../../core/text";
import { KindDot, LoadingRows } from "../../design/ui";
import { AtHand } from "../athand/AtHand";
import { LocalGraph } from "../graph/LocalGraph";
import { toast } from "../../theme-kit/ui/toast";
import { undoing } from "../history/undo";

/** The paths a page of this kind already lists, which the panel leaves to it. */
export function listedOnPage(page: PageContext | null, kind: string): Set<string> {
  if (!page) return new Set();
  // A concept, a note and a journal entry draw their connections, but not a source or a concept.
  const related = page.ties
    .filter((t) => t.relation !== "source" && t.relation !== "concept")
    .map((t) => t.item);
  const items: ItemRef[] =
    kind === "idea"
      ? [...page.ties.map((t) => t.item), ...page.sources]
      : kind === "source"
        ? page.ideas
        : kind === "concept"
          ? [...page.ideas, ...page.related, ...related]
          : related;
  return new Set(items.map((i) => i.path));
}

export function ConnectionsPanel(props: { path: string; connections: Connections | null }) {
  const current = props.path;
  const revision = useStore((s) => s.revision);
  const { open, refresh, fail, flushPath } = useStore.getState();
  const c = props.connections;
  // The sections the page draws itself are not in its text, so the outline leaves them out.
  const kind = useStore((s) => kindAt(s.listing, current));
  const [hidden, setHidden] = useState<[number, number][]>([]);
  useEffect(() => {
    let alive = true;
    api.read(current).then(
      (doc) => alive && setHidden(drawnLines(doc.content, kind)),
      () => alive && setHidden([]),
    );
    return () => {
      alive = false;
    };
  }, [current, kind, c]);
  const headings = (c?.headings ?? []).filter(
    (h) => !hidden.some(([from, to]) => h.line >= from && h.line <= to),
  );
  const [page, setPage] = useState<PageContext | null>(null);
  const boards = page?.boards ?? [];
  const listed = listedOnPage(page, kind);
  const backlinks = (c?.backlinks ?? []).filter((b) => !listed.has(b.path));
  const self = current.split("/").pop()!.replace(/\.md$/, "");

  useEffect(() => {
    let alive = true;
    api.knowledgePage(current).then(
      (found) => alive && setPage(found),
      () => alive && setPage(null),
    );
    return () => {
      alive = false;
    };
  }, [current, revision]);

  const linkMentionIn = async (path: string, name: string) => {
    try {
      await flushPath(path);
      const doc = await api.read(path);
      const mine = current.split("/").pop()!.replace(/\.md$/, "");
      const next = linkMention(doc.content, mine);
      if (!next) return void toast(`No plain mention of "${mine}" was found in ${name}.`, "info");
      const request = await api.change(path, next, doc.hash, `Linked ${mine} in ${name}`);
      await refresh();
      toast(`Mention linked in "${name}"`, "success", { undo: undoing(request) });
    } catch (e) {
      fail(e);
    }
  };

  return (
    <aside className="panel card flush side-panel" aria-label="Connections">
      <div className="panel-head">
        <span className="panel-title">Connections</span>
      </div>
      <div className="panel-body">
        {!c ? (
          <LoadingRows />
        ) : (
          <>
            <AtHand path={current} />
            {/* Nothing to add to what the page lists: no heading with a nought under it. */}
            {(backlinks.length > 0 || c.backlinks.length === 0) && (
              <>
                <div className="section-label">
                  {listed.size > 0 ? "Also linked from" : "Linked from"}{" "}
                  <span className="count">{backlinks.length}</span>
                </div>
                {c.backlinks.length === 0 && <p className="hint conn-note">Nothing links here yet.</p>}
                {backlinks.map((b, i) => (
                  <button
                    key={`${b.path}:${b.line}:${i}`}
                    type="button"
                    className="conn"
                    onClick={() => void open(b.path)}
                  >
                    <span className="conn-title with-mark">
                      <KindDot kind={b.kind} />
                      <span className="conn-name">{titleOf(b.name, b.kind)}</span>
                    </span>
                    {contextText(b.context, self) && (
                      <span className="conn-context">{contextText(b.context, self)}</span>
                    )}
                  </button>
                ))}
              </>
            )}
            {c.mentions.length > 0 && (
              <>
                <div className="section-label">
                  Mentions without a link <span className="count">{c.mentions.length}</span>
                </div>
                {c.mentions.map((m) => (
                  <div key={m.path} className="conn-row">
                    <button type="button" className="conn" onClick={() => void open(m.path)}>
                      <span className="conn-title with-mark">
                        <KindDot kind={m.kind} />
                        <span className="conn-name">{titleOf(m.name, m.kind)}</span>
                      </span>
                      <span className="conn-context">{contextText(m.context)}</span>
                    </button>
                    <button
                      type="button"
                      className="btn ghost icon small"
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
            <LocalGraph path={current} />
            {headings.length > 0 && (
              <>
                <div className="section-label">Outline</div>
                {headings.map((h, i) => (
                  <button
                    key={`${h.line}:${i}`}
                    type="button"
                    className="outline-row truncate"
                    style={{ "--depth": h.level - 1 } as CSSProperties}
                    onClick={() =>
                      window.dispatchEvent(new CustomEvent("engram:goto-line", { detail: h.line }))
                    }
                  >
                    {h.text}
                  </button>
                ))}
              </>
            )}
            {boards.length > 0 && (
              <>
                <div className="section-label">On boards</div>
                {boards.map((b) => (
                  <button key={b.path} type="button" className="conn" onClick={() => void open(b.path)}>
                    <span className="conn-title with-mark">
                      <KindDot kind="board" />
                      <span className="conn-name">{b.name}</span>
                    </span>
                  </button>
                ))}
              </>
            )}
          </>
        )}
      </div>
    </aside>
  );
}
