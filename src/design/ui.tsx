// Small shared pieces: dialog, prompt, type dot, highlighted excerpt, empty state.
import { X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { kindColor, KIND_LABEL } from "../core/store";
import { splitMarks } from "../core/text";

export function KindDot(props: { kind: string }) {
  return (
    <span
      className="dot"
      style={{ background: kindColor(props.kind) }}
      title={KIND_LABEL[props.kind] ?? props.kind}
      aria-hidden
    />
  );
}

export function Highlight(props: { snippet: string }) {
  return (
    <>
      {splitMarks(props.snippet).map((part, i) => (part.hit ? <mark key={i}>{part.text}</mark> : part.text))}
    </>
  );
}

export function Empty(props: { icon: ReactNode; title: string; children?: ReactNode }) {
  return (
    <div className="empty">
      <div className="empty-icon">{props.icon}</div>
      <h2>{props.title}</h2>
      {props.children}
    </div>
  );
}

/** A modal dialog: Escape and the scrim close it, focus moves in and returns to the opener. */
export function Dialog(props: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  foot?: ReactNode;
  narrow?: boolean;
}) {
  const box = useRef<HTMLDivElement>(null);
  const { onClose } = props;
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    const first = box.current?.querySelector<HTMLElement>(
      "[data-autofocus], input, textarea, select, button.primary-button",
    );
    first?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
      if (e.key === "Tab" && box.current) {
        const items = [
          ...box.current.querySelectorAll<HTMLElement>("button, input, textarea, select, a[href]"),
        ].filter((el) => !el.hasAttribute("disabled"));
        if (items.length === 0) return;
        const [head, tail] = [items[0], items[items.length - 1]];
        if (e.shiftKey && document.activeElement === head) {
          e.preventDefault();
          tail.focus();
        } else if (!e.shiftKey && document.activeElement === tail) {
          e.preventDefault();
          head.focus();
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      opener?.focus?.();
    };
  }, [onClose]);
  return (
    <div className="scrim center" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div
        ref={box}
        className={`dialog glass ${props.narrow ? "narrow" : ""}`}
        role="dialog"
        aria-modal="true"
        aria-label={props.title}
      >
        <div className="dialog-head">
          <h2>{props.title}</h2>
          <button type="button" className="icon-button" aria-label="Close" onClick={onClose}>
            <X aria-hidden />
          </button>
        </div>
        <div className="dialog-body">{props.children}</div>
        {props.foot && <div className="dialog-foot">{props.foot}</div>}
      </div>
    </div>
  );
}

/** Asks for one line of text. */
export function PromptDialog(props: {
  title: string;
  label: string;
  initial?: string;
  action: string;
  hint?: string;
  onSubmit: (value: string) => void | Promise<void>;
  onClose: () => void;
}) {
  const [value, setValue] = useState(props.initial ?? "");
  const submit = async () => {
    if (!value.trim()) return;
    await props.onSubmit(value.trim());
    props.onClose();
  };
  return (
    <Dialog
      title={props.title}
      onClose={props.onClose}
      narrow
      foot={
        <>
          <button type="button" className="quiet-button" onClick={props.onClose}>
            Cancel
          </button>
          <button type="button" className="primary-button" disabled={!value.trim()} onClick={submit}>
            {props.action}
          </button>
        </>
      }
    >
      <label className="field">
        {props.label}
        <input
          value={value}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void submit()}
          onFocus={(e) => e.target.select()}
          spellCheck={false}
        />
        {props.hint && <span className="hint">{props.hint}</span>}
      </label>
    </Dialog>
  );
}

export function ConfirmDialog(props: {
  title: string;
  children: ReactNode;
  action: string;
  onConfirm: () => void | Promise<void>;
  onClose: () => void;
}) {
  return (
    <Dialog
      title={props.title}
      onClose={props.onClose}
      narrow
      foot={
        <>
          <button type="button" className="quiet-button" onClick={props.onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="primary-button"
            data-autofocus
            onClick={async () => {
              await props.onConfirm();
              props.onClose();
            }}
          >
            {props.action}
          </button>
        </>
      }
    >
      <p className="muted">{props.children}</p>
    </Dialog>
  );
}
