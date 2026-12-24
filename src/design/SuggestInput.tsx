// A text field that offers known words and still takes any other. The kit has no such field: its
// Combobox only takes what is in its list.
import { type ComponentProps, type CSSProperties, useEffect, useId, useRef, useState } from "react";

const SHOWN = 50;

export function SuggestInput({
  value,
  onChange,
  suggestions,
  className,
  onKeyDown,
  onBlur,
  ...input
}: Omit<ComponentProps<"input">, "value" | "onChange" | "list"> & {
  value: string;
  onChange: (value: string) => void;
  suggestions: string[];
}) {
  const id = useId().replace(/[^\w-]/g, "");
  const anchor = `--suggest-${id}`;
  const list = useRef<HTMLDivElement>(null);
  const [asked, setAsked] = useState(false);
  const [active, setActive] = useState(-1);
  const typed = value.trim().toLowerCase();
  const found = suggestions
    .filter((s) => s.toLowerCase().includes(typed) && s.toLowerCase() !== typed)
    .slice(0, SHOWN);
  const open = asked && found.length > 0;

  useEffect(() => {
    if (open) list.current?.showPopover?.();
    else list.current?.hidePopover?.();
  }, [open]);
  useEffect(() => {
    list.current?.querySelector("[data-active]")?.scrollIntoView?.({ block: "nearest" });
  }, [active]);

  const close = () => {
    setAsked(false);
    setActive(-1);
  };
  const choose = (word: string) => {
    onChange(word);
    close();
  };
  return (
    <span
      className={["combobox suggest", className].filter(Boolean).join(" ")}
      style={{ anchorName: anchor } as CSSProperties}
    >
      <input
        {...input}
        type="text"
        className="input"
        autoComplete="off"
        spellCheck={false}
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={open}
        aria-controls={id}
        aria-activedescendant={open && active >= 0 ? `${id}-${active}` : undefined}
        value={value}
        onChange={(e) => {
          onChange(e.target.value);
          setAsked(true);
          setActive(-1);
        }}
        onBlur={(e) => {
          close();
          onBlur?.(e);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown" || e.key === "ArrowUp") {
            e.preventDefault();
            setAsked(true);
            const step = e.key === "ArrowDown" ? 1 : -1;
            if (found.length > 0) setActive((active + step + found.length) % found.length);
          } else if (open && active >= 0 && e.key === "Enter") {
            e.preventDefault();
            choose(found[active]);
          } else if (open && e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            close();
          } else onKeyDown?.(e);
        }}
      />
      <div
        ref={list}
        id={id}
        popover="manual"
        role="listbox"
        className="popover menu combobox-list"
        style={{ positionAnchor: anchor } as CSSProperties}
        // Focus stays in the field.
        onMouseDown={(e) => e.preventDefault()}
      >
        {open &&
          found.map((word, i) => (
            <div
              key={word}
              id={`${id}-${i}`}
              role="option"
              className="menu-item"
              aria-selected={i === active}
              data-active={i === active ? "" : undefined}
              onMouseMove={() => i !== active && setActive(i)}
              onClick={(e) => {
                e.preventDefault();
                choose(word);
              }}
            >
              <span>{word}</span>
            </div>
          ))}
      </div>
    </span>
  );
}
