// What a source gave: its ideas in order of importance, what adding it changed, and its text.
import { BookOpenText } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type Learned, type PageContext } from "../../../core/api";
import { useStore } from "../../../core/store";
import { learnedParts, many, when } from "../../history/text";
import { noteName } from "../../review/text";
import { SourceReferences } from "../../actions/IdeaEntries";
import { IdeaRow, Section } from "../sections";

export function SourceSections(props: { page: PageContext }) {
  const { page } = props;
  const revision = useStore((s) => s.revision);
  const [changed, setChanged] = useState<Learned[]>([]);
  const { showChanges, openPeek, ask, open, go } = useStore.getState();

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
            <p className="page-secondary">No ideas were kept from this source.</p>
            <button
              type="button"
              className="btn small page-action"
              onClick={() => void ask(`Add ideas from the source [[${page.item.name}]] to my second brain.`)}
            >
              Add ideas from it
            </button>
          </>
        ) : (
          <>
            {page.ideas.map((idea) => (
              <IdeaRow key={idea.path} idea={idea} />
            ))}
            <button
              type="button"
              className="btn small page-action"
              onClick={() => void go({ at: "briefing", source: page.item.path })}
            >
              How does this fit with the rest?
            </button>
          </>
        )}
      </Section>
      <SourceReferences path={page.item.path} />
      {changed.length > 0 && (
        <Section title="What this changed">
          {changed.map((entry) => (
            <div key={entry.request} className="learned-entry">
              <p>{learnedParts(entry)}</p>
              {entry.sources > 1 && (
                <p className="page-secondary">Together with {many(entry.sources - 1, "other source")}</p>
              )}
              {entry.added_to.length > 0 && (
                <p className="page-secondary">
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
                className="btn ghost small page-action"
                onClick={() => void showChanges([entry.request])}
              >
                {entry.sources > 1 ? `Undo these ${entry.sources} sources` : "Undo this source"}
              </button>
            </div>
          ))}
        </Section>
      )}
      {page.texts.length > 0 && (
        <Section title="In the library">
          {page.texts.map((text) => (
            <div key={text.path} className="library-text">
              <button type="button" className="btn ghost small" onClick={() => void openPeek(text.path)}>
                <BookOpenText aria-hidden /> {page.texts.length > 1 ? noteName(text.path) : "Full text"}
              </button>
              {text.edited && <span className="page-secondary">Changed by hand since it was kept.</span>}
            </div>
          ))}
        </Section>
      )}
    </>
  );
}
