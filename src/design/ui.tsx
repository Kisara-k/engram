// Shared pieces of docs/DESIGN.md "Components": marks (dot, pill, chips, strength), buttons that
// appear when wanted, menus, side panels, dialogs and the states of a view.
import { AlertCircle, Check, MoreHorizontal, X } from "lucide-react";
import {
  type ComponentProps,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { errorKind, errorMessage } from "../core/api/app";
import { kindColor, KIND_LABEL } from "../core/store";
import { splitMarks } from "../core/text";

/** The seven kinds of the second brain. */
export type Kind = "source" | "idea" | "concept" | "question" | "journal" | "note" | "board";

const KINDS: Record<Kind, { label: string; color: string }> = {
  source: { label: "Source", color: "var(--app-kind-source)" },
  idea: { label: "Idea", color: "var(--app-kind-idea)" },
  concept: { label: "Concept", color: "var(--app-kind-concept)" },
  question: { label: "Question", color: "var(--app-kind-question)" },
  journal: { label: "Journal", color: "var(--app-kind-journal)" },
  note: { label: "Note", color: "var(--app-kind-note)" },
  board: { label: "Board", color: "var(--app-kind-board)" },
};
const isKind = (kind: string): kind is Kind => kind in KINDS;

export function KindDot(props: { kind: string }) {
  const known = isKind(props.kind) ? KINDS[props.kind] : null;
  return (
    <span
      className="dot"
      style={{ background: known?.color ?? kindColor(props.kind) }}
      title={known?.label ?? KIND_LABEL[props.kind] ?? props.kind}
      aria-hidden
    />
  );
}

export interface MarkProps {
  children: ReactNode;
  /** Makes the mark a button. */
  onClick?: () => void;
  /** Adds a remove button, shown on hover or focus. */
  onRemove?: () => void;
  /** The remove button's name; "Remove <text>" when the content is text. */
  removeLabel?: string;
  /** For a mark that switches something on and off. */
  selected?: boolean;
  disabled?: boolean;
  title?: string;
}

function Mark({ base, ...props }: MarkProps & { base: string }) {
  const { children, onClick, onRemove, selected, disabled, title } = props;
  const label = (className: string) =>
    onClick ? (
      <button
        type="button"
        className={className}
        onClick={onClick}
        aria-pressed={selected}
        disabled={disabled}
        title={title}
      >
        {children}
      </button>
    ) : (
      <span className={className} title={title}>
        {children}
      </span>
    );
  if (!onRemove) return label(base === "chip" && !onClick ? "badge" : base);
  const name =
    props.removeLabel ?? `Remove ${typeof children === "string" ? children : (title ?? "this item")}`;
  return (
    <span className={`${base} removable reveal-group${selected ? " selected" : ""}`}>
      {label("mark-label")}
      <button
        type="button"
        className="mark-remove reveal"
        aria-label={name}
        title={name}
        onClick={onRemove}
        disabled={disabled}
      >
        <X aria-hidden />
      </button>
    </span>
  );
}

/** A tag or an alias. `size="note"` is the one inside note text and its property strip. */
export function Pill(props: MarkProps & { size?: "ui" | "note" }) {
  const { size, ...mark } = props;
  return <Mark {...mark} base={size === "note" ? "pill note" : "pill"} />;
}

/** A quiet reference to a note, a type or a condition, with the kind's dot when it has one. */
export function Chip(props: MarkProps & { kind?: Kind | "missing" }) {
  const { kind, children, ...mark } = props;
  return (
    <Mark
      {...mark}
      base="chip"
      removeLabel={mark.removeLabel ?? (typeof children === "string" ? `Remove ${children}` : undefined)}
    >
      {kind && <KindDot kind={kind} />}
      {children}
    </Mark>
  );
}

/** The kind of the item a page shows: its dot and its name. */
export function KindChip(props: Omit<MarkProps, "children"> & { kind: Kind }) {
  return <Chip {...props}>{KINDS[props.kind].label}</Chip>;
}

/** High importance in words. Low and unset show nothing: order says it (docs/DESIGN.md). */
export function ImportanceChip(props: { importance: "high" | "low" | null | undefined }) {
  if (props.importance !== "high") return null;
  return (
    <span className="badge">
      High<span className="sr-only"> importance</span>
    </span>
  );
}

export type Strength = "strong" | "medium" | "weak";
const FILLED: Record<Strength, number> = { weak: 1, medium: 2, strong: 3 };

/** The strength of a connection as three bars; the word is its name and tooltip. */
export function StrengthBars(props: { strength: Strength }) {
  return (
    <span className="strength" role="img" aria-label={props.strength} title={props.strength}>
      {[1, 2, 3].map((n) => (
        <i key={n} className={n <= FILLED[props.strength] ? "filled" : undefined} />
      ))}
    </span>
  );
}

/** A button that is only an icon: `label` is its accessible name and tooltip. */
export function IconButton({
  label,
  icon,
  pressed,
  tiny,
  className,
  ...button
}: Omit<ComponentProps<"button">, "children" | "aria-label" | "aria-pressed"> & {
  label: string;
  icon: ReactNode;
  pressed?: boolean;
  tiny?: boolean;
}) {
  return (
    <button
      type="button"
      title={label}
      {...button}
      className={["btn ghost icon", tiny && "small", className].filter(Boolean).join(" ")}
      aria-label={label}
      aria-pressed={pressed}
    >
      {icon}
    </button>
  );
}

/**
 * A row, card or heading whose secondary controls stay hidden until the pointer is over it or focus
 * is inside it. Mark them with the class `reveal`, or pass them as `controls`. They keep their place
 * and stay in the Tab order. The nearest group decides, so groups may be nested.
 */
export function RevealGroup({
  controls,
  children,
  className,
  ...div
}: ComponentProps<"div"> & { controls?: ReactNode }) {
  return (
    <div {...div} className={["reveal-group", className].filter(Boolean).join(" ")}>
      {children}
      {controls && <span className="reveal reveal-controls">{controls}</span>}
    </div>
  );
}

export interface MenuItem {
  label: string;
  onSelect: () => void;
  icon?: ReactNode;
  danger?: boolean;
  disabled?: boolean;
  /** For a choice: true shows a check. */
  checked?: boolean;
}

/**
 * Where a menu of `height` goes: under `at`, else above it, else on the side with more room with the
 * rest scrolling. It never reaches over the title bar.
 */
export function menuRows(at: MenuPlace, height: number, screen: number, bar: number) {
  const top = bar + 4;
  const below = screen - 8 - at.y;
  const end = at.above ?? at.y;
  const above = end - top;
  if (height <= below) return { top: at.y };
  if (height <= above) return { top: end - height };
  return below >= above ? { top: at.y, maxHeight: below } : { top, maxHeight: above };
}

export interface MenuPlace {
  x: number;
  y: number;
  /** Where the menu ends instead when there is no room below `y`. */
  above?: number;
}

/**
 * A menu at a point of the window (a context menu; `Menu` is the one behind a button). Arrows, Home
 * and End move, Enter chooses, Escape and Tab close it and return focus to where it was.
 */
export function MenuList(props: {
  label: string;
  items: MenuItem[];
  at: MenuPlace;
  onClose: () => void;
  from?: "first" | "last";
}) {
  const { at, from, onClose } = props;
  const box = useRef<HTMLDivElement>(null);
  const [opener] = useState(() => document.activeElement as HTMLElement | null);
  const [host] = useState(() => opener?.closest(".workspace") ?? document.body);
  const [place, setPlace] = useState<{ left: number; top: number; maxHeight?: number }>({
    left: at.x,
    top: at.y,
  });

  const items = () => [...(box.current?.querySelectorAll<HTMLElement>("button:not(:disabled)") ?? [])];
  useLayoutEffect(() => {
    const menu = box.current!;
    // In the top layer, over dialogs and panels alike.
    menu.showPopover?.();
    const { offsetWidth: width, offsetHeight: height } = menu;
    setPlace({
      left: Math.max(8, Math.min(at.x, window.innerWidth - 8 - width)),
      ...menuRows(
        { x: at.x, y: at.y, above: at.above },
        height,
        window.innerHeight,
        document.querySelector(".topbar")?.clientHeight ?? 0,
      ),
    });
  }, [at.x, at.y, at.above]);
  useEffect(() => {
    const all = items();
    (all[from === "last" ? all.length - 1 : 0] ?? box.current)?.focus();
  }, [from]);
  useEffect(() => {
    const outside = (e: Event) => {
      const target = e.target as Node;
      // The opener's own click closes the menu; closing here as well would open it again.
      if (!box.current?.contains(target) && !opener?.contains(target)) onClose();
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("resize", onClose);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("resize", onClose);
    };
  }, [onClose, opener]);

  const close = () => {
    opener?.focus();
    onClose();
  };
  const onKeyDown = (e: ReactKeyboardEvent) => {
    const all = items();
    const now = all.indexOf(document.activeElement as HTMLElement);
    const step: Record<string, number> = {
      ArrowDown: (now + 1) % all.length,
      ArrowUp: now <= 0 ? all.length - 1 : now - 1,
      Home: 0,
      End: all.length - 1,
    };
    if (e.key in step) {
      e.preventDefault();
      all[step[e.key]]?.focus();
    } else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      close();
    }
    // Keys belong to the menu: what it was opened from does not act on them too.
    e.stopPropagation();
  };

  return createPortal(
    <div
      ref={box}
      popover="manual"
      className="popover menu placed"
      role="menu"
      aria-label={props.label}
      tabIndex={-1}
      style={place}
      onKeyDown={onKeyDown}
      onClick={(e) => e.stopPropagation()}
    >
      {props.items.map((item) => (
        <button
          key={item.label}
          type="button"
          role={item.checked === undefined ? "menuitem" : "menuitemcheckbox"}
          aria-checked={item.checked}
          tabIndex={-1}
          className={item.danger ? "menu-item danger" : "menu-item"}
          disabled={item.disabled}
          onPointerMove={(e) => e.currentTarget.focus()}
          onClick={() => {
            // Focus first, so a dialog the item opens returns it to the right place.
            close();
            item.onSelect();
          }}
        >
          {item.icon}
          <span className="grow">{item.label}</span>
          {item.checked && <Check aria-hidden />}
        </button>
      ))}
    </div>,
    host,
  );
}

