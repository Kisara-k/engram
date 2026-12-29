// The table layout: one grid to move through with the arrows. Enter opens a row or edits a cell,
// Ctrl+Enter opens the page, Tab goes on to the next cell that can be edited.
import { type KeyboardEvent, type MouseEvent, type PointerEvent, useRef, useState } from "react";
import type { CollectionResult, Column, Group, PropValue, Row } from "../../core/api";
import { useStore } from "../../core/store";
import { titleOf } from "../../core/text";
import { KindDot, type MenuItem, MenuList, type MenuPlace } from "../../design/ui";
import { CellEditor } from "./cells/CellEditor";
import { Value } from "./cells/Value";
import { type Arrangement, typeOf } from "./state";

export const openRow = (path: string) => void useStore.getState().openPeek(path);
export const openPage = (path: string) => void useStore.getState().open(path);

interface Props {
  result: CollectionResult;
  arrangement: Arrangement;
  label: string;
  /** Group headings are left out when there is only the default, single group. */
  headings: boolean;
  onArrange: (next: Partial<Arrangement>) => void;
  onEdit: (path: string, column: string, value: PropValue | null) => Promise<void>;
}

const STEP = 40;

export function Table(props: Props) {
  const { result, arrangement, onArrange } = props;
  const { columns } = result;
  const ids = columns.map((c) => c.id);
  const rows = result.groups.flatMap((g) => g.rows);
  const grid = useRef<HTMLTableElement>(null);
  const [at, setAt] = useState<[number, number]>([0, 0]);
  const [editing, setEditing] = useState<string | null>(null);
  const peeked = useStore((s) => s.peek?.path);
  const [menu, setMenu] = useState<{ column: Column; at: MenuPlace } | null>(null);
  const dragged = useRef<string | null>(null);
  const spot: [number, number] = [Math.min(at[0], rows.length - 1), Math.min(at[1], columns.length - 1)];

  const editable = (column: Column) => column.editable && column.id !== "source";
  const cellAt = (r: number, c: number) =>
    grid.current?.querySelector<HTMLElement>(`[data-cell="${r}:${c}"]`);
  const focus = (r: number, c: number) => {
    setAt([r, c]);
    cellAt(r, c)?.focus();
  };
  const next = (r: number, c: number, step: number): [number, number] | null => {
    for (let i = r * columns.length + c + step; i >= 0 && i < rows.length * columns.length; i += step) {
      const found: [number, number] = [Math.floor(i / columns.length), i % columns.length];
      if (editable(columns[found[1]])) return found;
    }
    return null;
  };

  const onKey = (e: KeyboardEvent, r: number, c: number, row: Row, key: string) => {
    const column = columns[c];
    if (editing === key) {
      if (e.key === "Tab") {
        const to = next(r, c, e.shiftKey ? -1 : 1);
        if (!to) return;
        e.preventDefault();
        (document.activeElement as HTMLElement | null)?.blur();
        setAt(to);
        setEditing(`${to[0]}:${to[1]}`);
      } else if (e.key === "Enter" || e.key === "Escape") requestAnimationFrame(() => focus(r, c));
      return;
    }
    const move: Record<string, [number, number]> = {
      ArrowUp: [r - 1, c],
      ArrowDown: [r + 1, c],
      ArrowLeft: [r, c - 1],
      ArrowRight: [r, c + 1],
    };
    if (e.key in move) {
      e.preventDefault();
      const [to, col] = move[e.key];
      if (to >= 0 && to < rows.length && col >= 0 && col < columns.length) focus(to, col);
    } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      openPage(row.item.path);
    } else if (e.key === "Enter" && e.target === e.currentTarget) {
      e.preventDefault();
      if (editable(column)) setEditing(key);
      else openRow(row.item.path);
    }
  };

  const onClick = (e: MouseEvent, column: Column, row: Row, key: string) => {
    if (editing === key || (e.target as Element).closest("button, input, select")) return;
    if (editable(column)) setEditing(key);
    else openRow(row.item.path);
  };

  const move = (id: string, to: number) => {
    const order = ids.filter((other) => other !== id);
    order.splice(Math.max(0, Math.min(to, order.length)), 0, id);
    onArrange({ columns: order });
  };
  const widen = (id: string, width: number) =>
    onArrange({ widths: { ...arrangement.widths, [id]: Math.max(STEP * 2, width) } });
  const widthOf = (id: string) =>
    arrangement.widths[id] ??
    grid.current?.querySelector<HTMLElement>(`th[data-col="${id}"]`)?.offsetWidth ??
    0;

  const resize = (e: PointerEvent<HTMLElement>, id: string) => {
    e.preventDefault();
    const handle = e.currentTarget;
    const from = e.clientX;
    const width = widthOf(id);
    handle.setPointerCapture(e.pointerId);
    const drag = (event: globalThis.PointerEvent) => widen(id, width + event.clientX - from);
    handle.addEventListener("pointermove", drag);
    handle.addEventListener("pointerup", () => handle.removeEventListener("pointermove", drag), {
      once: true,
    });
  };

  const items = (column: Column): MenuItem[] => {
    const i = ids.indexOf(column.id);
    const name = column.id === "name";
    return [
      {
        label: "Sort ascending",
        onSelect: () => onArrange({ sort: [{ property: column.id, direction: "ASC" }] }),
      },
      {
        label: "Sort descending",
        onSelect: () => onArrange({ sort: [{ property: column.id, direction: "DESC" }] }),
      },
      ...(name
        ? []
        : [
            {
              label: "Group by this",
              onSelect: () => onArrange({ group: { property: column.id, direction: "ASC" } }),
            },
          ]),
      { label: "Move left", disabled: i === 0, onSelect: () => move(column.id, i - 1) },
      { label: "Move right", disabled: i === ids.length - 1, onSelect: () => move(column.id, i + 1) },
      { label: "Wider", onSelect: () => widen(column.id, widthOf(column.id) + STEP) },
      { label: "Narrower", onSelect: () => widen(column.id, widthOf(column.id) - STEP) },
      {
        label: "Wrap text",
        checked: arrangement.wrap.includes(column.id),
        onSelect: () =>
          onArrange({
            wrap: arrangement.wrap.includes(column.id)
              ? arrangement.wrap.filter((w) => w !== column.id)
              : [...arrangement.wrap, column.id],
          }),
      },
      ...(name
        ? []
        : [
            {
              label: "Hide column",
              onSelect: () => onArrange({ columns: ids.filter((other) => other !== column.id) }),
            },
          ]),
    ];
  };

  const sorted = (id: string) => {
    const first = arrangement.sort[0];
    return first?.property === id ? (first.direction === "ASC" ? "ascending" : "descending") : undefined;
  };

  let r = -1;
  const body = (group: Group) => (
    <tbody key={group.label}>
      {props.headings && (
        <tr className="group-row">
          <th colSpan={columns.length} scope="colgroup">
            {group.label} <span className="faint">{group.count}</span>
          </th>
        </tr>
      )}
      {group.rows.map((row) => {
        const rowIndex = ++r;
        return (
          <tr
            key={`${row.item.path}:${rowIndex}`}
            data-row={row.item.path}
            aria-selected={row.item.path === peeked}
            onDoubleClick={() => openPage(row.item.path)}
          >
            {columns.map((column, c) => {
              const key = `${rowIndex}:${c}`;
              const value = row.cells[c];
              const width = arrangement.widths[column.id];
              return (
                <td
                  key={column.id}
                  data-cell={key}
                  tabIndex={spot[0] === rowIndex && spot[1] === c ? 0 : -1}
                  className={`${column.id === "name" ? "name-cell" : ""}${arrangement.wrap.includes(column.id) ? " wrap" : ""}`}
                  style={width ? { width, maxWidth: width } : undefined}
                  onFocus={() => setAt([rowIndex, c])}
                  onClick={(e) => onClick(e, column, row, key)}
                  onKeyDown={(e) => onKey(e, rowIndex, c, row, key)}
                >
                  {editing === key ? (
                    <CellEditor
                      path={row.item.path}
                      column={column.id}
                      label={`${column.label} of ${row.item.name}`}
                      type={typeOf(column)}
                      value={value}
                      onCommit={(to) => void props.onEdit(row.item.path, column.id, to)}
                      onDone={() => setEditing((now) => (now === key ? null : now))}
                    />
                  ) : column.id === "name" ? (
                    <span className="name-value">
                      <KindDot kind={row.item.kind} />
                      <span className="ellipsis">{titleOf(row.item.name, row.item.kind)}</span>
                    </span>
                  ) : (
                    <Value column={column.id} value={value} />
                  )}
                </td>
              );
            })}
          </tr>
        );
      })}
    </tbody>
  );

  return (
    <div className="table-scroll">
      <table ref={grid} className="collection-table" role="grid" aria-label={props.label}>
        <thead>
          <tr>
            {columns.map((column) => {
              const width = arrangement.widths[column.id];
              return (
                <th
                  key={column.id}
                  data-col={column.id}
                  scope="col"
                  aria-sort={sorted(column.id)}
                  style={width ? { width, maxWidth: width } : undefined}
                  draggable
                  onDragStart={() => (dragged.current = column.id)}
                  onDragOver={(e) => e.preventDefault()}
                  onDrop={() => dragged.current && move(dragged.current, ids.indexOf(column.id))}
                >
                  <button
                    type="button"
                    aria-haspopup="menu"
                    onClick={(e) => {
                      const box = e.currentTarget.getBoundingClientRect();
                      setMenu({ column, at: { x: box.left, y: box.bottom, above: box.top } });
                    }}
                  >
                    {column.label}
                    {sorted(column.id) && (
                      <span aria-hidden>{sorted(column.id) === "ascending" ? " ↑" : " ↓"}</span>
                    )}
                  </button>
                  <span className="resize" aria-hidden onPointerDown={(e) => resize(e, column.id)} />
                </th>
              );
            })}
          </tr>
        </thead>
        {result.groups.map(body)}
      </table>
      {menu && (
        <MenuList
          label={`${menu.column.label} column`}
          items={items(menu.column)}
          at={menu.at}
          onClose={() => setMenu(null)}
        />
      )}
    </div>
  );
}
