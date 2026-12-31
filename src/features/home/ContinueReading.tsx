// Long texts the owner stopped in, opened where they stopped.
import { X } from "lucide-react";
import { useState } from "react";
import { dropReadingPlace, type ReadingPlace, readingPlaces } from "../../core/reading";
import { useStore } from "../../core/store";
import { IconButton, KindDot, RevealGroup } from "../../design/ui";
import { focusSection, HomeSection } from "./HomeSection";

const SHOWN = 3;
/** Beyond this a text is as good as finished. */
const FINISHED = 0.98;

export interface Reading extends ReadingPlace {
  title: string;
}

/** A reading copy is `Library/Name (text).md`, a chapter of a long source `Library/Name/03 Title.md`. */
export function readingTitle(path: string, name: string): string {
  const [, source] = /^Library\/([^/]+)\/[^/]+$/.exec(path) ?? [];
  if (source) return `${source}: ${name.replace(/^\d+\s+/, "")}`;
  return name.replace(/ \(text\)$/, "");
}

/** The texts to go on with, the latest first, and a way to take one off the list. */
export function useReading(): [Reading[], (path: string) => void] {
  const notes = useStore((s) => s.listing.notes);
  const [places, setPlaces] = useState(readingPlaces);
  const found = places.flatMap((place) => {
    const note = place.part < FINISHED ? notes.find((n) => n.path === place.path) : undefined;
    return note ? [{ ...place, title: readingTitle(note.path, note.name) }] : [];
  });
  const drop = (path: string) => {
    dropReadingPlace(path);
    setPlaces(readingPlaces());
  };
  return [found.slice(0, SHOWN), drop];
}

export function ContinueReading(props: {
  reading: Reading[];
  onDrop: (path: string) => void;
  first?: boolean;
}) {
  return (
    <HomeSection title="Continue reading" first={props.first}>
      {props.reading.map((text) => (
        <li key={text.path}>
          <RevealGroup className="home-row">
            <button
              type="button"
              className="home-link home-offer line"
              onClick={() => void useStore.getState().open(text.path, { anchor: `^${text.block}` })}
            >
              <KindDot kind="source" />
              <span className="truncate">{text.title}</span>
              <span className="faint">{Math.round(text.part * 100)}% read</span>
            </button>
            <IconButton
              tiny
              className="reveal"
              label={`Take ${text.title} off this list`}
              icon={<X aria-hidden />}
              onClick={(e) => {
                focusSection(e.currentTarget);
                props.onDrop(text.path);
              }}
            />
          </RevealGroup>
        </li>
      ))}
    </HomeSection>
  );
}