/** An icon button that opens a menu under itself. */
export function Menu(props: {
  label: string;
  items: MenuItem[];
  icon?: ReactNode;
  tiny?: boolean;
  disabled?: boolean;
  className?: string;
}) {
  const [open, setOpen] = useState<{ at: MenuPlace; from: "first" | "last" } | null>(null);
  const show = (button: HTMLElement, from: "first" | "last" = "first") => {
    const r = button.getBoundingClientRect();
    button.focus();
    setOpen({ at: { x: r.left, y: r.bottom + 4, above: r.top - 4 }, from });
  };
  const close = useRef(() => setOpen(null)).current;
  return (
    <>
      <IconButton
        label={props.label}
        icon={props.icon ?? <MoreHorizontal aria-hidden />}
        tiny={props.tiny}
        disabled={props.disabled}
        className={props.className}
        aria-haspopup="menu"
        aria-expanded={open !== null}
        onClick={(e) => {
          e.stopPropagation();
          if (open) close();
          else show(e.currentTarget);
        }}
        onKeyDown={(e) => {
          if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
          e.preventDefault();
          show(e.currentTarget, e.key === "ArrowDown" ? "first" : "last");
        }}
      />
      {open && (
        <MenuList label={props.label} items={props.items} at={open.at} from={open.from} onClose={close} />
      )}
    </>
  );
}

