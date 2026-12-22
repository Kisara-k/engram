// Topics: the tag tree, or with a `topic` that topic's page. Both arrive with a later task.
import { useCallback } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { EmptyState, Pending } from "../../design/ui";

export function TagsPane(props: { topic?: string }) {
  const { topic } = props;
  const hasTopics = useStore((s) => s.listing.tags.length > 0);
  const load = useCallback(() => api.topicItems(topic ?? ""), [topic]);
  const title = topic ?? "Topics";
  return (
    <div className="main single">
      <section className="panel glass" aria-label={title}>
        <header className="view-head">
          <h2 className="view-title">{title}</h2>
        </header>
        {topic ? (
          <Pending load={load} errorTitle="This topic could not be loaded.">
            The notes of this topic are not listed here yet.
          </Pending>
        ) : (
          <EmptyState>
            {hasTopics
              ? "The topic tree is still to come. A tag in any note opens its topic."
              : "Topics appear when notes carry tags."}
          </EmptyState>
        )}
      </section>
    </div>
  );
}
