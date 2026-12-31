// What a page adds after the text, by kind. A section without content is not drawn, except the one
// the page exists for, which says what would be there.
import type { IdeaRef, ItemRef, PageContext } from "../../core/api";
import { useStore } from "../../core/store";
import { titleOf } from "../../core/text";
import { Chip, KindDot, Menu, Pill, RevealGroup } from "../../design/ui";
import { IdeaEntries } from "../actions/IdeaEntries";
import { connect, RELATION_WORDS, RELATIONS } from "./connect";
import { Connections, Suggest } from "./Connections";
import { OwnWords } from "./OwnWords";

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
        className="page-row-main with-mark"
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

/** What contradicts, supports or applies: not where it is from or which concepts it names. */
const related = (page: PageContext) =>
  page.ties.filter((t) => t.relation !== "source" && t.relation !== "concept");

export function IdeaSections(props: { page: PageContext; content: string }) {
  const { page } = props;
  const ties = page.ties.filter((t) => t.relation !== "source");
  const path = page.item.path;
  return (
    <>
      <OwnWords path={path} content={props.content} />
      <IdeaEntries path={path} />
      <Section title="Connections">
        {ties.length === 0 && <p className="page-secondary">Not connected to anything yet.</p>}
        <Connections ties={ties} page={page.item} />
        <Suggest quiet={ties.length > 0} path={path} ties={page.ties} />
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
                  items={RELATIONS.map((relation) => ({
                    label: RELATION_WORDS[relation],
                    onSelect: () => void connect(path, r.path, relation),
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

/** The connections of a plain note or a journal entry; suggesting is offered on a note. */
export function NoteSections(props: { path: string; page: PageContext | null; suggest: boolean }) {
  const { path, page, suggest } = props;
  if (!page) return null;
  const ties = related(page);
  return (
    <>
      {ties.length > 0 && (
        <Section title="Connections">
          <Connections ties={ties} page={page.item} />
        </Section>
      )}
      {suggest && <Suggest quiet path={path} ties={page.ties} />}
    </>
  );
}

export function ConceptSections(props: { page: PageContext }) {
  const { ideas, related: concepts, item } = props.page;
  const ties = related(props.page);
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
      {ties.length > 0 && (
        <Section title="Connections">
          <Connections ties={ties} page={item} />
        </Section>
      )}
      <Suggest quiet path={item.path} ties={props.page.ties} />
      {concepts.length > 0 && (
        <Section title="Related concepts">
          {concepts.map((r) => (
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
