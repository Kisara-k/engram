# Design

Visual direction and the presentation system of the UI. The values live in `src/design/tokens.css`
(until M5 task P1: in `src/design/app.css`); this file says what they are for and when each may be
used. Behaviour requirements are in [SPEC.md](SPEC.md) (R34 points here).

## Direction
Two references, both read, none copied wholesale:

- The owner's standalone `image-translate` page: dark, tinted glass. One deep green-charcoal backdrop
  with soft radial light, and frosted panels (`.glass`: translucent fill, 16px blur, hairline border,
  soft shadow, faint top sheen) floating on it. This stays the look of the shell.
- Obsidian and Notion, for how a second brain stays calm (values in
  `C:\Dev\Agentic\Reports\second-brain-apps-research.md`, section 3): one centred readable column,
  chrome smaller and quieter than content, a shallow heading scale, one accent, controls that appear
  when wanted, and bold kept for the author's own emphasis.

The rule that decides every case: **a screen is laid out for what it is for.** Each view has one most
prominent thing (table below). Everything else is quieter than it: smaller, regular weight, muted.
Emphasis that is everywhere is no emphasis.

The window draws its own title bar (no system frame); the top bar is the drag region.

## Type
Two families: UI and note text in Segoe UI Variable Text; code and source mode in `--mono`
(Cascadia Code). Sizes are tokens; no other size appears in a style sheet or a component.