/**
 * A panel beside the view with a 28px header and its own scrolling. `overlay` is the peek: it lies
 * over the right side of the nearest positioned ancestor, takes focus and gives it back.
 */
export function SidePanel(props: {
  title: string;
  onClose?: () => void;
  actions?: ReactNode;
  overlay?: boolean;
  /** The accessible name of a panel without a title. */
  label?: string;
  children: ReactNode;
}) {
  const box = useRef<HTMLElement>(null);
  const { overlay, onClose } = props;
  useEffect(() => {
    if (!overlay) return;
    const panel = box.current!;
    const opener = document.activeElement as HTMLElement | null;
    (panel.querySelector<HTMLElement>("[data-close]") ?? panel).focus();
    return () => {
      const at = document.activeElement;
      if (at === document.body || panel.contains(at)) opener?.focus();
    };
  }, [overlay]);
  return (
    <aside
      ref={box}
      className={`panel glass ui-side-panel${overlay ? " overlay" : ""}`}
      aria-label={props.label ?? props.title}
      tabIndex={-1}
      onKeyDown={(e) => {
        if (e.key !== "Escape" || !onClose || e.defaultPrevented) return;
        e.stopPropagation();
        onClose();
      }}
    >
      <div className="panel-head">
        <h2 className="panel-title ellipsis">{props.title}</h2>
        {props.actions}
        {onClose && (
          <IconButton tiny label="Close panel" icon={<X aria-hidden />} data-close onClick={onClose} />
        )}
      </div>
      <div className="panel-body">{props.children}</div>
    </aside>
  );
}

export interface StateAction {
  label: string;
  onClick: () => void;
  disabled?: boolean;
}

function ActionButton(props: { action: StateAction; className: string }) {
  return (
    <button
      type="button"
      className={props.className}
      disabled={props.action.disabled}
      onClick={props.action.onClick}
    >
      {props.action.label}
    </button>
  );
}

/** One sentence saying what belongs here, and the action that makes the first item. */
export function EmptyState(props: { children: ReactNode; action?: StateAction & { primary?: boolean } }) {
  return (
    <div className="state">
      <p className="secondary">{props.children}</p>
      {props.action && (
        <ActionButton action={props.action} className={props.action.primary ? "btn primary" : "btn"} />
      )}
    </div>
  );
}

