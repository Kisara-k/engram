// The cards layout: the name, then up to four of the shown properties that have a value.
import type { CollectionResult } from "../../../core/api";
import { useStore } from "../../../core/store";
import { titleOf } from "../../../core/text";
import { KindDot } from "../../../design/ui";
import { Value } from "../cells/Value";
import { openPage, openRow } from "../Table";

export function Cards(props: { result: CollectionResult; headings: boolean }) {
  const { columns, groups } = props.result;
  const peeked = useStore((s) => s.peek?.path);
  return (
    <div className="card-groups">
      {groups.map((group) => (
        <section key={group.label} aria-label={group.label || undefined}>
          {props.headings && (
            <h3 className="group-heading">
              {group.label} <span className="faint">{group.count}</span>
            </h3>
          )}
          <ul className="card-grid">
            {group.rows.map((row) => (
              <li
                key={row.item.path}
                data-row={row.item.path}
                className={row.item.path === peeked ? "item-card peeked" : "item-card"}
              >
                <button
                  type="button"
                  className="card-name"
                  onClick={(e) => (e.detail > 1 ? openPage(row.item.path) : openRow(row.item.path))}
                  onKeyDown={(e) => {
                    if (e.key !== "Enter" || !(e.ctrlKey || e.metaKey)) return;
                    e.preventDefault();
                    openPage(row.item.path);
                  }}
                >
                  <KindDot kind={row.item.kind} />
                  {titleOf(row.item.name, row.item.kind)}
                </button>
                <dl>
                  {columns
                    .map((column, i) => ({ column, value: row.cells[i] }))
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
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
