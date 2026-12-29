// Reading a source from its page: go on where the reader stopped, or choose a chapter.
import { BookOpenText } from "lucide-react";
import { useEffect, useState } from "react";
import { api, type PageContext, type Reading } from "../../../core/api";
import { continueReading, finishedTexts, readingPlace } from "../../../core/reading";
import { useStore } from "../../../core/store";
import { many } from "../../history/text";
import { Section } from "../sections";

const percent = (part: number) => `${Math.max(1, Math.round(part * 100))}%`;

function progress(path: string, finished: string[]): string | null {
  const place = readingPlace(path);
  if (place) return `${percent(place.part)} read`;
  return finished.includes(path) ? "Read" : null;
}

export function ReadingSection(props: { page: PageContext }) {
  const { page } = props;
  const revision = useStore((s) => s.revision);
  const { open } = useStore.getState();
  const [reading, setReading] = useState<Reading | null>(null);
  const [all, setAll] = useState(false);
  const has = page.texts.length > 0;
  useEffect(() => {
    if (!has) return;
    let alive = true;
    api.reading(page.item.path).then(
      (found) => alive && setReading(found),
      () => {},
    );
    return () => {
      alive = false;
    };
  }, [page.item.path, has, revision]);
  if (!has) return null;

  const paths = page.texts.map((t) => t.path);
  const parts = reading?.parts ?? [];
  const on = continueReading(paths);
  const finished = finishedTexts();
  const at = on && parts.find((p) => p.path === on.path);
  const where = [paths.length > 1 && at?.title, on?.place && percent(on.place.part)].filter(Boolean);
  const edited = page.texts.filter((t) => t.edited).length;

  return (
    <Section title="Read it">
      <div className="row">
        <button
          type="button"
          className={on ? "btn primary" : "btn"}
          onClick={() => void open(on?.path ?? paths[0])}
        >
          <BookOpenText aria-hidden /> {on ? "Continue reading" : "Read the text"}
        </button>
        {where.length > 0 && <span className="page-muted">{where.join(", ")}</span>}
        {parts.length > 1 && (
          <button type="button" className="btn ghost small" aria-expanded={all} onClick={() => setAll(!all)}>
            {many(parts.length, "chapter")}
          </button>
        )}
      </div>
      {edited > 0 && <p className="page-muted">Changed by hand since it was kept.</p>}
      {all && (
        <ol className="read-parts">
          {parts.map((p) => {
            const facts = [progress(p.path, finished), p.ideas > 0 && many(p.ideas, "idea")];
            return (
              <li key={p.path}>
                <button type="button" className="read-part" onClick={() => void open(p.path)}>
                  <span className="grow">{p.title}</span>
                  <span className="faint">{facts.filter(Boolean).join(", ")}</span>
                </button>
              </li>
            );
          })}
        </ol>
      )}
    </Section>
  );
}
