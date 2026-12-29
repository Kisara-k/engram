// One section of Home: a label over its rows. A long list shows its first rows and opens on request.
import { Children, type ReactNode, useState } from "react";

export function HomeSection(props: {
  title: string;
  /** The first section that has something carries weight. */
  first?: boolean;
  /** How many rows show before the rest is asked for. */
  keep?: number;
  children: ReactNode;
}) {
  const [all, setAll] = useState(false);
  const rows = Children.toArray(props.children);
  const more = !all && props.keep !== undefined && rows.length > props.keep;
  return (
    <section
      className={props.first ? "home-section home-first" : "home-section"}
      aria-label={props.title}
      tabIndex={-1}
    >
      <h3 className="section-label">{props.title}</h3>
      <ul>{more ? rows.slice(0, props.keep) : rows}</ul>
      {more && (
        <button
          type="button"
          className="btn ghost small home-more"
          onClick={(e) => {
            focusSection(e.currentTarget);
            setAll(true);
          }}
        >
          Show more
        </button>
      )}
    </section>
  );
}

/** Focus stays in the section when the row or button it was on goes away. */
export function focusSection(inside: HTMLElement) {
  inside.closest<HTMLElement>(".home-section")?.focus();
}
