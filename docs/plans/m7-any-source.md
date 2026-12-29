# Any source, one form, side by side

Status: in progress (2026-12-29). Requirements: R9, R42, R43, R47 in [SPEC](../SPEC.md).

## What the owner decided
- Whatever is given (pasted text, any file, several files) ends in the same form: the source page
  with its extractions, and the source's formatted text in Markdown. The input file is not kept, a
  PDF neither. Diagrams are kept as pictures the text shows.
- The whole text is kept where that is cheap; a book is kept by chapter.
- No file format is refused as long as it holds useful data. All of the data is in the text.
- The app does side by side whatever does not depend on each other.

## The agent's choices
- A long source (over 60,000 characters, more than one section) is one text per section that was
  read, in `Library/<source>/`. A shorter one is one text, whole. A chapter given later joins the
  same source: each text carries the fingerprint of the whole.
- Pictures are files in `Library/pictures/`, embedded with `![[...]]`.
- Several files are one source each, or parts of one source by a switch, read together and compared
  together in one review. An idea that two of them share becomes one idea with both sources.
- Add a source goes to the reader directly; the Assistant's model is not asked first.

## Contract between the parts
Readers (`ai/readers`): `read_file(path) -> Result<Vec<SourceDoc>>`, never empty; several for a chat
export. A picture is in `SourceDoc::pictures` and stands in the text as a line of its own,
`![[1.png]]` or `![[1.png|caption]]`. Storage gives it its final name.

Window API (`src/core/api`):

```ts
/** One source found in a file. */
interface FoundSource {
  at: number;            // its position in the file
  title: string; kind: string; pictures: number;
  sections: { title: string; words: number }[];
}
/** A file (or the pasted text, with file null): what it holds, or why it cannot be read. */
interface SourceFile { file: string | null; sources: FoundSource[]; error: string | null }
sourcePreview(files: string[], text: string | null, title: string): Promise<SourceFile[]>;

/** RequestOptions gains: what to add. With it the request goes straight to the reader. */
sources?: { file: string; at: number; title?: string; kind?: string; sections?: number[] }[];
/** Set: all of them are parts of one source with this title. */
together?: string;
```
`sections` holds positions; all are read when it is left out. Pasted text is first saved with
`attachText`, whose path is then a `file` like any other. `kind` and `sections` of the old options
stay for the Assistant only.

The review gains `sources: { title: string; kind: string; author: string | null }[]` (one entry for
one source), `source: number` (position in it) on every idea, section and question, and `same_as:
number | null` on an idea: the id of the idea of another source in this review it says again; saved,
it adds its source to that one. `report.sources: string[]` are the paths of the source notes
(`report.source` stays, the first).