/** Skeletons in the shape of what is coming, after a moment so that a fast load does not flash. */
export function LoadingRows(props: { rows?: number; shape?: "rows" | "text" | "cards"; label?: string }) {
  const [late, setLate] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setLate(true), 150);
    return () => window.clearTimeout(timer);
  }, []);
  if (!late) return null;
  return (
    <div className={`skeleton ${props.shape ?? "rows"}`} role="status" aria-label={props.label ?? "Loading"}>
      {Array.from({ length: props.rows ?? 4 }, (_, i) => (
        <span key={i} aria-hidden />
      ))}
    </div>
  );
}

/** What failed, why, and a way on. */
export function ErrorState(props: {
  title: string;
  reason?: string;
  actions: [StateAction, ...StateAction[]];
}) {
  return (
    <div className="state error-state" role="alert">
      <AlertCircle aria-hidden />
      <div className="stack">
        <p>{props.title}</p>
        {props.reason && <p className="secondary">{props.reason}</p>}
        <div className="row">
          {props.actions.map((action) => (
            <ActionButton key={action.label} action={action} className="btn" />
          ))}
        </div>
      </div>
    </div>
  );
}

export function Highlight(props: { snippet: string }) {
  return (
    <>
      {splitMarks(props.snippet).map((part, i) => (part.hit ? <mark key={i}>{part.text}</mark> : part.text))}
    </>
  );
}

/** A modal dialog: Escape and a press beside it close it, focus moves in and returns to the opener. */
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
    const marked = box.current?.querySelector<HTMLElement>("[data-autofocus]");
    // A marked group hands it to its chosen button.
    const first =
      marked?.querySelector<HTMLElement>('[aria-pressed="true"]') ??
      marked ??
      box.current?.querySelector<HTMLElement>("input, textarea, .input, button.primary");
    first?.focus();
    const onKey = (e: KeyboardEvent) => {
      // A menu, list or picker opened from the dialog handles its own keys.
      if ((e.target as Element).closest?.('[popover], [role="combobox"][aria-expanded="true"]')) return;
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
      if (e.key === "Tab" && box.current) {
        const items = [
          ...box.current.querySelectorAll<HTMLElement>("button, input, textarea, a[href]"),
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
  // On the page itself: inside a panel with a blurred background it would cover only that panel.
  return createPortal(
    <div className="dialog-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div
        ref={box}
        className={`dialog framed${props.narrow ? " narrow" : ""}`}
        role="dialog"
        aria-modal="true"
        aria-label={props.title}
      >
        <div className="dialog-head">
          <h2>{props.title}</h2>
          <button type="button" className="btn ghost icon" aria-label="Close" onClick={onClose}>
            <X aria-hidden />
          </button>
        </div>
        <div className="dialog-body">{props.children}</div>
        {props.foot && <div className="dialog-foot">{props.foot}</div>}
      </div>
    </div>,
    document.body,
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
  const form = useId();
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
          <button type="button" className="btn ghost" onClick={props.onClose}>
            Cancel
          </button>
          <button type="submit" form={form} className="btn primary" disabled={!value.trim()}>
            {props.action}
          </button>
        </>
      }
    >
      <form
        id={form}
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label className="field">
          {props.label}
          <input
            className="input"
            value={value}
            onChange={(e) => setValue(e.target.value)}
            onFocus={(e) => e.target.select()}
            spellCheck={false}
          />
          {props.hint && <span className="hint">{props.hint}</span>}
        </label>
      </form>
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
          <button type="button" className="btn ghost" onClick={props.onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="btn primary"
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
      <p className="secondary">{props.children}</p>
    </Dialog>
  );
}

/**
 * The state of a view whose content is still to come: it asks the core, shows the empty state while
 * the answer is "not built" (or has nothing to draw yet), and says what failed otherwise.
 */
export function Pending(props: {
  load: () => Promise<unknown>;
  /** What belongs here. */
  children: ReactNode;
  action?: StateAction & { primary?: boolean };
  errorTitle: string;
}) {
  const { load } = props;
  const [state, setState] = useState<{ loading: boolean; error?: string }>({ loading: true });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    setState({ loading: true });
    load()
      .then(() => live && setState({ loading: false }))
      .catch((e) => {
        if (live)
          setState({ loading: false, error: errorKind(e) === "not_built" ? undefined : errorMessage(e) });
      });
    return () => {
      live = false;
    };
  }, [load, attempt]);
  if (state.loading) return <LoadingRows />;
  if (state.error)
    return (
      <ErrorState
        title={props.errorTitle}
        reason={state.error}
        actions={[{ label: "Try again", onClick: () => setAttempt((n) => n + 1) }]}
      />
    );
  return <EmptyState action={props.action}>{props.children}</EmptyState>;
}
