// What a page adds after the text, by kind. A section without content is not drawn, except the one
// the page exists for, which says what would be there.
import { Sparkles } from "lucide-react";
import { useState } from "react";
import {
  api,
  type IdeaRef,
  type ItemRef,
  type PageContext,
  type Suggestion,
  type Tie,
  type TieRelation,
} from "../../core/api";
import { useStore } from "../../core/store";
import { contextText, titleOf } from "../../core/text";
import { Chip, KindDot, Menu, Pill, RevealGroup, StrengthBars } from "../../design/ui";
import { IdeaEntries } from "../actions/IdeaEntries";
import { connect, RELATION_WORDS } from "./connect";

const GROUPS: [TieRelation, string][] = [
  ["supports", "Supports"],
  ["contradicts", "Contradicts"],
  ["example_of", "Example of"],
  ["applies_to", "Applies to"],
  ["concept", "Concepts"],
];

export function Section(props: { title: string; children: React.ReactNode }) {
  return (
    <section className="page-section" aria-label={props.title}>
      <h2 className="page-section-title">{props.title}</h2>
      {props.children}
    </section>
  );
}

export function ItemRow(props: {
  item: ItemRef;
  children?: React.ReactNode;
  controls?: React.ReactNode;
  /** The list is one of titled things the page exists for: its names are medium. */
  titled?: boolean;
}) {
  const { item } = props;
  const { open, openPeek } = useStore.getState();
  return (
    <RevealGroup className={props.titled ? "page-row titled" : "page-row"} controls={props.controls}>
      <button
        type="button"
        className="page-row-main"
        onClick={(e) => void (e.ctrlKey || e.metaKey ? openPeek(item.path) : open(item.path))}
      >
        <KindDot kind={item.kind} />
        <span className="page-row-name">{titleOf(item.name, item.kind)}</span>
      </button>
      {props.children}
    </RevealGroup>
  );
}

export function IdeaRow(props: { idea: IdeaRef; source?: boolean }) {
  const { idea } = props;
  return (
    <ItemRow item={idea} titled>
      <span className="page-row-facts">
        {idea.importance === "high" && <span className="badge">High</span>}
        {idea.topics.map((t) => (
          <Pill key={t} onClick={() => void useStore.getState().go({ at: "topic", topic: t })}>
            #{t}
          </Pill>
        ))}
        {props.source && idea.source && <span className="page-secondary">{idea.source.name}</span>}
        {idea.connections > 0 && (
          <span className="page-faint">
            {idea.connections} {idea.connections === 1 ? "connection" : "connections"}
          </span>
        )}
      </span>
    </ItemRow>
  );
}

function Connections(props: { ties: Tie[]; page: string }) {
  return (
    <>
      {GROUPS.map(([relation, label]) => {
        const found = props.ties.filter((t) => t.relation === relation);
        if (found.length === 0) return null;
        return (
          <div key={relation} className="tie-group">
            <h3 className="tie-group-title">{label}</h3>
            {found.map((t) => (
              <div key={`${t.direction}:${t.item.path}`} className="tie">
                <ItemRow item={t.item}>
                  <span className="page-row-facts">
                    {t.strength && <StrengthBars strength={t.strength} />}
                    {t.direction === "in" && <span className="page-faint">points here</span>}
                  </span>
                </ItemRow>
                {t.direction === "in" && contextText(t.context, props.page) && (
                  <p className="tie-context">{contextText(t.context, props.page)}</p>
                )}
              </div>
            ))}
          </div>
        );
      })}
    </>
  );
}

function Suggest(props: { path: string }) {
  const [found, setFound] = useState<Suggestion[] | null>(null);
  const [busy, setBusy] = useState(false);
  const run = async () => {
    setBusy(true);
    try {
      await useStore.getState().flushPath(props.path);
      setFound(await api.suggest(props.path));
    } catch (e) {
      useStore.getState().fail(e);
    }
    setBusy(false);
  };
  return (
    <>
      {found?.map((s) => (
        <ItemRow
          key={s.path}
          item={{ path: s.path, name: s.name, kind: "idea" }}
          controls={
            <button
              type="button"
              className="btn ghost small"
              onClick={() => void connect(props.path, s.name, "Supports")}
            >
              Connect
            </button>
          }
        >
          <span className="tie-context">{s.reason}</span>
        </ItemRow>
      ))}
      {found?.length === 0 && <p className="page-secondary">No convincing connection was found.</p>}
      <button type="button" className="btn small page-action" disabled={busy} onClick={() => void run()}>
        <Sparkles aria-hidden /> {busy ? "Thinking" : "Suggest connections"}
      </button>
    </>
  );
}

export function IdeaSections(props: { page: PageContext }) {
  const { page } = props;
  const ties = page.ties.filter((t) => t.relation !== "source");
  const path = page.item.path;
  return (
    <>
      <IdeaEntries path={path} />
      <Section title="Connections">
        {ties.length === 0 ? (
          <>
            <p className="page-secondary">Not connected to anything yet.</p>
            <Suggest path={path} />
          </>
        ) : (
          <Connections ties={ties} page={page.item.name} />
        )}
      </Section>
      {page.related.length > 0 && (
        <Section title="Related ideas">
          {page.related.map((r) => (
            <ItemRow
              key={r.path}
              item={r}
              controls={
                <Menu
                  tiny
                  label={`Connect ${r.name}`}
                  items={Object.values(RELATION_WORDS).map((word) => ({
                    label: word,
                    onSelect: () => void connect(path, r.name, word),
                  }))}
                  icon={<span className="page-connect">Connect</span>}
                  className="page-connect-button"
                />
              }
            />
          ))}
        </Section>
      )}
    </>
  );
}

export function ConceptSections(props: { page: PageContext }) {
  const { ideas, related } = props.page;
  const bySource = new Map<string, IdeaRef[]>();
  for (const idea of ideas) {
    const key = idea.source?.name ?? "No source";
    bySource.set(key, [...(bySource.get(key) ?? []), idea]);
  }
  return (
    <>
      <Section title="Ideas that share it">
        {ideas.length === 0 && <p className="page-secondary">No idea names this concept yet.</p>}
        {ideas.length > 8
          ? [...bySource].map(([source, list]) => (
              <div key={source} className="tie-group">
                <h3 className="tie-group-title">{source}</h3>
                {list.map((i) => (
                  <IdeaRow key={i.path} idea={i} />
                ))}
              </div>
            ))
          : ideas.map((i) => <IdeaRow key={i.path} idea={i} source />)}
      </Section>
      {related.length > 0 && (
        <Section title="Related concepts">
          {related.map((r) => (
            <ItemRow key={r.path} item={r} />
          ))}
        </Section>
      )}
    </>
  );
}

export function QuestionSections(props: { page: PageContext; answered: boolean }) {
  const { page, answered } = props;
  if (!answered)
    return (
      <div className="page-section row">
        <button
          type="button"
          className="btn primary page-action"
          onClick={() => void useStore.getState().ask(page.item.name)}
        >
          Ask Engram
        </button>
        <button
          type="button"
          className="btn page-action"
          onClick={() => void useStore.getState().go({ at: "briefing", question: page.item.name })}
        >
          Brief me on this
        </button>
      </div>
    );
  if (page.used.length === 0) return null;
  return (
    <Section title="Notes used">
      <div className="row">
        {page.used.map((n) => (
          <Chip key={n.path} kind={n.kind} onClick={() => void useStore.getState().open(n.path)}>
            {n.name}
          </Chip>
        ))}
      </div>
    </Section>
  );
}
