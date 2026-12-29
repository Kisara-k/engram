// The fields of an idea in a review. Each keeps what is typed to itself and reports it when left, so
// that typing draws one field again and not the review.
import { type KeyboardEvent, type RefObject, useState } from "react";
import { SuggestInput } from "../../design/SuggestInput";

/** Back to the idea the field is in, where the review's keys work. Leaving the field saves it. */
function leave(e: KeyboardEvent<HTMLElement>) {
  e.preventDefault();
  e.stopPropagation();
  e.currentTarget.closest<HTMLElement>("[data-idea]")?.focus();
}

const leaves = (e: KeyboardEvent, line: boolean) =>
  !e.nativeEvent.isComposing &&
  !e.ctrlKey &&
  !e.metaKey &&
  (e.key === "Escape" || (line && e.key === "Enter"));

export function Field(props: {
  label: string;
  value: string;
  className: string;
  line?: boolean;
  placeholder?: string;
  field?: RefObject<HTMLInputElement | null>;
  onCommit: (value: string) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const line = Boolean(props.line);
  const shared = {
    className: props.className,
    "aria-label": props.label,
    placeholder: props.placeholder,
    value: draft ?? props.value,
    onKeyDown: (e: KeyboardEvent<HTMLElement>) => leaves(e, line) && leave(e),
    onBlur: () => {
      if (draft !== null && draft !== props.value) props.onCommit(draft);
      setDraft(null);
    },
  };
  return line ? (
    <input {...shared} ref={props.field} onChange={(e) => setDraft(e.target.value)} />
  ) : (
    <textarea {...shared} onChange={(e) => setDraft(e.target.value)} />
  );
}

export function TopicField(props: { topic: string; topics: string[]; onCommit: (topic: string) => void }) {
  const [draft, setDraft] = useState(props.topic);
  return (
    <SuggestInput
      className="review-topic-field"
      aria-label="Topic"
      placeholder="None"
      suggestions={props.topics}
      value={draft}
      onChange={setDraft}
      onBlur={() => draft !== props.topic && props.onCommit(draft)}
      onKeyDown={(e) => leaves(e, true) && leave(e)}
    />
  );
}
