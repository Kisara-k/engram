// What Add a source holds: the files and pasted text given, what was found in each and what of it is
// chosen. Kept outside the view, so it survives switching views and reading goes on meanwhile.
import { create } from "zustand";
import {
  api,
  type Depth,
  errorMessage,
  type FoundSource,
  type SourceChoice,
  type SourceFile,
} from "../../core/api";

/** A file holding more sources than this starts with none of them chosen. */
export const CHOOSE_ALL_UP_TO = 10;

export const INSTRUCTION =
  "Extract the key insights with relevant examples and action steps, and add them to my second brain.";

/** What the owner changed about one found source. */
export interface Edit {
  /** Null keeps the found title. */
  title: string | null;
  /** "" tells the kind from the source. */
  kind: string;
  /** Positions of the sections left out. */
  skipped: number[];
}
export const UNCHANGED: Edit = { title: null, kind: "", skipped: [] };

export interface Reading {
  /** Null while it is being read. */
  found: SourceFile | null;
  /** Positions of the chosen sources. */
  chosen: number[];
  edits: Record<number, Edit>;
}
export interface FileEntry extends Reading {
  /** Of a web page, the kept copy; its address until that is there. */
  path: string;
  /** Set for a web page, as it was given. */
  address?: string;
  /** Tells an answer for this entry from one for an earlier entry of the same path. */
  token: number;
}

export interface Draft {
  files: FileEntry[];
  title: string;
  text: string;
  /** What was found in the pasted text, and for which text and title. */
  pasted: (Reading & { key: string }) | null;
  instruction: string;
  /** How much to take. */
  depth: Depth;
  together: boolean;
  wholeTitle: string;
}

export const initialDraft: Draft = {
  files: [],
  title: "",
  text: "",
  pasted: null,
  instruction: INSTRUCTION,
  depth: "normal",
  together: false,
  wholeTitle: "",
};

export const useDraft = create<Draft>(() => initialDraft);

export const textKey = (draft: Pick<Draft, "text" | "title">) => JSON.stringify([draft.text, draft.title]);

const failed = (file: string | null, error: string): SourceFile => ({ file, sources: [], error });

export const answer = (file: string | null, list: SourceFile[]): SourceFile => {
  const found = list[0];
  return found && (found.error || found.sources.length > 0)
    ? found
    : failed(file, "Nothing was found in it.");
};

const reading = (found: SourceFile): Reading => ({
  found,
  chosen: found.sources.length > CHOOSE_ALL_UP_TO ? [] : found.sources.map((s) => s.at),
  edits: {},
});

let tokens = 0;

/** Adds files and reads them side by side. A file already there stays, unless it could not be read. */
export function addFiles(paths: string[]) {
  const have = useDraft.getState().files;
  const fresh = [...new Set(paths)]
    .filter((path) => !have.some((f) => f.path === path && !f.found?.error))
    .map((path): FileEntry => ({ path, token: ++tokens, found: null, chosen: [], edits: {} }));
  if (fresh.length === 0) return;
  useDraft.setState({
    files: [...have.filter((f) => !fresh.some((n) => n.path === f.path)), ...fresh],
  });
  for (const { path, token } of fresh) {
    const done = (found: SourceFile) =>
      useDraft.setState((s) => ({
        files: s.files.map((f) => (f.token === token ? { ...f, ...reading(found) } : f)),
      }));
    api.sourcePreview([path], null, "").then(
      (list) => done(answer(path, list)),
      (e) => done(failed(path, errorMessage(e))),
    );
  }
}

/** The address a text is, when it is nothing but one. */
export function asAddress(text: string): string | null {
  const only = text.trim();
  return /^https?:\/\/[^\s/]\S*$/i.test(only) && only.length <= 2000 ? only : null;
}

