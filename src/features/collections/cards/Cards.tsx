// The cards layout: the name, then up to four of the shown properties that have a value.
import { useRef } from "react";
import type { CollectionResult } from "../../../core/api";
import { useStore } from "../../../core/store";
import { titleOf } from "../../../core/text";
import { Value } from "../cells/Value";
import { PickDot } from "../PickDot";
import { useGrowing } from "../rows";
import type { Selection } from "../selection";
import { openPage, openRow } from "../Table";

export function Cards(props: { result: CollectionResult; headings: boolean; selection: Selection }) {
  const { selection } = props;
  const { columns, groups } = props.result;
  const peeked = useStore((s) => s.peek?.path);
  const box = useRef<HTMLDivElement>(null);
  const drawn = useGrowing(
    box,
    groups.reduce((sum, g) => sum + g.rows.length, 0),
  );
  let start = 0;
  return (
    <div ref={box} className="card-groups">
      {groups.map((group) => {
        const first = start;
        start += group.rows.length;
        if (first >= drawn) return null;
        return (
          <section key={group.label} aria-label={group.label || undefined}>
            {props.headings && (
              <h3 className="group-heading">
                {group.label} <span className="faint">{group.count}</span>
              </h3>
            )}
            <ul className="card-grid">
              {group.rows.slice(0, drawn - first).map((row, i) => {
                const { path, kind, name } = row.item;
                const chosen = selection.chosen.has(path);
                return (
                  <li
                    key={path}
                    data-row={path}
                    className={`item-card reveal-group${path === peeked ? " peeked" : ""}${chosen ? " chosen" : ""}`}
                    onMouseDown={(e) => e.shiftKey && e.preventDefault()}
                    onClickCapture={(e) => {
                      const add = e.ctrlKey || e.metaKey;
                      if (!(add || e.shiftKey) || (e.target as Element).closest("input")) return;
                      e.preventDefault();
                      e.stopPropagation();
                      selection.pick(first + i, { range: e.shiftKey, add });
                    }}
                  >
                    <div className="card-head-row">
                      <PickDot
                        kind={kind}
                        title={titleOf(name, kind)}
                        chosen={chosen}
                        onPick={(range) => selection.pick(first + i, { range, add: true })}
                      />
                      <button
                        type="button"
                        className="card-name"
                        aria-current={path === peeked || undefined}
                        onClick={(e) => (e.detail > 1 ? openPage(path) : openRow(path))}
                        onKeyDown={(e) => {
                          if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
                          e.preventDefault();
                          openPage(path);
                        }}
                      >
                        {titleOf(name, kind)}
                      </button>
                    </div>
                    <dl>
                      {columns
                        .map((column, c) => ({ column, value: row.cells[c] }))
                        .filter(({ column, value }) => column.id !== "name" && value !== null)
                        .slice(0, 4)
                        .map(({ column, value }) => (
                          <div key={column.id}>
                            <dt className="sr-only">{column.label}</dt>
                            <dd>
                              <Value column={column.id} value={value} />
                            </dd>
                          </div>
                        ))}
                    </dl>
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
    </div>
  );
}
