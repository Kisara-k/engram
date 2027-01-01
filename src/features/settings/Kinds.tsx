// The owner's lists: the kinds of notes and the types of source, each with what Engram looks for.
import { Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { api, type KindDef, type Settings, type SourceType } from "../../core/api";
import { capitalised, pluralOf, REMOVABLE } from "../../core/kinds";
import { useStore } from "../../core/store";
import { IconButton } from "../../design/ui";
import { toast } from "../../theme-kit/ui/toast";
import { undoWith } from "../history/undo";

/** What Engram already does with a built-in entry. */
const KIND_NOTES: Record<string, string> = {
  question: "A question with its answer.",
  journal: "One entry a day.",
};
const TYPE_NOTES: Record<string, string> = {
  conversation: "Read turn by turn: what you said is told apart from what was suggested.",
  journal: "Read as your own writing.",
  note: "Read as your own writing.",
};

async function save(patch: Partial<Pick<Settings, "kinds" | "source_types">>): Promise<boolean> {
  try {
    useStore.getState().setInfo(await api.settingsSet(patch));
    return true;
  } catch (e) {
    useStore.getState().fail(e);
    return false;
  }
}

function Entry(props: {
  name: string;
  /** Said instead of, or before, the owner's words. */
  note?: string;
  about: string;
  /** Absent when the owner's words would have no use. */
  onAbout?: (about: string) => void;
  /** Absent for an entry that stays. */
  onRemove?: () => void;
}) {
  const { name, about, onAbout, onRemove } = props;
  const [draft, setDraft] = useState(about);
  return (
    <li className="kept-entry">
      <div className="line">
        <span className="grow kept-name">{capitalised(name)}</span>
        {onRemove && (
          <IconButton tiny label={`Remove ${name}`} icon={<Trash2 aria-hidden />} onClick={onRemove} />
        )}
      </div>
      {props.note && <p className="hint">{props.note}</p>}
      {onAbout && (
        <textarea
          className="input kept-about"
          rows={1}
          aria-label={`What to look for: ${name}`}
          placeholder={props.note ? "Anything to add" : "What to look for, in your own words"}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={() => draft.trim() !== about && onAbout(draft)}
        />
      )}
    </li>
  );
}

function List(props: {
  title: string;
  hint: string;
  label: string;
  onAdd: (name: string) => Promise<boolean>;
  children: ReactNode;
}) {
  const [name, setName] = useState("");
  return (
    <div className="settings-group">
      <h3>{props.title}</h3>
      <p className="hint">{props.hint}</p>
      <ul className="kept-list">{props.children}</ul>
      <form
        className="line"
        onSubmit={(e) => {
          e.preventDefault();
          void props.onAdd(name.trim()).then((added) => added && setName(""));
        }}
      >
        <input
          className="input kept-new"
          aria-label={props.label}
          placeholder={props.label}
          value={name}
          maxLength={40}
          onChange={(e) => setName(e.target.value)}
        />
        <button type="submit" className="btn small" disabled={!name.trim()}>
          Add
        </button>
      </form>
    </div>
  );
}

const without = <T extends { name: string }>(list: T[], name: string) => list.filter((e) => e.name !== name);
/** Takes an entry out. Undo puts that one back in its place and leaves the rest of the list as it is then. */
async function removeFrom(list: "kinds" | "source_types", name: string) {
  const now = (): (KindDef | SourceType)[] => useStore.getState().info!.settings[list];
  const at = now().findIndex((e) => e.name === name);
  const entry = now()[at];
  if (!(await save({ [list]: without(now(), name) }))) return;
  toast(`"${capitalised(name)}" removed`, "success", {
    undo: undoWith(async () => {
      const rest = now();
      if (rest.some((e) => e.name === name)) return true;
      return save({ [list]: [...rest.slice(0, at), entry, ...rest.slice(at)] });
    }),
  });
}
const worded = <T extends { name: string; about: string }>(list: T[], name: string, about: string) =>
  list.map((e) => (e.name === name ? { ...e, about } : e));

export function Kinds() {
  const kinds: KindDef[] = useStore((s) => s.info!.settings.kinds);
  const types: SourceType[] = useStore((s) => s.info!.settings.source_types);
  return (
    <>
      <List
        title="Kinds of notes"
        hint="Source, idea, concept, note and board are always there. Engram looks for the kinds you add whenever it reads a source. Removing a kind keeps its notes: they become plain notes."
        label="New kind, such as recipe"
        onAdd={(name) =>
          save({ kinds: [...kinds, { name, plural: pluralOf(name.toLowerCase()), about: "" }] })
        }
      >
        {kinds.map((k) => (
          <Entry
            key={k.name}
            name={k.name}
            note={KIND_NOTES[k.name]}
            about={k.about}
            onAbout={
              REMOVABLE.includes(k.name)
                ? undefined
                : (about) => void save({ kinds: worded(kinds, k.name, about) })
            }
            onRemove={() => void removeFrom("kinds", k.name)}
          />
        ))}
      </List>
      <List
        title="Types of source"
        hint="How each type is read. A source that fits no other type is an article."
        label="New type, such as podcast"
        onAdd={(name) => save({ source_types: [...types, { name, about: "" }] })}
      >
        {types.map((t) => (
          <Entry
            key={t.name}
            name={t.name}
            note={TYPE_NOTES[t.name]}
            about={t.about}
            onAbout={(about) => void save({ source_types: worded(types, t.name, about) })}
            onRemove={t.name === "article" ? undefined : () => void removeFrom("source_types", t.name)}
          />
        ))}
      </List>
    </>
  );
}
