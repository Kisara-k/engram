// The text of a source around the words an idea rests on, over the review. The source is not in the
// library yet, so this reads it from the waiting review.
import { useEffect, useRef, useState } from "react";
import { api, errorMessage, type ReviewPassage } from "../../core/api";
import { Markdown } from "../../design/Markdown";
import { ErrorState, LoadingRows, SidePanel } from "../../design/ui";

export function PassagePanel(props: { review: number; idea: number; onClose: () => void }) {
  const { review, idea } = props;
  const [passage, setPassage] = useState<ReviewPassage | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const here = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let live = true;
    setError(null);
    api
      .reviewPassage(review, idea)
      .then((found) => live && setPassage(found))
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [review, idea, attempt]);
  useEffect(() => {
    here.current?.scrollIntoView({ block: "center" });
  }, [passage]);

  const place = passage && [
    passage.section !== passage.source && passage.section,
    passage.page !== null && `p. ${passage.page}`,
  ];
  return (
    <SidePanel overlay title={passage?.source ?? ""} label="Passage" onClose={props.onClose}>
      {error && (
        <ErrorState
          title="The passage could not be shown"
          reason={error}
          actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
        />
      )}
      {!error && !passage && <LoadingRows shape="text" />}
      {passage && (
        <>
          {place?.some(Boolean) && <p className="hint">{place.filter(Boolean).join(", ")}</p>}
          {!passage.found && (
            <p className="secondary">
              The quote was not found in the source. This is the start of the part the idea came from.
            </p>
          )}
          {passage.paragraphs.map((p) => (
            <div key={p.n} ref={p.here ? here : undefined} className={p.here ? "review-here" : undefined}>
              <Markdown text={p.text} from="Library/review.md" embedded />
            </div>
          ))}
        </>
      )}
    </SidePanel>
  );
}
