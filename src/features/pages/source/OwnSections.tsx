// A note or journal entry as a source: the ideas found in it, and asking for them. It is read where
// it is and not changed.
import { Sparkles } from "lucide-react";
import { useState } from "react";
import { api, type PageContext } from "../../../core/api";
import { useStore } from "../../../core/store";
import { IdeaRow, Section } from "../sections";

const INSTRUCTION = "Extract the ideas and what I did or plan to do, and add them to my second brain.";

export function OwnSections(props: { path: string; page: PageContext | null }) {
  const [busy, setBusy] = useState(false);
  const ideas = props.page?.ideas ?? [];

  const extract = async () => {
    const { flushAll, go, fail } = useStore.getState();
    setBusy(true);
    try {
      await flushAll();
      await api.requestSubmit(INSTRUCTION, [], { note: props.path });
      await go({ at: "assistant" });
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  };

  return (
    <>
      {ideas.length > 0 && (
        <Section title="Ideas from this">
          {ideas.map((idea) => (
            <IdeaRow key={idea.path} idea={idea} />
          ))}
        </Section>
      )}
      <button
        type="button"
        className="quiet-button small page-action"
        disabled={busy}
        onClick={() => void extract()}
      >
        <Sparkles aria-hidden /> Extract ideas
      </button>
    </>
  );
}
