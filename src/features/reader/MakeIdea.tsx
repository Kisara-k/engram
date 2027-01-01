// An idea made of a passage by hand: its claim, the reader's own words and a topic. Needs no model;
// one can suggest the title.
import { Sparkles } from "lucide-react";
import { useId, useState } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { SuggestInput } from "../../design/SuggestInput";
import { Dialog } from "../../design/ui";
import { toast } from "../../theme-kit/ui/toast";

export function MakeIdea(props: { path: string; block: string; quote: string; onClose: () => void }) {
  const { path, block, quote, onClose } = props;
  const tags = useStore((s) => s.listing.tags);
  const ready = useStore((s) => s.info?.ai_ready ?? false);
  const [title, setTitle] = useState("");
  const [words, setWords] = useState("");
  const [topic, setTopic] = useState("");
  const [busy, setBusy] = useState<"title" | "saving" | null>(null);
  const form = useId();
  const { fail, open, flushAll } = useStore.getState();

  const suggest = async () => {
    setBusy("title");
    try {
      setTitle(await api.ideaTitle(quote, words));
    } catch (e) {
      fail(e);
    }
    setBusy(null);
  };
  const submit = async () => {
    if (!title.trim() || busy) return;
    setBusy("saving");
    try {
      await flushAll();
      const made = await api.ideaFromPassage(path, { title: title.trim(), words, topic, quote, block });
      toast("The idea is saved.", "success", { action: { label: "Open", run: () => void open(made) } });
      onClose();
    } catch (e) {
      fail(e);
      setBusy(null);
    }
  };

  return (
    <Dialog
      title="Make an idea"
      onClose={onClose}
      foot={
        <>
          <button type="button" className="btn ghost" onClick={onClose}>
            Cancel
          </button>
          <button
            type="submit"
            form={form}
            className="btn primary"
            disabled={!title.trim() || busy === "saving"}
          >
            Save the idea
          </button>
        </>
      }
    >
      <form
        id={form}
        className="make-idea"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <blockquote className="make-idea-quote">{quote}</blockquote>
        <label className="field">
          What it says, as a claim
          <input className="input" value={title} data-autofocus onChange={(e) => setTitle(e.target.value)} />
        </label>
        {ready && (
          <button
            type="button"
            className="btn ghost small make-idea-suggest"
            disabled={busy !== null}
            onClick={() => void suggest()}
          >
            <Sparkles aria-hidden /> {busy === "title" ? "Thinking" : "Suggest a title"}
          </button>
        )}
        <label className="field">
          In your own words
          <textarea className="input" rows={4} value={words} onChange={(e) => setWords(e.target.value)} />
        </label>
        <label className="field">
          Topic
          <SuggestInput
            aria-label="Topic"
            value={topic}
            onChange={setTopic}
            suggestions={tags.map((t) => t.tag).filter((t) => t !== "source")}
          />
        </label>
      </form>
    </Dialog>
  );
}
