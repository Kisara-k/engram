// "In my words" of an idea: shown when the note has it, a quiet offer when not.
import { PenLine } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../core/api";
import { useStore } from "../../core/store";
import { Markdown } from "../../design/Markdown";
import { MarkdownInput } from "../notes/editor";
import { Section } from "./sections";
import { OWN_WORDS, ownWords, withOwnWords } from "./words";

export function OwnWords(props: { path: string; content: string }) {
  const { path } = props;
  const stored = ownWords(props.content);
  const [draft, setDraft] = useState<string | null>(null);
  const editing = draft !== null;
  // What is typed and not written yet, for the saves that come from outside.
  const typed = useRef<string | null>(null);

  const save = useCallback(async () => {
    const words = typed.current;
    if (words === null) return;
    typed.current = null;
    const { flushPath, saved, refresh } = useStore.getState();
    try {
      await flushPath(path);
      const doc = await api.read(path);
      if (words.trim() !== (ownWords(doc.content) ?? "")) {
        const written = await api.save(path, withOwnWords(doc.content, words), doc.hash);
        saved(path, written.content, written.hash, Symbol("own words"));
        void refresh();
      }
    } catch (e) {
      typed.current ??= words;
      throw e;
    }
  }, [path]);

  // Leaving the page writes what was typed, as the text above does.
  useEffect(() => {
    if (!editing) return;
    return useStore.getState().register({ id: Symbol("own words"), path, flush: save });
  }, [editing, path, save]);

  const edit = () => {
    typed.current = stored ?? "";
    setDraft(stored ?? "");
  };
  const done = async () => {
    try {
      await save();
      setDraft(null);
    } catch (e) {
      useStore.getState().fail(e);
    }
  };

  if (!editing && !stored)
    return (
      <button type="button" className="btn ghost small page-action own-words-add" onClick={edit}>
        <PenLine aria-hidden /> Say it in your own words
      </button>
    );
  return (
    <Section title={OWN_WORDS}>
      {editing ? (
        <div className="own-words-edit">
          <div className="input-box">
            <MarkdownInput
              label={OWN_WORDS}
              placeholder="How would you say it?"
              value={draft}
              submitOnEnter={false}
              autoFocus
              onChange={(text) => {
                typed.current = text;
                setDraft(text);
              }}
              onSubmit={() => void done()}
            />
          </div>
          <div className="row">
            <button type="button" className="btn small" onClick={() => void done()}>
              Save
            </button>
            <button
              type="button"
              className="btn ghost small"
              onClick={() => {
                typed.current = null;
                setDraft(null);
              }}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : (
        <>
          <Markdown text={stored ?? ""} from={path} />
          <button type="button" className="btn ghost small page-action" onClick={edit}>
            Change
          </button>
        </>
      )}
    </Section>
  );
}
