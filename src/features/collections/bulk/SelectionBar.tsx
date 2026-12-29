// The bar under a collection while items are selected: how many, and what can be done with all of
// them at once.
import { X } from "lucide-react";
import { useCallback, useState } from "react";
import { useStore } from "../../../core/store";
import { IconButton, type MenuItem, MenuList, type MenuPlace } from "../../../design/ui";
import { ConflictDialog } from "../../history/ConflictDialog";
import type { Selection } from "../selection";
import { holdsIdeas } from "../state";
import type { Field } from "../Toolbar";
import { BoardDialog, ConnectDialog, PropertyDialog, TopicDialog, type TopicTask } from "./dialogs";
import type { RunBulk, useBulk } from "./useBulk";

type Asking = { what: "topic"; task: TopicTask } | { what: "property" | "connect" | "board" };

/** A text button that opens a menu above itself. */
function MenuButton(props: { label: string; items: MenuItem[]; disabled: boolean }) {
  const [at, setAt] = useState<MenuPlace | null>(null);
  const close = useCallback(() => setAt(null), []);
  return (
    <>
      <button
        type="button"
        className="btn ghost"
        disabled={props.disabled}
        aria-haspopup="menu"
        aria-expanded={at !== null}
        onClick={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          e.currentTarget.focus();
          setAt(at ? null : { x: box.left, y: box.bottom, above: box.top });
        }}
      >
        {props.label}
      </button>
      {at && <MenuList label={props.label} items={props.items} at={at} onClose={close} />}
    </>
  );
}

/** Not changed this way: they have their own button, or mean something only for one item. */
const OWN = new Set(["tags", "tag", "importance", "source", "superseded_by"]);

export function SelectionBar(props: {
  selection: Selection;
  kind: string | null;
  /** The topic whose page this is. */
  topic: string | null;
  fields: Field[];
  /** The property names that are not the app's own columns. */
  properties: ReadonlySet<string>;
  run: RunBulk;
  /** A change is being written; the next one waits for it. */
  busy: boolean;
}) {
  const { selection, kind, run, busy } = props;
  const [asking, setAsking] = useState<Asking | null>(null);
  const close = useCallback(() => setAsking(null), []);
  const paths = [...selection.chosen];
  const fields = props.fields.filter((f) => props.properties.has(f.id) && !OWN.has(f.id.toLowerCase()));
  const tagged = useStore((s) => {
    if (paths.length === 0) return false;
    return s.listing.notes.some((n) => n.tags.length > 0 && selection.chosen.has(n.path));
  });
  const now = (work: Promise<void>) => void work.catch(useStore.getState().fail);
  const importance = (label: string, value: string | null): MenuItem => ({
    label,
    onSelect: () =>
      now(
        run(
          paths,
          { do: "property", key: "importance", value: value ? { type: "text", value } : null },
          (items) =>
            value ? `Importance is now ${label} for ${items}.` : `Removed importance from ${items}.`,
        ),
      ),
  });
  const topic = (label: string, task: TopicTask): MenuItem => ({
    label,
    disabled: task !== "add" && !tagged,
    onSelect: () => setAsking({ what: "topic", task }),
  });
  const dialog = { paths, run, onClose: close };
  if (paths.length === 0) return null;
  return (
    <>
      <div className="selection-bar" role="toolbar" aria-label="Selected items">
        <span role="status">{busy ? "Changing the selected items" : `${paths.length} selected`}</span>
        <span className="grow" />
        {kind !== "board" && (
          <>
            <MenuButton
              label="Topic"
              disabled={busy}
              items={[
                topic("Add a topic", "add"),
                topic("Move to another topic", "move"),
                topic("Remove a topic", "remove"),
              ]}
            />
            {holdsIdeas(kind) && (
              <MenuButton
                label="Importance"
                disabled={busy}
                items={[importance("High", "high"), importance("Low", "low"), importance("Not set", null)]}
              />
            )}
            {fields.length > 0 && (
              <button
                type="button"
                className="btn ghost"
                disabled={busy}
                onClick={() => setAsking({ what: "property" })}
              >
                Property
              </button>
            )}
            <button
              type="button"
              className="btn ghost"
              disabled={busy}
              onClick={() => setAsking({ what: "connect" })}
            >
              Connect to
            </button>
            <button
              type="button"
              className="btn ghost"
              disabled={busy}
              onClick={() => setAsking({ what: "board" })}
            >
              Put on a board
            </button>
          </>
        )}
        <button
          type="button"
          className="btn ghost"
          disabled={busy}
          onClick={() => now(run(paths, { do: "trash" }, (items) => `Moved ${items} to the trash.`))}
        >
          Move to trash
        </button>
        <IconButton label="Clear the selection" icon={<X aria-hidden />} onClick={selection.clear} />
      </div>
      {asking?.what === "topic" && <TopicDialog {...dialog} task={asking.task} topic={props.topic} />}
      {asking?.what === "property" && <PropertyDialog {...dialog} fields={fields} />}
      {asking?.what === "connect" && <ConnectDialog {...dialog} />}
      {asking?.what === "board" && <BoardDialog {...dialog} />}
    </>
  );
}

/** An undo that met a later edit asks which text to keep, also once nothing is selected. */
export function BulkConflict({ undo }: { undo: ReturnType<typeof useBulk>["undo"] }) {
  if (!undo.conflict) return null;
  return (
    <ConflictDialog conflict={undo.conflict} onKeep={(keep) => void undo.keep(keep)} onClose={undo.close} />
  );
}
