// The router: what the main area shows for the store's place, and the peek over it.
import { type CollectionSpec } from "../core/api";
import { useMemo, useRef } from "react";
import { pluralOf } from "../core/kinds";
import { useStore } from "../core/store";
import { ActionsView } from "../features/actions/ActionsView";
import { BriefingView } from "../features/briefing/BriefingView";
import { AssistantView } from "../features/assistant/AssistantView";
import { CollectionView } from "../features/collections/CollectionView";
import { DecisionsView } from "../features/decide/DecisionsView";
import { DisagreementsView } from "../features/pages/DisagreementsView";
import { GraphView } from "../features/graph/GraphView";
import { HealthView } from "../features/health/HealthView";
import { HistoryView } from "../features/history/HistoryView";
import { HomeView } from "../features/home/HomeView";
import { AddSourceView } from "../features/ingest/AddSourceView";
import { ReviewView } from "../features/review/ReviewView";
import { TagsPane } from "../features/tags/TagsPane";
import { ItemView } from "./ItemView";
import { Peek } from "./Peek";
import { useWayBack } from "./wayback";

const spec = (kind: string): CollectionSpec => ({
  kind,
  topic: null,
  source: null,
  where: [],
  sort: [],
  group: null,
  columns: null,
  limit: null,
});

/** One collection: the view queries again when its spec is another object. */
function Collection({ kind }: { kind: string }) {
  const own = useMemo(() => spec(kind), [kind]);
  return <CollectionView title={pluralOf(kind)} spec={own} />;
}

function Shown() {
  const place = useStore((s) => s.place);
  switch (place.at) {
    case "home":
      return <HomeView />;
    case "assistant":
      return <AssistantView />;
    case "collection":
      return <Collection key={place.kind} kind={place.kind} />;
    case "actions":
      return <ActionsView key={place.topic ?? ""} topic={place.topic} />;
    case "briefing":
      return <BriefingView key={place.topic ?? place.question ?? place.source} {...place} />;
    case "decisions":
      return <DecisionsView key={place.path ?? place.question ?? ""} {...place} />;
    case "topics":
      return <TagsPane />;
    case "topic":
      return <TagsPane topic={place.topic} />;
    case "graph":
      return <GraphView key={place.around ?? ""} around={place.around} />;
    case "disagreements":
      return <DisagreementsView key={place.path ?? ""} path={place.path} />;
    case "history":
      return <HistoryView />;
    case "health":
      return <HealthView />;
    case "add_source":
      return <AddSourceView />;
    case "review":
      return <ReviewView key={place.id} />;
    case "item":
      return <ItemView path={place.path} />;
  }
}

export function Stage() {
  const stage = useRef<HTMLDivElement>(null);
  useWayBack(stage);
  return (
    <div className="stage" ref={stage}>
      <Shown />
      <Peek />
    </div>
  );
}
