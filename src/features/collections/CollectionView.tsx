// The items of one kind, or of one topic: a table or cards over `collection_query`, arranged by the
// user and remembered per collection. No view files, formulas or rollups.
import {
  type ComponentProps,
  type RefObject,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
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
import { BulkConflict, SelectionBar } from "./bulk/SelectionBar";
import { useBulk } from "./bulk/useBulk";
import { Cards } from "./cards/Cards";
import { conditionsOf, hasReplaced, quickFor } from "./quick";
import { useSelection } from "./selection";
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
  const { where, sort, group, columns, quick, replaced } = arrangement;
  const root = useRef<HTMLElement>(null);
  const bulk = useBulk();

  useEffect(() => {
    let live = true;
    const conditions = conditionsOf(spec, { where, quick, replaced });
    Promise.all([
      api.collectionQuery({ ...spec, where: conditions, sort, group, columns }),
      api.propertiesCatalogue(),
    ])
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
  }, [spec, where, quick, replaced, sort, group, columns, revision, attempt]);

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
  const byKind = group?.property === "kind" && spec.kind !== "source";
  let shown = result;
  if (result && byKind) {
    const groups = result.groups.map((g) => ({
      ...g,
      label: g.key ? pluralOf(String(g.key.value)) : g.label,
    }));
    // A topic lists ideas first.
    if (spec.kind === null) groups.sort((a, b) => rank(a.key) - rank(b.key));
    shown = { ...result, groups };
  }
  const rows = shown?.groups;
  const order = (rows ?? []).map((g) => g.label).join("\n");
  // By the result and the order of its groups: `rows` is new on every render.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const paths = useMemo(() => (rows ?? []).flatMap((g) => g.rows.map((r) => r.item.path)), [result, order]);
  const selection = useSelection(paths);
  const latest = useRef(selection);
  latest.current = selection;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || document.querySelector(".dialog")) return;
      const at = e.target as HTMLElement;
      if (at !== document.body && !root.current?.contains(at)) return;
      // A field has its own meaning for both.
      if (at.closest('input:not([type="checkbox"]), textarea, select, [role="combobox"], [popover]')) return;
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "a")
        latest.current.all();
      else if (e.key === "Escape" && latest.current.chosen.size > 0) latest.current.clear();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const quicks = quickFor(spec.kind);
  const filtered = where.length > 0 || quicks.some((q) => quick.includes(q.id));
  const someReplaced = hasReplaced(spec.kind, catalogue);
  const fields = result ? fieldsOf(result.columns, catalogue, spec.kind) : [];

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
  else if (total === 0 && filtered)
    body = (
      <EmptyState action={{ label: "Clear filters", onClick: () => arrange({ where: [], quick: [] }) }}>
        Nothing matches these filters.
      </EmptyState>
    );
  else if (total === 0 && someReplaced && !replaced)
    body = (
      <EmptyState action={{ label: "Show them", onClick: () => arrange({ replaced: true }) }}>
        Everything here was replaced by a newer idea.
      </EmptyState>
    );
  else if (total === 0)
    body = embedded ? (
      <EmptyState>Nothing carries this topic yet.</EmptyState>
    ) : (
      <EmptyState action={content.action}>{content.text}</EmptyState>
    );
  else if (arrangement.layout === "cards")
    body = <Cards result={shown} headings={headings} selection={selection} />;
  else
    body = (
      <Table
        result={shown}
        arrangement={arrangement}
        label={title}
        headings={headings}
        selection={selection}
        onArrange={arrange}
        onEdit={edit}
      />
    );

  const toolbar = result && (total > 0 || filtered || someReplaced) && (
    <Toolbar
      fields={fields}
      quick={quicks}
      hasReplaced={someReplaced}
      shown={result.columns.map((c) => c.id)}
      arrangement={arrangement}
      onArrange={arrange}
    />
  );

  const bar = (
    <>
      <SelectionBar
        selection={selection}
        kind={spec.kind}
        topic={spec.topic}
        fields={fields}
        properties={new Set(catalogue.map((p) => p.key))}
        run={bulk.run}
        busy={bulk.busy}
      />
      <BulkConflict undo={bulk.undo} />
    </>
  );

  if (embedded)
    return (
      <div ref={root as RefObject<HTMLDivElement>} className="collection embedded">
        {toolbar}
        {body}
        {bar}
      </div>
    );
  return (
    <div className="main single">
      <section ref={root} className="panel card flush collection" aria-label={title}>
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
        {bar}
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
