// What was found in one file or in the pasted text: the source it holds, or the conversations to
// choose from, each with its title, kind and sections.
import { LoaderCircle, TriangleAlert } from "lucide-react";
import { useState } from "react";
import type { FoundSource } from "../../core/api";
import { capitalised } from "../../core/kinds";
import { useStore } from "../../core/store";
import { Select } from "../../theme-kit/ui/Combobox";
import { SearchField } from "../../theme-kit/ui/SearchField";
import { CHOOSE_ALL_UP_TO, type Edit, type Reading, UNCHANGED } from "./draft";

/** Built-in types whose name alone says too little. */
const LABELS: Record<string, string> = { book: "Book or chapter", journal: "Journal entry" };
const typeLabel = (name: string) => LABELS[name] ?? capitalised(name);

const count = (n: number, one: string) => `${n.toLocaleString()} ${n === 1 ? one : `${one}s`}`;
const words = (source: FoundSource) => source.sections.reduce((sum, s) => sum + s.words, 0);

function holds(source: FoundSource) {
  return [
    count(words(source), "word"),
    source.sections.length > 1 && count(source.sections.length, "section"),
    source.pictures > 0 && count(source.pictures, "picture"),
  ]
    .filter(Boolean)
    .join(", ");
}

function Options(props: {
  source: FoundSource;
  edit: Edit;
  /** Pasted text has its title field already. */
  titled: boolean;
  onEdit: (edit: Edit) => void;
}) {
  const { source, edit, titled, onEdit } = props;
  const types = useStore((s) => s.info?.settings.source_types) ?? [];
  const { sections } = source;
  const skip = (skipped: number[]) => onEdit({ ...edit, skipped });
  return (
    <div className="source-options">
      <div className="source-fields">
        {titled && (
          <div className="field grow">
            <span>Title</span>
            <input
              className="input"
              aria-label="Title"
              value={edit.title ?? source.title}
              onChange={(e) => onEdit({ ...edit, title: e.target.value })}
            />
          </div>
        )}
        <div className="field source-kind">
          <span>Kind of source</span>
          <Select
            aria-label={`Kind of source: ${source.title}`}
            value={edit.kind}
            onChange={(kind) => onEdit({ ...edit, kind })}
            options={[
              { value: "", label: `Told from the source: ${typeLabel(source.kind)}` },
              ...types.map((t) => ({ value: t.name, label: typeLabel(t.name) })),
            ]}
          />
        </div>
      </div>
      {sections.length > 1 && (
        <details>
          <summary>
            Sections to read: {sections.length - edit.skipped.length} of {sections.length}
          </summary>
          <div className="line">
            <button type="button" className="btn ghost small" onClick={() => skip([])}>
              All
            </button>
            <button type="button" className="btn ghost small" onClick={() => skip(sections.map((_, i) => i))}>
              None
            </button>
          </div>
          <ul className="source-sections">
            {sections.map((section, at) => (
              <li key={at}>
                <label className="with-mark">
                  <input
                    type="checkbox"
                    checked={!edit.skipped.includes(at)}
                    onChange={(e) =>
                      skip(e.target.checked ? edit.skipped.filter((i) => i !== at) : [...edit.skipped, at])
                    }
                  />
                  <span>{section.title}</span>
                </label>
                <span className="count">{count(section.words, "word")}</span>
              </li>
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}

export function Found(props: {
  /** The file's name, or "Pasted text". */
  name: string;
  entry: Reading;
  titled: boolean;
  onChange: (patch: Partial<Reading>) => void;
}) {
  const { name, entry, titled, onChange } = props;
  const [filter, setFilter] = useState("");
  const [opened, setOpened] = useState<number | null>(null);
  const { found, chosen, edits } = entry;

  if (!found)
    return (
      <p className="secondary line" role="status">
        <LoaderCircle className="spin" aria-hidden /> Reading {name}
      </p>
    );
  if (found.error)
    return (
      <div className="notice danger" role="alert">
        <TriangleAlert aria-hidden />
        <p>
          {name} could not be read: {found.error}
        </p>
      </div>
    );

  const options = (source: FoundSource) => (
    <Options
      source={source}
      edit={edits[source.at] ?? UNCHANGED}
      titled={titled || found.sources.length > 1}
      onEdit={(edit) => onChange({ edits: { ...edits, [source.at]: edit } })}
    />
  );

  if (found.sources.length === 1) {
    const [source] = found.sources;
    return (
      <>
        <p className="secondary">
          {typeLabel(source.kind)}, {holds(source)}
        </p>
        {options(source)}
        {source.text && (
          <details>
            <summary>Text of the page</summary>
            <div className="page-text">{source.text}</div>
          </details>
        )}
      </>
    );
  }

  const wanted = filter.trim().toLowerCase();
  const shown = found.sources.filter((s) => s.title.toLowerCase().includes(wanted));
  const choose = (ats: number[], on: boolean) =>
    onChange({
      chosen: on ? [...new Set([...chosen, ...ats])] : chosen.filter((at) => !ats.includes(at)),
    });
  const ats = shown.map((s) => s.at);

  return (
    <>
      <div className="line">
        <span className="secondary grow" role="status">
          {count(found.sources.length, "conversation")}, {chosen.length} chosen
        </span>
        <button
          type="button"
          className="btn ghost small"
          aria-label={`Choose all: ${name}`}
          onClick={() => choose(ats, true)}
        >
          All
        </button>
        <button
          type="button"
          className="btn ghost small"
          aria-label={`Choose none: ${name}`}
          onClick={() => choose(ats, false)}
        >
          None
        </button>
      </div>
      {found.sources.length > CHOOSE_ALL_UP_TO && (
        <SearchField
          label={`Filter the conversations of ${name}`}
          placeholder="Filter by title"
          value={filter}
          onChange={setFilter}
        />
      )}
      <ul className="source-list" aria-label={`Conversations in ${name}`}>
        {shown.map((source) => {
          const on = chosen.includes(source.at);
          const open = on && opened === source.at;
          const title = edits[source.at]?.title?.trim() || source.title;
          return (
            <li key={source.at}>
              <div className="source-row">
                <label className="with-mark">
                  <input
                    type="checkbox"
                    checked={on}
                    onChange={(e) => choose([source.at], e.target.checked)}
                  />
                  <span>{title}</span>
                </label>
                <span className="count">{holds(source)}</span>
                {on && (
                  <button
                    type="button"
                    className="btn ghost small"
                    aria-expanded={open}
                    aria-label={`${open ? "Close" : "Edit"}: ${title}`}
                    onClick={() => setOpened(open ? null : source.at)}
                  >
                    {open ? "Done" : "Edit"}
                  </button>
                )}
              </div>
              {open && options(source)}
            </li>
          );
        })}
      </ul>
      {shown.length === 0 && <p className="hint">No conversation has that in its title.</p>}
    </>
  );
}
