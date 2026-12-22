// The class names both renderers of a note use (live preview and reading mode). Frozen by M5 task N1:
// a new element adds a name here, an existing name is not renamed.

export const md = {
  /** Heading line or element; `heading(level)` adds the level. */
  heading: "md-heading",
  emphasis: "md-emphasis",
  strong: "md-strong",
  strike: "md-strike",
  highlight: "md-highlight",
  comment: "md-comment",
  code: "md-code",
  /** A web or Markdown link. */
  link: "md-link",
  wikilink: "md-wikilink",
  /** Added to a wikilink whose target does not exist. */
  unresolved: "md-unresolved",
  tag: "md-tag",
  footnoteRef: "md-footnote-ref",
  footnoteInline: "md-footnote-inline",
  footnoteDef: "md-footnote-def",
  math: "md-math",
  mathBlock: "md-math-block",
  /** Markdown syntax characters shown because the cursor is in their element. */
  syntax: "md-syntax",
  list: "md-list",
  task: "md-task",
  quote: "md-quote",
  /** A callout; its canonical type is in `data-callout`. */
  callout: "md-callout",
  calloutTitle: "md-callout-title",
  calloutIcon: "md-callout-icon",
  calloutBody: "md-callout-body",
  table: "md-table",
  codeBlock: "md-code-block",
  rule: "md-rule",
  image: "md-image",
  embed: "md-embed",
  /** An embed of a missing target, or one that would repeat itself. */
  embedNotice: "md-embed-notice",
} as const;

export type HeadingLevel = 1 | 2 | 3 | 4 | 5 | 6;

export const headingClass = (level: HeadingLevel) => `${md.heading} md-h${level}`;
