// The page of one item, in the main view or in the peek: the note surface, the details line under
// the title and the kind's sections after the text.
import { useOwnKinds } from "../../core/kinds";
import { type ReactNode, useEffect, useState } from "react";
import { api, errorMessage, type NoteDoc, type PageContext } from "../../core/api";
import { useStore } from "../../core/store";
import { ErrorState, LoadingRows } from "../../design/ui";
import { isKept, KeptBriefing } from "../briefing/KeptBriefing";
import { NoteSurface } from "../notes/NoteSurface";
import { DetailsLine } from "./DetailsLine";
import { PutOnBoard } from "./menu/PutOnBoard";
import { ConceptSections, IdeaSections, NoteSections, QuestionSections } from "./sections";
import { Replaced } from "./Replaced";
import { ReplaceIdea } from "./menu/ReplaceIdea";
import { SourceSections } from "./source/SourceSections";
import { OwnSections } from "./source/OwnSections";
import "./pages.css";

interface Loaded {
  page: PageContext | null;
  error: string | null;
  retry: () => void;
}

function usePage(path: string): Loaded {
  const revision = useStore((s) => s.revision);
  const [attempt, setAttempt] = useState(0);
  const [found, setFound] = useState<{ page: PageContext | null; error: string | null }>({
    page: null,
    error: null,
  });
  useEffect(() => {
    let alive = true;
    api.knowledgePage(path).then(
      (page) => alive && setFound({ page, error: null }),
      (e) => alive && setFound({ page: null, error: errorMessage(e) }),
    );
    return () => {
      alive = false;
    };
  }, [path, revision, attempt]);
  return { ...found, retry: () => setAttempt((n) => n + 1) };
}

export function Sections(props: { doc: NoteDoc; loaded: Loaded }) {
  const { doc, loaded } = props;
  const own = useOwnKinds();
  const kind = doc.meta.kind;
  if (kind === "board") return null;
  // A kept briefing is no source of ideas.
  if (isKept(doc)) return null;
  if (kind === "note" || kind === "journal")
    return (
      <>
        <NoteSections path={doc.meta.path} page={loaded.page} suggest={kind === "note"} />
        <OwnSections path={doc.meta.path} page={loaded.page} />
      </>
    );
  const likeIdea = kind === "idea" || own.some((k) => k.name === kind);
  if (kind !== "source" && !likeIdea && kind !== "concept" && kind !== "question") return null;
  const { page, error, retry } = loaded;
  if (error)
    return (
      <ErrorState
        title="What this page connects to cannot be shown."
        reason={error}
        actions={[{ label: "Try again", onClick: retry }]}
      />
    );
  if (!page) return <LoadingRows />;
  if (kind === "source") return <SourceSections page={page} />;
  if (likeIdea) return <IdeaSections page={page} content={doc.content} />;
  if (kind === "concept") return <ConceptSections page={page} />;
  const answered = doc.properties.some((p) => p.key === "answered" && p.value.value === true);
  return <QuestionSections page={page} answered={answered} />;
}

interface FrameProps {
  path: string;
  peek?: boolean;
  missing?: Set<string>;
  /** More buttons of the page's head. */
  actions?: ReactNode;
}

function Page({ actions, ...props }: FrameProps) {
  const loaded = usePage(props.path);
  const own = useOwnKinds();
  const likeIdea = (kind: string) => kind === "idea" || own.some((k) => k.name === kind);
  return (
    <NoteSurface
      {...props}
      header={(doc) => (
        <>
          {loaded.page && <Replaced page={loaded.page} />}
          <DetailsLine doc={doc} page={loaded.page} />
          {isKept(doc) && <KeptBriefing path={doc.meta.path} />}
        </>
      )}
      below={(doc) => <Sections doc={doc} loaded={loaded} />}
      actions={(doc) => (
        <>
          <PutOnBoard path={doc.meta.path} />
          {likeIdea(doc.meta.kind) && <ReplaceIdea path={doc.meta.path} />}
          {actions}
        </>
      )}
    />
  );
}

export function PageFrame(props: FrameProps) {
  // A new path is a new view: its own text, save queue and editor.
  return <Page key={props.path} {...props} />;
}
