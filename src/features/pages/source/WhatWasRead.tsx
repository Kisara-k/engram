// What was read of a source: how many ideas each section gave, and reading one again for more.
import { useEffect, useState } from "react";
import { api, errorMessage, type ItemRef, type SourceRead } from "../../../core/api";
import { useStore } from "../../../core/store";
import { ErrorState, LoadingRows } from "../../../design/ui";
import { many } from "../../history/text";

type ReadSection = SourceRead["sections"][number];

export function gave({ ideas, found, error }: ReadSection): string {
  if (error) return `Not fully read: ${error}`;
  if (found !== null && found > ideas) return `${ideas} of ${many(found, "idea")} kept`;
  return ideas === 0 ? "No ideas" : many(ideas, "idea");
}

export function WhatWasRead(props: { source: ItemRef }) {
  const { path, name } = props.source;
  const [again, setAgain] = useState(0);
  const revision = useStore((s) => s.revision);
  const [open, setOpen] = useState(false);
  const [read, setRead] = useState<SourceRead | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    let alive = true;
    api.sourceRead(path).then(
      (found) => {
        if (!alive) return;
        setRead(found);
        setFailed(null);
      },
      (e) => alive && setFailed(errorMessage(e)),
    );
    return () => {
      alive = false;
    };
  }, [open, path, revision, again]);

  const lookDeeper = async (section: ReadSection) => {
    const { flushAll, go, fail } = useStore.getState();
    setBusy(true);
    try {
      await flushAll();
      await api.requestSubmit(
        `Look deeper into "${section.title}" of [[${name}]]: find ideas, with examples and action steps, that I do not have yet.`,
        [],
        { deeper: { source: path, text: section.text, at: section.at } },
      );
      await go({ at: "assistant" });
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  return (
    <details className="page-section" onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>What was read</summary>
      {failed !== null ? (
        <ErrorState
          title="What was read could not be shown."
          reason={failed}
          actions={[{ label: "Try again", onClick: () => setAgain((n) => n + 1) }]}
        />
      ) : read === null ? (
        <LoadingRows rows={3} />
      ) : (
        <>
          <ul className="read-sections">
            {read.sections.map((section) => (
              <li key={`${section.text}:${section.at}`} className="read-section">
                <span>{section.title}</span>
                <span className="page-secondary">{gave(section)}</span>
                <button
                  type="button"
                  className="btn ghost small"
                  aria-label={`Look deeper: ${section.title}`}
                  disabled={busy}
                  onClick={() => void lookDeeper(section)}
                >
                  Look deeper
                </button>
              </li>
            ))}
          </ul>
          {read.unplaced > 0 && (
            <p className="page-secondary">
              {many(read.unplaced, "idea")} from this source {read.unplaced === 1 ? "names" : "name"} no
              passage.
            </p>
          )}
        </>
      )}
    </details>
  );
}
