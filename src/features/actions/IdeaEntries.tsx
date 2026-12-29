// The action steps and evidence of one idea, on its page, and what a source gave to cite.
import { useEffect, useState } from "react";
import { api, type Entry, type EntryQuery } from "../../core/api";
import { useStore } from "../../core/store";
import { Section } from "../pages/sections";
import { EvidenceRow, StepRow } from "./EntryRows";

export function useEntries(query: EntryQuery): Entry[] | null {
  const revision = useStore((s) => s.revision);
  const [found, setFound] = useState<Entry[] | null>(null);
  const asked = JSON.stringify(query);
  useEffect(() => {
    let alive = true;
    api.entries(JSON.parse(asked) as EntryQuery).then(
      (list) => alive && setFound(list),
      () => alive && setFound([]),
    );
    return () => {
      alive = false;
    };
  }, [asked, revision]);
  return found;
}

export function IdeaEntries(props: { path: string }) {
  const { path } = props;
  const steps = useEntries({ idea: path });
  // Examples stay in the note's text; the rest of the evidence is drawn here.
  const evidence = useEntries({
    what: "evidence",
    idea: path,
    kinds: ["study", "figure", "quote", "reference", "experience"],
  });
  const [adding, setAdding] = useState("");
  const add = async () => {
    const text = adding.trim();
    if (!text) return;
    const { flushAll, fail } = useStore.getState();
    try {
      await flushAll();
      await api.stepAdd(path, text);
      setAdding("");
    } catch (e) {
      fail(e);
    }
  };
  return (
    <>
      <Section title="Action steps">
        {steps && steps.length > 0 && (
          <ul className="entry-list">
            {[...steps]
              .sort((a, b) => a.line - b.line)
              .map((entry) => (
                <StepRow key={entry.line} entry={entry} />
              ))}
          </ul>
        )}
        <input
          className="input entry-input page-action"
          aria-label="Add an action step"
          placeholder="Add a step of your own"
          value={adding}
          onChange={(e) => setAdding(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void add()}
        />
      </Section>
      {evidence && evidence.length > 0 && (
        <Section title="Evidence">
          <ul className="entry-list">
            {[...evidence]
              .sort((a, b) => a.line - b.line)
              .map((entry) => (
                <EvidenceRow key={entry.line} entry={entry} />
              ))}
          </ul>
        </Section>
      )}
    </>
  );
}

export function SourceReferences(props: { path: string }) {
  const cited = useEntries({ what: "evidence", source: props.path, kinds: ["reference"] });
  if (!cited || cited.length === 0) return null;
  return (
    <Section title="References it cites">
      <ul className="entry-list">
        {cited.map((entry) => (
          <EvidenceRow key={`${entry.path}:${entry.line}`} entry={entry} />
        ))}
      </ul>
    </Section>
  );
}