| Token | Size / line height | Used for |
|---|---|---|
| `--fs-ui-xs` | 12px / 16px | Metadata, counts, timestamps, column headers, section labels of side panels, keyboard hints |
| `--fs-ui-s` | 13px / 20px | The default for the UI: rows, tree items, tabs, buttons, fields, menus, table cells, card text in lists |
| `--fs-ui-m` | 15px / 22px | View titles, dialog titles, the instruction box, the quick switcher input |
| `--fs-meta` | 14px / 20px | Inside note text only: property strip, tag pills, footnotes, captions, code (0.875 of the text size) |
| `--fs-text` | 16px / 1.5 | Note text in live preview and reading mode, text cards on a canvas, the Assistant's answers |
| `--fs-h6` to `--fs-h1` | 16, 17, 19, 21, 23, 26px / 1.25 | Headings in note text (Obsidian's ratios 1, 1.076, 1.188, 1.318, 1.462, 1.618 of 16px). `--fs-h1` is also the note title; `--fs-h2` the Welcome heading |

Note text sits in a centred column of at most 700px (`--measure`), with 1em between paragraphs and
2em above a heading (1.25em above h4 to h6). Source mode uses `--mono` at 14px in the same column.
Tables, code blocks and canvases embedded in a note may grow to the pane's width and scroll sideways
inside themselves; they never widen the column.

### Weights
Three, as tokens. No other weight appears anywhere.

| Token | Weight | Allowed for |
|---|---|---|
| `--fw-regular` | 400 | Everything unless named below: note text, every label, row, tree item, tab, button, field, menu item, table cell, column header, pill, count, metadata |
| `--fw-medium` | 500 | The label of the current item in a navigation (active tab, open note in the tree, chosen view); the label of the primary button; view, dialog and group titles; headings h4 to h6 in note text; the title of an idea or a card where a list is a list of titled things |
| `--fw-semibold` | 600 | The author's own `**bold**`; headings h1 to h3 and the note title; the one focal element of a view when that element is text (table below) |

Never semibold: labels, rows, buttons, tabs, column headers, pills, counts. Hierarchy between UI
elements comes from size, colour role and space, in that order, before weight. Italic is for the
author's emphasis and for nothing in the UI. No capitals-only labels, no letter-spacing changes
except -0.01em on `--fs-h1` and `--fs-h2`.

## Space and edges
Steps: `--sp-1` 2px, `--sp-2` 4px, `--sp-3` 8px, `--sp-4` 12px, `--sp-5` 16px, `--sp-6` 24px,
`--sp-7` 32px, `--sp-8` 48px. No other distance for padding, margin or gap.

- **One left edge per pane**: text starts `--edge` (16px) from the pane's border, in the header, in
  every row and in the empty state alike. Rows that highlight on hover reach 8px from the border and
  pad 8px, so their text still sits on the edge. Nested tree levels add 16px each.
- Panes are separated by 12px of backdrop; inside a pane, groups are separated by 24px and items of
  a group by 2 to 8px. Lines between rows are not drawn; `--line-soft` separates only a header from
  its body and columns of a table header.
- Control heights: 28px (rows, small buttons, tabs), 32px (buttons, fields), 40px (the instruction
  box and the quick switcher input).
- Radii: `--radius` 17px panels and dialogs, `--radius-s` 10px controls and cards, `--radius-xs` 6px
  rows, inline code and small insets, `--radius-pill` for pills.

## Colour roles
Every colour in a style sheet is one of these tokens (on `.workspace`); raw colour values exist only
in the token file. The token file holds one block per theme; only the dark theme is filled today.

| Role | Token | Default (dark) |
|---|---|---|
| Backdrop tint, user-adjustable | `--base-tint` | `#1e3a30` |
| Accent, user-adjustable | `--accent-choice` | `#5fd3a8` |
| Accent for text and the focus mark | `--accent` | accent mixed 40% into white |
| Accent tint: pills, selection, the open item | `--accent-tint` | accent at 12% |
| Primary fill | `--accent-fill` | accent mixed 32% into `#141c18` |
| Text, secondary, tertiary | `--text`, `--muted`, `--faint` | `#f3f6f4`, `#b4bcb7`, `#8b948f` |
| Borders | `--line`, `--line-soft` | white at 13% and 7% |
| Control fills | `--control`, `--hover`, `--pressed` | white at 4%, 8%, 14% |
| Surfaces | `--shell`, `--glass-fill`, `--card`, `--well` | derived from the tint |
| Text selection | `--selection` | accent at 28% |
| Author's highlight (`==text==`) | `--highlight` | amber at 28% |
| Code | `--code-bg`, `--code-keyword`, `--code-string`, `--code-number`, `--code-comment`, `--code-name` | well; five low-saturation hues |
| Status | `--danger`, `--warn`, `--ok` | `#ffb9c6`, `#f5d08a`, accent |
| Note types (a dot only) | `--kind-idea`, `--kind-source`, `--kind-concept`, `--kind-journal`, `--kind-note`, `--kind-missing` | accent, amber, violet, blue, grey, dim grey |
| Callouts (left bar, icon, 6% tint) | `--callout-note`, `-info`, `-tip`, `-success`, `-question`, `-warning`, `-danger`, `-bug`, `-example`, `-quote` | blue, blue, cyan, green, amber, orange, red, red, violet, grey |
| Canvas presets 1 to 6 | `--canvas-1` to `--canvas-6` | red, orange, yellow, green, cyan, purple |
| Scrim | `--scrim` | black at 55% |

**One accent.** The accent marks exactly four things: links, tags, the selected or open item, and the
primary action. Status colours appear only on a status. Note-type, callout and canvas colours are the
author's content, not UI emphasis: a type is a 7px dot, a callout a 3px bar with its icon and a 6%
tint, a canvas colour a card's border and a 10% tint. A tag is never coloured per tag.

Text roles: `--text` for content and the current item; `--muted` for labels, unselected navigation,
secondary columns and metadata; `--faint` for hints, placeholders, disabled items and syntax marks in
the editor. All three meet 4.5:1 on glass (N5); `--faint` is never used for text a task depends on.

`prefers-reduced-transparency` and the "solid panels" switch replace the glass fill with the opaque
`--shell`; `prefers-reduced-motion` removes animation. Both adjustable colours are in Settings.

## Components
- **Buttons**: `primary-button` (at most one per view, accent fill, medium), `soft-button`
  (secondary, control fill), `quiet-button` (text only until hover), `icon-button` (28px, a tooltip
  and an accessible name). Hover and pressed are fills, never outlines.
- **Fields**: `--well` fill with one even border; focus is the focus mark, not a colour change alone.
- **Pills**: tags and aliases. `--fs-meta` in note text, `--fs-ui-xs` in the UI; `--accent` text on
  `--accent-tint`, no border, `--radius-pill`, padding 2px 8px. A removable pill shows its remove
  button on hover or focus. Note references and types use a quiet chip (muted text, control fill,
  the type dot), not a pill.
- **Selection and the open item**: `--accent-tint` background, `--text` label at medium. No border,
  no bar. Hover is `--hover`.
- **Hover reveal**: secondary controls of a row, a card, a property, a heading or a table column
  (rename, remove, more, drag handle, fold) are hidden until the pointer is over the item or focus is
  inside it. They keep their place in the layout, so nothing moves when they appear, and stay
  reachable by Tab. The one action a view exists for is never hidden.
- **Focus**: every control shows `outline: 2px solid var(--accent); outline-offset: 2px` on
  `:focus-visible` (inside a clipped row: offset -2px). Never removed without a replacement.
- **Property strip**: under the note title, in the readable column. One row per property: the name in
  `--muted` at `--fs-meta` in a 120px column, the value beside it with an input that fits its type
  and no visible box until hover or focus. Empty values show "Empty" in `--faint`. "Add property" is a
  quiet button revealed with the strip's hover or focus.
- **Tabs** (R36, built last if at all): 28px, regular; the active tab medium on the pane's fill with no underline; the close
  button revealed on hover and on the active tab.
- **Side panels and the peek**: a panel has a 28px header (its title at `--fs-ui-xs`, muted) and
  scrolls by itself. The peek slides over the right side of the view at 480px (the full width below
  900px) with its own close button.
- **Tables**: 32px rows, headers at `--fs-ui-xs` muted regular, no zebra, `--line-soft` under the
  header only, the first column (the note name) in `--text` and the others in `--muted` until edited.
- **Canvas cards**: `--card` fill, `--radius-s`, a `--line` border that takes the card's colour;
  resize handles and connection points appear on hover and selection; the grid is `--line-soft` dots.
- **Dialogs and quick find**: on `--scrim`, close with Escape, return focus to the opener.
- **Menus and the link preview**: glass, `--radius-s`, 13px rows of 28px; the preview shows the
  note's first 1,200 characters rendered, 360px wide.

### States
Every view that loads data has all four, built from the shared components in `src/design/ui.tsx`:

| State | Shows |
|---|---|
| Loading | Skeleton rows or blocks in the shape of the content after 150ms (nothing before, so fast loads do not flash); never a blank pane, never a spinner alone |
| Empty | One sentence saying what belongs here and one action that makes the first item; `--muted`, on the pane's left edge, near the top, no illustration |
| Error | What failed in the user's words, the reason from the app, and a way on (retry, open in source mode, undo); `--danger` only on the icon |
| Filled | The content |

## What each view is for
The focal element is the only thing in the view that may use semibold or the accent fill; when it is
not text, it is focal by size and position.

| View | It is for | Focal element | Recedes |
|---|---|---|---|
| Assistant | Saying what should be done and seeing it done | The instruction box (40px, `--fs-ui-m`), then the newest request | Earlier requests, their details until opened |
| Note (live preview, reading) | Reading and writing one note | The note's own text; the title is the only semibold UI text | Mode switch, save state, note actions (hover reveal), properties (muted labels) |
| Note (source) | Seeing the exact Markdown | The text in `--mono` | The same |
| Files pane | Finding a note by place | The tree; the open note tinted | Counts, folder actions (hover reveal), sort |
| Tags pane | Finding notes by topic | The tag tree | Counts in `--faint`, rename and "open as table" (hover reveal) |
| Connections panel | Seeing what a note touches | The backlink contexts (the sentence around the link) | Section labels (`--fs-ui-xs`, muted), counts |
| Table view | Comparing notes by their properties | The rows; the note name column | View name, filter, sort and group controls (one quiet toolbar), column headers |
| Canvas | Arranging ideas in space | The cards | Toolbar (quiet, bottom centre), handles and connection points (hover reveal), grid |
| Graph | Seeing the shape of the vault | The graph, edge to edge | Filters and groups in a panel that opens on demand; the legend |
| Add a source | Handing over a text | The drop and paste area, then the primary button | Options |
| Review | Deciding which ideas to keep | The ranked ideas, each title at medium; "Save" as the primary button | Reasons, links, strengths until an idea is opened |
| Health | Fixing what is broken | The findings, grouped; each fix action on its row | Vault totals |
| History | Seeing and undoing what changed | The newest requests; Undo visible on the newest and on hover for the rest | Who, when (`--fs-ui-xs`, muted) |
| Settings | Changing one setting | The fields in one column | Explanations in `--muted` under each field |
| Models | Seeing what each task runs on | The task-to-preset table | Preset editing until opened |
| Welcome | Opening or creating a vault | "Create a vault" as the primary button under an `--fs-h2` heading | Recent vaults |
| Quick switcher | Getting to an item by name | The input and the first result (tinted) | Paths in `--faint`, hints |

## Checks
- Mechanical (SPEC AC31, `pnpm test presentation`): sizes and weights only through the tokens above,
  no colour value outside the token file, no size, weight or colour literal in component code, no em
  dash in text the app shows. The shared Models page (`src/agent-kit/`) is styled only through its
  `--ak` variables, which map to these tokens, and is outside the check.
- By review (SPEC AC38): an independent reviewer compares screenshots of every view and state with
  this document, above all the focal-element table and the left edges.

## Not covered
No light theme yet: every colour is a role in one token block so that a second block is all a light
theme needs, but none is written or tested. No mobile or touch layout. The minimum window is 860x560;
at that size both side panels are closed by default and open over the content.
