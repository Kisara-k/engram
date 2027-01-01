// Topics: the tag tree, or with a `topic` that topic's page: its parents, its nested topics and
// everything under it as a collection.
import { useCallback, useEffect, useMemo, useState } from "react";
import { api, type CollectionSpec, type TagNode } from "../../core/api";
import { errorMessage } from "../../core/api/app";
import { useStore } from "../../core/store";
import { Chip, EmptyState, ErrorState, LoadingRows, Menu } from "../../design/ui";
import { CollectionView } from "../collections/CollectionView";
import { ConflictDialog } from "../history/ConflictDialog";
import { useUndoRequests } from "../history/useUndoRequests";
import { AlikeTopics } from "./AlikeTopics";
import { type Change, TopicDialog, topicMenu } from "./TopicDialog";
import { type TopicSort, TopicTree } from "./TopicTree";
import { ToggleBar } from "../../theme-kit/ui/ToggleBar";
import "./tags.css";
import { toast } from "../../theme-kit/ui/toast";

function find(nodes: TagNode[], tag: string): TagNode | null {
  const wanted = tag.toLowerCase();
  for (const node of nodes) {
    if (node.tag.toLowerCase() === wanted) return node;
    const below = find(node.children, tag);
    if (below) return below;
  }
  return null;
}

const openTopic = (topic: string) => void useStore.getState().go({ at: "topic", topic });

const SORTS = [
  { value: "name", label: "By name" },
  { value: "count", label: "By count" },
] as const;

export function TagsPane(props: { topic?: string }) {
  const { topic } = props;
  const revision = useStore((s) => s.revision);
  const [tree, setTree] = useState<TagNode[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [sort, setSort] = useState<TopicSort>("name");
  const [changing, setChanging] = useState<Change | null>(null);
  const close = useCallback(() => setChanging(null), []);
  const undo = useUndoRequests(() => void useStore.getState().refresh());

  useEffect(() => {
    let live = true;
    api
      .tagsTree()
      .then((found) => {
        if (!live) return;
        setTree(found);
        setError(null);
      })
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [revision, attempt]);

  const node = topic && tree ? find(tree, topic) : null;
  const spec = useMemo<CollectionSpec>(
    () => ({
      kind: null,
      topic: topic ?? null,
      source: null,
      where: [],
      sort: [],
      group: null,
      columns: null,
      limit: null,
    }),
    [topic],
  );
  const parents = (topic ?? "").split("/").slice(0, -1);
  const title = topic ? topic.slice(topic.lastIndexOf("/") + 1) : "Topics";

  const renamed = (from: string, to: string, result: { notes: number; request: number }) => {
    const text = `#${from} is now #${to} in ${result.notes === 1 ? "1 item" : `${result.notes} items`}.`;
    if (result.notes === 0) toast("No item carried this topic.", "info");
    else toast(text, "success", { undo: () => undo.undo([result.request]) });
    if (topic && (topic === from || topic.startsWith(`${from}/`))) openTopic(to + topic.slice(from.length));
  };

  return (
    <div className="main single">
      <section className="panel card flush collection" aria-label={topic ?? "Topics"}>
        <header className="view-head">
          <div className="topic-title">
            {parents.length > 0 && (
              <nav className="topic-parents" aria-label="Parent topics">
                {parents.map((part, i) => (
                  <button key={i} type="button" onClick={() => openTopic(parents.slice(0, i + 1).join("/"))}>
                    {part} /
                  </button>
                ))}
              </nav>
            )}
            <h2 className="view-title">
              {title} {node && <span className="faint">{node.count}</span>}
            </h2>
          </div>
          <span className="grow" />
          {node && (
            <button
              type="button"
              className="btn ghost"
              onClick={() => void useStore.getState().go({ at: "actions", topic: node.tag })}
            >
              Action steps
            </button>
          )}
          {node && (
            <button
              type="button"
              className="btn ghost"
              onClick={() => void useStore.getState().go({ at: "briefing", topic: node.tag })}
            >
              Briefing
            </button>
          )}
          {node && <Menu label="Change this topic" items={topicMenu(node, setChanging)} />}
          {!topic && !!tree?.length && (
            <ToggleBar aria-label="Sort topics" options={SORTS} value={sort} onChange={setSort} />
          )}
        </header>
        {topic ? (
          <>
            {node && node.children.length > 0 && (
              <div className="nested-topics">
                {node.children.map((child) => (
                  <Chip key={child.tag} onClick={() => openTopic(child.tag)}>
                    {child.name} <span className="faint">{child.count}</span>
                  </Chip>
                ))}
              </div>
            )}
            <CollectionView key={topic} spec={spec} title={title} embedded />
          </>
        ) : error ? (
          <ErrorState
            title="Topics could not be loaded."
            reason={error}
            actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
          />
        ) : !tree ? (
          <LoadingRows />
        ) : tree.length === 0 ? (
          <EmptyState>Topics appear when notes carry tags.</EmptyState>
        ) : (
          <>
            <AlikeTopics
              tree={tree}
              onMerge={(node, into) => setChanging({ task: "merge", node, to: into })}
            />
            <TopicTree nodes={tree} sort={sort} onChange={setChanging} />
          </>
        )}
      </section>
      {changing && (
        <TopicDialog
          change={changing}
          tree={tree ?? []}
          onDone={(to, result) => renamed(changing.node.tag, to, result)}
          onClose={close}
        />
      )}
      {undo.conflict && (
        <ConflictDialog
          conflict={undo.conflict}
          onKeep={(keep) => void undo.keep(keep)}
          onClose={undo.close}
        />
      )}
    </div>
  );
}
