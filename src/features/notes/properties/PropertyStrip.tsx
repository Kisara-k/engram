// Every frontmatter property of a note, one row each, changed in place.
import { Plus, TriangleAlert, X } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { api, type NoteDoc, type PropertyInfo, type PropType, type PropValue } from "../../../core/api";
import { IconButton, RevealGroup } from "../../../design/ui";
import { PropInput, TYPE_LABEL } from "./inputs";
import { trySetProperty } from "./set";
import "./properties.css";

const EMPTY: Record<PropType, PropValue> = {
  text: { type: "text", value: "" },
  number: { type: "text", value: "" },
  checkbox: { type: "checkbox", value: false },
  date: { type: "text", value: "" },
  datetime: { type: "text", value: "" },
  list: { type: "list", value: [] },
  tags: { type: "tags", value: [] },
};

function AddProperty(props: { path: string; taken: string[] }) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [type, setType] = useState<PropType>("text");
  const [known, setKnown] = useState<PropertyInfo[]>([]);
  const list = useId();

  useEffect(() => {
    if (open) void api.propertiesCatalogue().then(setKnown, () => setKnown([]));
  }, [open]);

  if (!open)
    return (
      <button type="button" className="quiet-button small reveal prop-add" onClick={() => setOpen(true)}>
        <Plus aria-hidden /> Add property
      </button>
    );

  const close = () => {
    setOpen(false);
    setName("");
    setType("text");
  };
  const add = async () => {
    const key = name.trim();
    if (!key) return close();
    if (props.taken.includes(key)) return;
    if (await trySetProperty(props.path, key, EMPTY[type])) close();
  };
  return (
    <form
      className="prop-new"
      onSubmit={(e) => {
        e.preventDefault();
        void add();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          close();
        }
      }}
    >
      <input
        className="input"
        aria-label="Property name"
        placeholder="Name"
        list={list}
        autoFocus
        value={name}
        onChange={(e) => {
          setName(e.target.value);
          const same = known.find((p) => p.key === e.target.value);
          if (same) setType(same.type);
        }}
      />
      <datalist id={list}>
        {known
          .filter((p) => !props.taken.includes(p.key))
          .map((p) => (
            <option key={p.key} value={p.key} />
          ))}
      </datalist>
      <select
        className="input"
        aria-label="Type"
        value={type}
        onChange={(e) => setType(e.target.value as PropType)}
      >
        {Object.entries(TYPE_LABEL).map(([value, label]) => (
          <option key={value} value={value}>
            {label}
          </option>
        ))}
      </select>
      <button
        type="submit"
        className="soft-button"
        disabled={!name.trim() || props.taken.includes(name.trim())}
      >
        Add
      </button>
    </form>
  );
}

export function PropertyStrip(props: { doc: NoteDoc }) {
  const { doc } = props;
  const path = doc.meta.path;
  if (doc.frontmatter_broken)
    return (
      <p className="prop-broken" role="status">
        <TriangleAlert aria-hidden />
        <span>
          The properties of this note are not valid YAML. Open Source to fix them; they are left as they are.
        </span>
      </p>
    );
  return (
    <RevealGroup className="prop-strip" role="group" aria-label="Properties">
      {doc.properties.map((p) => (
        <RevealGroup key={p.key} className="prop-row">
          <span className="prop-name ellipsis" title={p.key}>
            {p.key}
          </span>
          <span className="prop-value">
            {p.editable ? (
              <PropInput
                key={`${doc.hash}:${p.key}`}
                type={p.value.type}
                value={p.value}
                label={p.key}
                onCommit={(value) => void trySetProperty(path, p.key, value)}
              />
            ) : (
              <code className="prop-fixed" title="Edit this one in Source">
                {String(p.value.value)}
              </code>
            )}
          </span>
          {p.editable && (
            <IconButton
              tiny
              className="reveal"
              label={`Remove ${p.key}`}
              icon={<X aria-hidden />}
              onClick={() => void trySetProperty(path, p.key, null)}
            />
          )}
        </RevealGroup>
      ))}
      <AddProperty path={path} taken={doc.properties.map((p) => p.key)} />
    </RevealGroup>
  );
}
