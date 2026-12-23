// The router: what the main area shows for the store's place, and the peek over it.
import { type CollectionSpec } from "../core/api";
import { useStore } from "../core/store";
import { ActionsView } from "../features/actions/ActionsView";
import { BriefingView } from "../features/briefing/BriefingView";
import { AssistantView } from "../features/assistant/AssistantView";
import { CollectionView, type CollectionKind } from "../features/collections/CollectionView";
import { GraphView } from "../features/graph/GraphView";
import { HealthView } from "../features/health/HealthView";
import { HistoryView } from "../features/history/HistoryView";
import { HomeView } from "../features/home/HomeView";
import { AddSourceView } from "../features/ingest/AddSourceView";
import { ReviewView } from "../features/review/ReviewView";
import { TagsPane } from "../features/tags/TagsPane";
import { ItemView } from "./ItemView";
import { Peek } from "./Peek";

const spec = (kind: CollectionKind): CollectionSpec => ({
  kind,
  topic: null,
  source: null,
  where: [],
  sort: [],
  group: null,
  columns: null,
  limit: null,
});

const COLLECTIONS: Record<CollectionKind, { title: string; spec: CollectionSpec }> = {
  source: { title: "Sources", spec: spec("source") },
  idea: { title: "Ideas", spec: spec("idea") },
  note: { title: "Notes", spec: spec("note") },
  board: { title: "Boards", spec: spec("board") },
};

function Shown() {
  const place = useStore((s) => s.place);
  switch (place.at) {
    case "home":
      return <HomeView />;
    case "assistant":
      return <AssistantView />;
    case "collection":
      return <CollectionView key={place.kind} {...COLLECTIONS[place.kind]} />;
    case "actions":
      return <ActionsView key={place.topic ?? ""} topic={place.topic} />;
    case "briefing":
      return <BriefingView key={place.topic ?? place.question} {...place} />;
    case "topics":
      return <TagsPane />;
    case "topic":
      return <TagsPane topic={place.topic} />;
    case "graph":
      return <GraphView />;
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
  return (
    <div className="stage">
      <Shown />
      <Peek />
    </div>
  );
}
