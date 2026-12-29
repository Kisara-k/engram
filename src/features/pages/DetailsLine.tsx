// The few properties that mean something for the kind, in one wrapping line under the title; all
// of them fold out under "Details".
import { openUrl } from "@tauri-apps/plugin-opener";
import { useOwnKinds } from "../../core/kinds";
import { type ReactNode, useState } from "react";
import type { NoteDoc, PageContext, PropType, PropValue } from "../../core/api";
import { useStore } from "../../core/store";
import { optionsOf } from "../../design/options";
import { Chip, Pill } from "../../design/ui";
import { Select } from "../../theme-kit/ui/Combobox";
import { PropInput } from "../notes/properties/inputs";
import { PropertyStrip } from "../notes/properties/PropertyStrip";
import { trySetProperty } from "../notes/properties/set";
import { KeepInMind } from "../remember/KeepInMind";

const value = (doc: NoteDoc, key: string): PropValue | null =>
  doc.properties.find((p) => p.key === key)?.value ?? null;

const written = (v: PropValue | null) => {
  if (v === null || v.value === "" || (Array.isArray(v.value) && v.value.length === 0)) return null;
  if (v.type === "date") {
    const [y, m, d] = v.value.split("-").map(Number);
    return new Date(y, m - 1, d).toLocaleDateString(undefined, { dateStyle: "medium" });
  }
  if (v.type === "checkbox") return v.value ? "Yes" : "No";
  return Array.isArray(v.value) ? v.value.join(", ") : String(v.value);
};

/** A value shown as words until it is clicked, then as the input of its type. */
function Detail(props: { doc: NoteDoc; name: string; label: string; type: PropType }) {
  const { doc, name, label, type } = props;
  const [editing, setEditing] = useState(false);
  const stored = value(doc, name);
  const shown = written(stored);
  return (
    <span className="detail">
      <span className="detail-name">{label}</span>
      {editing ? (
        <span className="detail-input">
          <PropInput
            type={stored && stored.type !== "text" ? stored.type : type}
            value={stored}
            label={label}
            autoFocus
            onDone={() => setEditing(false)}
            onCommit={(next) => void trySetProperty(doc.meta.path, name, next)}
          />
        </span>
      ) : (
        <button type="button" className="detail-value" onClick={() => setEditing(true)}>
          {shown ?? <span className="detail-empty">Empty</span>}
        </button>
      )}
    </span>
  );
}

const IMPORTANCE = [{ value: "", label: "Not set" }, ...optionsOf({ high: "High", low: "Low" })];

function Importance(props: { doc: NoteDoc }) {
  const stored = value(props.doc, "importance");
  const now = stored && typeof stored.value === "string" ? stored.value.toLowerCase() : "";
  return (
    <span className="detail">
      <span className="detail-name">Importance</span>
      <Select
        className="quiet"
        aria-label="Importance"
        value={now}
        onChange={(chosen) =>
          void trySetProperty(
            props.doc.meta.path,
            "importance",
            chosen ? { type: "text", value: chosen } : null,
          )
        }
        options={IMPORTANCE}
      />
    </span>
  );
}

/** The web pages a source was read from; each opens in the browser. */
function WebPages(props: { doc: NoteDoc }) {
  const stored = value(props.doc, "url")?.value;
  const pages = (Array.isArray(stored) ? stored : [stored]).flatMap((given) => {
    const url = typeof given === "string" && URL.canParse(given) ? new URL(given) : null;
    return url && /^https?:$/.test(url.protocol) ? [url] : [];
  });
  if (pages.length === 0) return null;
  return (
    <span className="detail">
      <span className="detail-name">{pages.length > 1 ? "Web pages" : "Web page"}</span>
      {pages.map((url) => (
        <button
          key={url.href}
          type="button"
          className="detail-value"
          title={url.href}
          onClick={() => void openUrl(url.href).catch(useStore.getState().fail)}
        >
          {url.hostname}
        </button>
      ))}
    </span>
  );
}

export function DetailsLine(props: { doc: NoteDoc; page: PageContext | null }) {
  const { doc, page } = props;
  const [open, setOpen] = useState(false);
  const { open: openItem, go } = useStore.getState();
  const own = useOwnKinds();
  const kind = doc.meta.kind;

  const parts: ReactNode[] = [];
  const detail = (name: string, label: string, type: PropType) => (
    <Detail key={name} doc={doc} name={name} label={label} type={type} />
  );
  if (kind === "source") {
    // What a source does not say is left to Details, so that the line never opens on "Empty".
    if (written(value(doc, "author"))) parts.push(detail("author", "Author", "text"));
    if (written(value(doc, "kind"))) parts.push(detail("kind", "Kind", "text"));
    if (written(value(doc, "url"))) parts.push(<WebPages key="url" doc={doc} />);
    parts.push(detail("created", "Added", "date"));
  }
  if (kind === "idea" || own.some((k) => k.name === kind)) {
    if (page && page.sources.length > 0)
      parts.push(
        <span key="source" className="detail detail-sources">
          <span className="detail-name">{page.sources.length > 1 ? "Sources" : "Source"}</span>
          {page.sources.map((source) => (
            <span key={source.path} className="detail-source">
              <Chip kind="source" onClick={() => void openItem(source.path)}>
                {source.name}
              </Chip>
              {source.passages.map(
                (p, i) =>
                  p.path && (
                    <button
                      key={`${p.path}${p.anchor}`}
                      type="button"
                      className="btn ghost small passage"
                      title={`Read the passage in ${source.name}`}
                      onClick={() => void openItem(p.path!, { anchor: p.anchor })}
                    >
                      {p.label && p.label !== "passage"
                        ? p.label
                        : source.passages.length > 1
                          ? `passage ${i + 1}`
                          : "passage"}
                    </button>
                  ),
              )}
            </span>
          ))}
        </span>,
      );
    parts.push(<Importance key="importance" doc={doc} />, detail("created", "Date", "date"));
    parts.push(<KeepInMind key="keep" doc={doc} />);
  }
  if (kind === "question")
    parts.push(detail("answered", "Answered", "checkbox"), detail("created", "Asked", "date"));
  if (kind === "concept") parts.push(detail("created", "Date", "date"));
  const topics = doc.meta.tags.filter((t) => t !== "source");
  if (topics.length > 0)
    parts.push(
      <span key="topics" className="detail">
        {topics.map((tag) => (
          <Pill key={tag} size="note" onClick={() => void go({ at: "topic", topic: tag })}>
            #{tag}
          </Pill>
        ))}
      </span>,
    );
  // "Details" keeps to the last value, so that it never stands on a line of its own.
  const last = parts.pop();

  return (
    <div className="details">
      <div className="details-line">
        {parts}
        <span className="details-tail">
          {last}
          <button
            type="button"
            className="btn ghost small details-toggle"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            Details
          </button>
        </span>
      </div>
      {open && (
        <div className="details-more">
          <PropertyStrip doc={doc} />
          <p className="details-place">In {doc.meta.folder || "the top of your second brain"}</p>
        </div>
      )}
    </div>
  );
}
