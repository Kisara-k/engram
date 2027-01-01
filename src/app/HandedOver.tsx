// Files that "Send to" in Explorer handed over, and Add a source asked for from the tray: puts them
// into Add a source. Adding them stays the owner's step.
import { useEffect } from "react";
import { api, events, subscribe } from "../core/api";
import { useStore } from "../core/store";
import { addFiles } from "../features/ingest/draft";
import { toast } from "../theme-kit/ui/toast";

async function take() {
  const { fail, go } = useStore.getState();
  try {
    const handed = await api.sourceHanded();
    if (!handed) return;
    addFiles(handed.files);
    if (handed.left_out > 0)
      toast(
        `${handed.left_out === 1 ? "1 item was" : `${handed.left_out} items were`} left out. Only files can be added.`,
        "info",
      );
    await go({ at: "add_source" });
  } catch (e) {
    fail(e);
  }
}

export function HandedOver() {
  useEffect(() => {
    // Whatever came before this was there to hear it.
    void take();
    return subscribe(events.sourceHanded(() => void take()));
  }, []);
  return null;
}
