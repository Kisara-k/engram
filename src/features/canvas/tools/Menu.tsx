// The menu of the board: opened by right-click, by key or from the toolbar. A row with more under
// it swaps the list in place; Left or Escape goes back.
import { Check, ChevronLeft, ChevronRight } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";

export type MenuItem =
  | { separator: true }
  | {
      label: string;
      run?: () => void;
      /** More rows under this one. */
      more?: () => MenuItem[] | Promise<MenuItem[]>;
      checked?: boolean;
      radio?: boolean;
      disabled?: boolean;
      keys?: string;
      /** A CSS colour drawn as a dot before the label. */
      swatch?: string;
    };

type Row = Extract<MenuItem, { label: string }>;

export interface MenuProps {
  label: string;
  items: MenuItem[];
  /** Where to open, inside the board. */
  at: { x: number; y: number };
  /** `at` is where the menu's bottom goes rather than its top. */
  above?: boolean;
  /** How it was left: by key, by choosing a row, or by a press elsewhere. */
  onClose: (how: "back" | "chosen" | "outside") => void;
}

const GAP = 8;

export function Menu(props: MenuProps) {
  const [stack, setStack] = useState<{ label: string; items: MenuItem[] }[]>([]);
  const [at, setAt] = useState(props.at);
  const box = useRef<HTMLDivElement>(null);
  const under = stack[stack.length - 1];
  const items = under?.items ?? props.items;
  const { onClose } = props;

  // Kept inside the board whatever the size of the list.
  useLayoutEffect(() => {
    const menu = box.current!;
    const room = menu.offsetParent as HTMLElement | null;
    if (!room?.clientWidth) return;
    setAt({
      x: Math.max(GAP, Math.min(props.at.x, room.clientWidth - menu.offsetWidth - GAP)),
      y: Math.max(
        GAP,
        props.above
          ? props.at.y - menu.offsetHeight - GAP
          : Math.min(props.at.y, room.clientHeight - menu.offsetHeight - GAP),
      ),
    });
  }, [props.at.x, props.at.y, props.above, items.length]);

  const rows = () =>
    [...box.current!.querySelectorAll<HTMLButtonElement>("button")].filter((b) => !b.disabled);

  useEffect(() => {
    rows()[stack.length > 0 ? 1 : 0]?.focus({ preventScroll: true });
  }, [stack.length]);

  useEffect(() => {
    const outside = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) onClose("outside");
    };
    window.addEventListener("pointerdown", outside, true);
    return () => window.removeEventListener("pointerdown", outside, true);
  }, [onClose]);

  const back = () => setStack((s) => s.slice(0, -1));

  const choose = async (row: Row) => {
    if (row.more) {
      const rows = await row.more();
      setStack((s) => [...s, { label: row.label, items: rows }]);
      return;
    }
    // Closing moves the keyboard to the board first; what the row does may move it on.
    onClose("chosen");
    row.run?.();
  };

  const onKeyDown = (event: KeyboardEvent) => {
    const list = rows();
    const now = list.indexOf(document.activeElement as HTMLButtonElement);
    const to = (i: number) => list[(i + list.length) % list.length]?.focus();
    if (event.key === "ArrowDown") to(now + 1);
    else if (event.key === "ArrowUp") to(now < 0 ? -1 : now - 1);
    else if (event.key === "Home") to(0);
    else if (event.key === "End") to(-1);
    else if (event.key === "ArrowRight") {
      const button = list[now];
      if (button?.getAttribute("aria-haspopup")) button.click();
    } else if (event.key === "ArrowLeft") {
      if (stack.length > 0) back();
    } else if (event.key === "Escape") {
      if (stack.length > 0) back();
      else onClose("back");
    } else if (event.key === "Tab") onClose("back");
    else return;
    event.preventDefault();
    event.stopPropagation();
  };

  return (
    <div
      ref={box}
      className="popover menu canvas-menu nodrag nopan nowheel"
      role="menu"
      aria-label={under?.label ?? props.label}
      style={{ left: at.x, top: at.y }}
      onKeyDown={onKeyDown}
      onContextMenu={(e) => e.preventDefault()}
    >
      {stack.length > 0 && (
        <button type="button" role="menuitem" tabIndex={-1} className="menu-item" onClick={back}>
          <ChevronLeft aria-hidden />
          <span className="grow truncate">{under.label}</span>
        </button>
      )}
      {items.map((item, i) => {
        if ("separator" in item) return <hr key={i} />;
        const toggles = item.checked !== undefined;
        return (
          <button
            key={i}
            type="button"
            role={toggles ? (item.radio ? "menuitemradio" : "menuitemcheckbox") : "menuitem"}
            aria-checked={toggles ? item.checked : undefined}
            aria-haspopup={item.more ? "menu" : undefined}
            tabIndex={-1}
            className="menu-item"
            disabled={item.disabled}
            onClick={() => void choose(item)}
            onPointerEnter={(e) => e.currentTarget.focus({ preventScroll: true })}
          >
            {item.swatch && (
              <span className="canvas-swatch" style={{ background: item.swatch }} aria-hidden />
            )}
            <span className="grow truncate">{item.label}</span>
            {item.keys && (
              <span className="canvas-keys" aria-hidden>
                {item.keys}
              </span>
            )}
            {item.checked && <Check aria-hidden />}
            {item.more && <ChevronRight aria-hidden />}
          </button>
        );
      })}
    </div>
  );
}