/** Opens a web page and shows it like a file. One already there stays, unless it could not be read. */
export function addAddress(given: string) {
  const address = given.trim();
  const { files } = useDraft.getState();
  if (!address || files.some((f) => f.address === address && !f.found?.error)) return;
  const token = ++tokens;
  const entry: FileEntry = { path: address, address, token, found: null, chosen: [], edits: {} };
  useDraft.setState({ files: [...files.filter((f) => f.address !== address), entry] });
  const done = (found: SourceFile) => {
    const path = found.file ?? address;
    // Removed while it was being opened.
    if (!useDraft.getState().files.some((f) => f.token === token)) return forget(found.file);
    useDraft.setState((s) => ({
      files: s.files.map((f) => (f.token === token ? { ...f, path, ...reading(found) } : f)),
    }));
  };
  api.pageFetch(address).then(
    (found) => done(answer(found.file, [found])),
    (e) => done(failed(null, errorMessage(e))),
  );
}

/** A copy left behind does no harm, so nothing is said when it cannot be removed. */
const forget = (page: string | null) => void (page && api.pageDiscard(page).catch(() => {}));

export function removeFile(path: string) {
  const gone = useDraft.getState().files.find((f) => f.path === path);
  if (gone?.address) forget(gone.found?.file ?? null);
  useDraft.setState((s) => ({ files: s.files.filter((f) => f.path !== path) }));
}

export function changeFile(path: string, patch: Partial<Reading>) {
  useDraft.setState((s) => ({ files: s.files.map((f) => (f.path === path ? { ...f, ...patch } : f)) }));
}

export function changePasted(patch: Partial<Reading>) {
  useDraft.setState((s) => (s.pasted ? { pasted: { ...s.pasted, ...patch } } : {}));
}

/** Choices are by position, so they are kept only while the text splits the same way. */
const shape = (found: SourceFile | null) =>
  JSON.stringify(found?.sources.map((s) => [s.at, s.sections.map((x) => x.title)]));

export function readPasted() {
  const { text, title } = useDraft.getState();
  const key = textKey({ text, title });
  const done = (found: SourceFile) => {
    // An answer for text that has changed since is dropped.
    if (textKey(useDraft.getState()) !== key) return;
    useDraft.setState(({ pasted }) => ({
      pasted:
        pasted && shape(pasted.found) === shape(found)
          ? { ...pasted, key, found }
          : { key, ...reading(found) },
    }));
  };
  api.sourcePreview([], text, title).then(
    (list) => done(answer(null, list)),
    (e) => done(failed(null, errorMessage(e))),
  );
}

export interface Picked {
  /** Null for the pasted text. */
  file: string | null;
  source: FoundSource;
  edit: Edit;
}

/** The chosen sources: those of the files in their order, then those of the pasted text. */
export function picked(draft: Draft): Picked[] {
  const of = (file: string | null, entry: Reading): Picked[] =>
    (entry.found && !entry.found.error ? entry.found.sources : [])
      .filter((source) => entry.chosen.includes(source.at))
      .map((source) => ({ file, source, edit: entry.edits[source.at] ?? UNCHANGED }));
  return [
    ...draft.files.flatMap((f) => of(f.path, f)),
    ...(draft.text.trim() && draft.pasted ? of(null, draft.pasted) : []),
  ];
}

/** Something given has not been read yet. */
export const stillReading = (draft: Draft) =>
  draft.files.some((f) => !f.found) || (draft.text.trim() !== "" && draft.pasted?.key !== textKey(draft));

/** Up to this many words a source is read in one part, whatever its sections. */
const WHOLE_WORDS = 2_000;

/** Roughly how many parts of the chosen sections the model will read. */
export function partsOf(chosen: Picked[]): number {
  return chosen.reduce((sum, { source, edit }) => {
    const read = source.sections.filter((_, at) => !edit.skipped.includes(at));
    const words = read.reduce((n, s) => n + s.words, 0);
    return sum + (words <= WHOLE_WORDS ? Math.min(1, read.length) : read.reduce((n, s) => n + s.parts, 0));
  }, 0);
}

/** What the request says about one chosen source; `file` is where it was saved for pasted text. */
export function choiceOf({ source, edit }: Picked, file: string): SourceChoice {
  const title = edit.title?.trim();
  return {
    file,
    at: source.at,
    ...(title && title !== source.title && { title }),
    ...(edit.kind && { kind: edit.kind }),
    ...(edit.skipped.length > 0 && {
      sections: source.sections.map((_, at) => at).filter((at) => !edit.skipped.includes(at)),
    }),
  };
}
