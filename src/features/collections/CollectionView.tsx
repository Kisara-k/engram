// The items of one kind, or of one topic: a table or cards over `collection_query`, arranged by the
// user and remembered per collection. No view files, formulas or rollups.
import { type ComponentProps, useCallback, useEffect, useState } from "react";
import {
  api,
  type CollectionResult,
  type CollectionSpec,
  type PropertyInfo,
  type PropValue,
} from "../../core/api";
import { errorMessage } from "../../core/api/app";
import { pluralOf, useNoteKinds } from "../../core/kinds";
import { useStore } from "../../core/store";
import { EmptyState, ErrorState, LoadingRows, PromptDialog } from "../../design/ui";
import { trySetProperty } from "../notes/properties/set";
import { Cards } from "./cards/Cards";
import { type Arrangement, keep, load } from "./state";
import { Table } from "./Table";
import { fieldsOf, Toolbar } from "./Toolbar";
import "./collections.css";

export function CollectionView(props: {
  spec: CollectionSpec;
  title: string;
  /** Inside another page, which gives the title and the panel. */
  embedded?: boolean;
}) {
  const { spec, title, embedded } = props;
  // The order of a topic's kinds: ideas first.
  const kinds = useNoteKinds();
  const rank = (key: PropValue | null) => kinds.indexOf(String(key?.value));
  const [arrangement, setArrangement] = useState(() => load(spec));
  const [result, setResult] = useState<CollectionResult | null>(null);
  const [catalogue, setCatalogue] = useState<PropertyInfo[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [naming, setNaming] = useState(false);
  const revision = useStore((s) => s.revision);
  const { where, sort, group, columns } = arrangement;

  useEffect(() => {
    let live = true;
    Promise.all([api.collectionQuery({ ...spec, where, sort, group, columns }), api.propertiesCatalogue()])
      .then(([found, properties]) => {
        if (!live) return;
        setResult(found);
        setCatalogue(properties);
        setError(null);
      })
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [spec, where, sort, group, columns, revision, attempt]);

  const arrange = (next: Partial<Arrangement>) => {
    const to = { ...arrangement, ...next };
    keep(spec, to);
    setArrangement(to);
  };
  const edit = useCallback(async (path: string, column: string, value: PropValue | null) => {
    await trySetProperty(path, column, value);
  }, []);

  const addSource = {
    label: "Add a source",
    primary: true,
    onClick: () => void useStore.getState().go({ at: "add_source" }),
  };
  const contents: Record<
    string,
    { text: string; action: NonNullable<ComponentProps<typeof EmptyState>["action"]> }
  > = {
    source: { text: "Books, articles and talks you add belong here.", action: addSource },
    idea: { text: "The insights of your sources belong here, one idea each.", action: addSource },
    note: {
      text: "Your own writing belongs here.",
      action: {
        label: "New note",
        primary: true,
        onClick: () => useStore.getState().set({ newNoteOpen: true }),
      },
    },
    board: {
      text: "Boards for thinking with cards belong here.",
      action: { label: "New board", primary: true, onClick: () => setNaming(true) },
    },
  };
  const content = contents[spec.kind ?? "note"] ?? {
    text: "Engram puts what it finds of this kind here when it reads a source.",
    action: addSource,
  };

  const createBoard = async (name: string) => {
    const { refresh, open, fail } = useStore.getState();
    try {
      const path = await api.itemCreate("Boards", name, "canvas");
      await refresh();
      await open(path);
    } catch (e) {
      fail(e);
    }
  };

  const total = result?.total ?? 0;
  // In a source collection `kind` is the source's own property, not the item's kind.
  let shown = result;
  if (result && group?.property === "kind" && spec.kind !== "source") {
    const groups = result.groups.map((g) => ({
      ...g,
      label: g.key ? pluralOf(String(g.key.value)) : g.label,
    }));
    // A topic lists ideas first.
    if (spec.kind === null) groups.sort((a, b) => rank(a.key) - rank(b.key));
    shown = { ...result, groups };
  }
  // The one group a default grouping can give needs no heading of its own.
  const headings = group !== null && (result?.groups.length ?? 0) > 1;

  let body;
  if (error)
    body = (
      <ErrorState
        title={`${title} could not be loaded.`}
        reason={error}
        actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
      />
    );
  else if (!result || !shown) body = <LoadingRows />;
  else if (total === 0 && where.length > 0)
    body = (
      <EmptyState action={{ label: "Clear filters", onClick: () => arrange({ where: [] }) }}>
        Nothing matches these filters.
      </EmptyState>
    );
  else if (total === 0)
    body = embedded ? (
      <EmptyState>Nothing carries this topic yet.</EmptyState>
    ) : (
      <EmptyState action={content.action}>{content.text}</EmptyState>
    );
  else if (arrangement.layout === "cards") body = <Cards result={shown} headings={headings} />;
  else
    body = (
      <Table
        result={shown}
        arrangement={arrangement}
        label={title}
        headings={headings}
        onArrange={arrange}
        onEdit={edit}
      />
    );

  const toolbar = result && (total > 0 || where.length > 0) && (
    <Toolbar
      fields={fieldsOf(result.columns, catalogue, spec.kind)}
      shown={result.columns.map((c) => c.id)}
      arrangement={arrangement}
      onArrange={arrange}
    />
  );

  if (embedded)
    return (
      <div className="collection embedded">
        {toolbar}
        {body}
      </div>
    );
  return (
    <div className="main single">
      <section className="panel glass collection" aria-label={title}>
        <header className="view-head">
          <h2 className="view-title">
            {title} {result && <span className="faint">{total}</span>}
          </h2>
          <span className="grow" />
          {spec.kind === "idea" && total > 0 && (
            <button
              type="button"
              className="btn ghost"
              title="Ideas that contradict each other, side by side"
              onClick={() => void useStore.getState().go({ at: "disagreements" })}
            >
              Disagreements
            </button>
          )}
          {total > 0 && (
            <button type="button" className="btn ghost" onClick={content.action.onClick}>
              {content.action.label}
            </button>
          )}
        </header>
        {toolbar}
        {body}
      </section>
      {naming && (
        <PromptDialog
          title="New board"
          label="Name"
          action="Create"
          onSubmit={createBoard}
          onClose={() => setNaming(false)}
        />
      )}
    </div>
  );
}
