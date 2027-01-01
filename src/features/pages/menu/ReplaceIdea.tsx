// "Replaced by a newer idea" on an idea's page: pick the one that stands in its place.
import { Replace } from "lucide-react";
import { useState } from "react";
import { api } from "../../../core/api";
import { useOwnKinds } from "../../../core/kinds";
import { useStore } from "../../../core/store";
import { Dialog, IconButton } from "../../../design/ui";
import { Combobox } from "../../../theme-kit/ui/Combobox";
import { toast } from "../../../theme-kit/ui/toast";
import { undoing } from "../../history/undo";
import { written } from "../connect";

export function ReplaceIdea(props: { path: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <IconButton
        label="Replaced by a newer idea"
        icon={<Replace aria-hidden />}
        onClick={() => setOpen(true)}
      />
      {open && <Chooser path={props.path} onClose={() => setOpen(false)} />}
    </>
  );
}

function Chooser(props: { path: string; onClose: () => void }) {
  const notes = useStore((s) => s.listing.notes);
  const own = useOwnKinds();
  const [newer, setNewer] = useState("");
  const [busy, setBusy] = useState(false);
  const options = notes
    .filter((n) => n.path !== props.path && (n.kind === "idea" || own.some((k) => k.name === n.kind)))
    .map((n) => ({ value: n.path, label: n.name }))
    .sort((a, b) => a.label.localeCompare(b.label));

  const replace = async () => {
    setBusy(true);
    const id = await written(() => api.ideaSupersede(props.path, newer));
    setBusy(false);
    if (id === null) return;
    props.onClose();
    toast(`Replaced by "${options.find((o) => o.value === newer)?.label ?? newer}"`, "success", {
      undo: undoing(id),
    });
  };

  return (
    <Dialog
      title="Which idea replaces this one?"
      onClose={props.onClose}
      narrow
      foot={
        <>
          <button type="button" className="btn" onClick={props.onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="btn primary"
            disabled={busy || !newer}
            onClick={() => void replace()}
          >
            Replace
          </button>
        </>
      }
    >
      <p className="secondary">
        This idea is kept and says what replaced it. It is no longer suggested for new connections.
      </p>
      <Combobox
        aria-label="Newer idea"
        value={newer}
        onChange={setNewer}
        options={[{ value: "", label: "Choose an idea" }, ...options]}
      />
    </Dialog>
  );
}
