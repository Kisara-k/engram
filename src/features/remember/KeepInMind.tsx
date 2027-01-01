// The switch on an idea's page that keeps the idea in mind.
import { useState } from "react";
import type { NoteDoc } from "../../core/api";
import { keepInMind } from "./keep";
import { toast } from "../../theme-kit/ui/toast";

/** As the core reads the property. */
const isKept = (doc: NoteDoc) =>
  doc.properties.some(
    (p) => p.key.toLowerCase() === "keep_in_mind" && String(p.value.value).toLowerCase() === "true",
  );

export function KeepInMind(props: { doc: NoteDoc }) {
  const [busy, setBusy] = useState(false);
  const kept = isKept(props.doc);
  const toggle = async () => {
    setBusy(true);
    if ((await keepInMind(props.doc.meta.path, !kept)) && !kept)
      toast("Home will ask you about this idea now and then, from tomorrow.", "success");
    setBusy(false);
  };
  return (
    <button
      type="button"
      className="btn ghost small"
      aria-pressed={kept}
      title={kept ? "Stop asking about this idea" : "Be asked about this idea now and then"}
      disabled={busy}
      onClick={() => void toggle()}
    >
      Keep in mind
    </button>
  );
}
