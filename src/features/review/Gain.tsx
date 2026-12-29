// What an existing note would gain from an idea: its text with the new lines marked, worked out by
// the code that saves the review.
import { useEffect, useState } from "react";
import { api, errorMessage, type Gain as Found, type ReviewIdea } from "../../core/api";
import { Markdown } from "../../design/Markdown";
import { LoadingRows } from "../../design/ui";
import { asShown } from "./text";

export function Gain(props: {
  review: number;
  idea: ReviewIdea;
  /** The name of the note. */
  name: string;
  settled: () => Promise<unknown>;
}) {
  const { review, idea, name, settled } = props;
  const [open, setOpen] = useState(false);
  const [gain, setGain] = useState<Found | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Asked again when the idea changes while it is shown.
  useEffect(() => {
    if (!open) return;
    let live = true;
    settled()
      .then(() => api.reviewGain(review, idea.id))
      .then((found) => {
        if (!live) return;
        setGain(found);
        setError(null);
      })
      .catch((e) => live && setError(errorMessage(e)));
    return () => {
      live = false;
    };
  }, [open, review, idea, settled]);

  const also = gain && [
    gain.topics.length > 0 && `It is also filed under ${gain.topics.join(", ")}.`,
    gain.raised && "Its importance becomes high.",
  ];
  return (
    <div className="review-gain">
      <button
        type="button"
        className="btn ghost small"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open);
          setGain(null);
          setError(null);
        }}
      >
        {open ? "Hide" : "Show"} what {name} gains
      </button>
      {open && error && (
        <p className="error-text" role="alert">
          {error}
        </p>
      )}
      {open && !error && !gain && <LoadingRows rows={2} shape="text" label="Comparing the note" />}
      {open && !error && gain && (
        <div className="card inset" role="group" aria-label={`What ${name} gains`}>
          {gain.parts.map((part, at) => {
            const text = <Markdown text={asShown(part.text)} from={gain.note} embedded />;
            return (
              <div key={at}>
                {part.gap && (
                  <p className="hint" aria-hidden>
                    …
                  </p>
                )}
                {part.added ? (
                  <ins className="review-added">
                    <span className="sr-only">Added: </span>
                    {text}
                  </ins>
                ) : (
                  <div className="review-there">{text}</div>
                )}
              </div>
            );
          })}
          {!gain.parts.some((part) => part.added) && (
            <p className="secondary">The note already has all of this. Its text stays the same.</p>
          )}
          {also?.some(Boolean) && <p className="secondary">{also.filter(Boolean).join(" ")}</p>}
        </div>
      )}
    </div>
  );
}
