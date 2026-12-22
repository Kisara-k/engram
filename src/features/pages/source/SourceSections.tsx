// What a source gave: its ideas in order of importance, what adding it changed, and its text.
import { useEffect, useState } from "react";
import { api, type Learned, type PageContext } from "../../../core/api";
import { useStore } from "../../../core/store";
import { learnedParts, when } from "../../history/text";
import { IdeaRow, Section } from "../sections";

export function SourceSections(props: { page: PageContext }) {
  const { page } = props;
  const revision = useStore((s) => s.revision);
  const [changed, setChanged] = useState<Learned[]>([]);
  const { showChanges, openPeek, ask, open } = useStore.getState();

  useEffect(() => {
    let alive = true;
    api.learned(page.item.path, 20).then(
      (found) => alive && setChanged(found),
      () => alive && setChanged([]),
    );
    return () => {
      alive = false;
    };
  }, [page.item.path, revision]);

  return (
    <>
      <Section title="Ideas from this source">
        {page.ideas.length === 0 ? (
          <>
            <p className="page-muted">No ideas were kept from this source.</p>
            <button
              type="button"
              className="soft-button small page-action"
              onClick={() => void ask(`Add ideas from the source [[${page.item.name}]] to my second brain.`)}
            >
              Add ideas from it
            </button>
          </>
        ) : (
          page.ideas.map((idea) => <IdeaRow key={idea.path} idea={idea} />)
        )}
      </Section>
      {changed.length > 0 && (
        <Section title="What this changed">
          {changed.map((entry) => (
            <div key={entry.request} className="learned-entry">
              <p>{learnedParts(entry)}</p>
              {entry.added_to.length > 0 && (
                <p className="page-muted">
                  Added to{" "}
                  {entry.added_to.map((n, i) => (
                    <span key={n.path}>
                      {i > 0 && ", "}
                      <a
                        href="#"
                        onClick={(e) => {
                          e.preventDefault();
                          void open(n.path);
                        }}
                      >
                        {n.name}
                      </a>
                    </span>
                  ))}
                </p>
              )}
              <p className="page-faint">{when(new Date(entry.when).toISOString())}</p>
              <button
                type="button"
                className="quiet-button small page-action"
                onClick={() => void showChanges([entry.request])}
              >
                Undo this source
              </button>
            </div>
          ))}
        </Section>
      )}
      {page.source_text && (
        <button
          type="button"
          className="quiet-button small page-action"
          onClick={() => void openPeek(page.source_text!)}
        >
          Full text
        </button>
      )}
    </>
  );
}
