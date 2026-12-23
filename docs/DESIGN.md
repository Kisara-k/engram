# Design

Visual direction and the presentation system of the UI. The values live in `src/design/tokens.css`
(until M5 task P1: in `src/design/app.css`); this file says what they are for and when each may be
used. Behaviour requirements are in [SPEC.md](SPEC.md) (R34 points here).

## Direction
Engram is the owner's second brain: one place that holds what they know, shown as knowledge. It is
not a file manager, and no screen is organised around folders or files (the interface never says
"vault"). The references below are a quarry for design ideas and for features that serve that
(history: `2026-12-22-references-are-a-quarry`), none a template:

- The owner's standalone `image-translate` page: dark, tinted glass. One deep green-charcoal backdrop
  with soft radial light, and frosted panels (`.glass`: translucent fill, 16px blur, hairline border,
  soft shadow, faint top sheen) floating on it. This stays the look of the shell.
- Obsidian and Notion, for how a second brain stays calm (values in
  `C:\Dev\Agentic\Reports\second-brain-apps-research.md`, section 3): one centred readable column,
  chrome smaller and quieter than content, a shallow heading scale, one accent, controls that appear
  when wanted, and bold kept for the author's own emphasis.
- Capacities, Anytype, Tana, Heptabase, Logseq and Bear (the same file, section 4), for how knowledge
  is organised without folders: items have a kind and a page made for that kind, a source yields
  one-idea items that keep pointing back to it, tags nest into topics, and a journal takes a thought
  without a filing decision.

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
| `--fs-ui-s` | 13px / 20px | The default for the UI: rows, rail and tree items, buttons, fields, menus, table cells, card text in lists |
| `--fs-ui-m` | 15px / 22px | View titles, dialog titles, the instruction box, the "Find or ask" input |
| `--fs-meta` | 14px / 20px | Inside note text only: the details line and property strip, tag pills, footnotes, captions, code (0.875 of the text size) |
| `--fs-text` | 16px / 1.5 | Note text in live preview and reading mode, text cards on a canvas, the Assistant's answers |
| `--fs-h6` to `--fs-h1` | 16, 17, 19, 21, 23, 26px / 1.25 | Headings in note text (Obsidian's ratios 1, 1.076, 1.188, 1.318, 1.462, 1.618 of 16px). `--fs-h1` is also the note title; `--fs-h2` the first-run heading and the heading of Home |

Note text sits in a centred column of at most 700px (`--measure`), with 1em between paragraphs and
2em above a heading (1.25em above h4 to h6). Source mode uses `--mono` at 14px in the same column.
Tables, code blocks and canvases embedded in a note may grow to the pane's width and scroll sideways
inside themselves; they never widen the column.

### Weights
Three, as tokens. No other weight appears anywhere.

| Token | Weight | Allowed for |
|---|---|---|
| `--fw-regular` | 400 | Everything unless named below: note text, every label, row, rail and tree item, button, field, menu item, table cell, column header, pill, count, metadata |
| `--fw-medium` | 500 | The label of the current item in a navigation (the current rail item, the open topic in the tree, the chosen layout); the label of the primary button; view, dialog and group titles; headings h4 to h6 in note text; the title of an idea or a card where a list is a list of titled things |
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
- Control heights: 28px (rows, small buttons), 32px (buttons, fields), 40px (the instruction
  box and the "Find or ask" input).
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
| Text, secondary, tertiary | `--text`, `--muted`, `--faint` | `#f3f6f4`, `#b4bcb7`, `#929b96` |
| Borders | `--line`, `--line-soft` | white at 13% and 7% |
| Control fills | `--control`, `--hover`, `--pressed` | white at 4%, 8%, 14% |
| Surfaces | `--shell`, `--glass-fill`, `--card`, `--well` | derived from the tint |
| Text selection | `--selection` | accent at 28% |
| Author's highlight (`==text==`) | `--highlight` | amber at 28% |
| Code | `--code-bg`, `--code-keyword`, `--code-string`, `--code-number`, `--code-comment`, `--code-name` | well; five low-saturation hues |
| Status | `--danger`, `--warn`, `--ok` | `#ffb9c6`, `#f5d08a`, accent |
| Kinds (a dot only) | `--kind-idea`, `--kind-source`, `--kind-concept`, `--kind-question`, `--kind-journal`, `--kind-note`, `--kind-board`, `--kind-missing` | accent, amber, violet, rose, blue, grey, cyan, dim grey (`-question` and `-board` are added by plan task S1) |
| Callouts (left bar, icon, 6% tint) | `--callout-note`, `-info`, `-tip`, `-success`, `-question`, `-warning`, `-danger`, `-bug`, `-example`, `-quote` | blue, blue, cyan, green, amber, orange, red, red, violet, grey |
| Canvas presets 1 to 6 | `--canvas-1` to `--canvas-6` | red, orange, yellow, green, cyan, purple |
| Scrim | `--scrim` | black at 55% |

**One accent.** The accent marks exactly four things: links, tags, the selected or open item, and the
primary action. Status colours appear only on a status. Kind, callout and canvas colours are the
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
- **Rail**: the one navigation, on the left of the window, 200px (48px with icons only below
  1100px, the name as a tooltip and accessible name). Rows of 28px at `--fs-ui-s`, regular, `--muted`;
  the current one tinted, `--text`, medium. Two groups 24px apart: Home, Assistant, Sources, Ideas,
  Topics, Notes, Boards, Graph; then History, Health, Settings at the bottom. In the narrow rail
  the name shows beside the icon on hover and keyboard focus. "Add a source" is a
  soft button above the first group (the primary button of Home and of Add a source itself). Counts
  are not shown in the rail.
- **Page header**: in the readable column. A quiet line above the title with the kind chip (the
  kind's dot and name, muted); the title (`--fs-h1`, the only semibold UI text of a page); under it
  the **details line**: the few properties that mean something for the kind, as values with a muted
  name before each, in one wrapping line at `--fs-meta`, each changed in place on click or Enter
  with the input of its type. Everything else a note carries is in the property strip, folded under
  "Details" at the end of that line, with the file's place in the folder as its last, faint row.
- **Property strip**: one row per property: the name in `--muted` at `--fs-meta` in a 120px column,
  the value beside it with an input that fits its type and no visible box until hover or focus.
  Empty values show "Empty" in `--faint`. "Add property" is a quiet button revealed with the strip's
  hover or focus.
- **Importance**: shown by order first (ranked lists put high above low), and by a quiet chip that
  reads "High" (muted text, control fill). Low shows no chip. Never a colour, never bold.
- **Strength of a connection**: three small bars of which one, two or three are filled in `--muted`
  (the rest `--line`), with the word (strong, medium, weak) as the accessible name and tooltip.
  In the graph and on a page it is never the accent.
- **Compact input** (R41): the note editor's live preview in a field: `--well` fill, the focus mark,
  `--fs-text`, one line high when empty (40px in the instruction box, 32px elsewhere), growing to
  eight lines and scrolling beyond. Inline formatting only; the placeholder in `--faint`. The send
  button sits inside the field's right edge and is the view's primary button where the field is the
  focal element.
- **Side panels and the peek**: a panel has a 28px header (its title at `--fs-ui-xs`, muted) and
  scrolls by itself. The peek slides over the right side of the view at 480px (the full width below
  900px) with its own close button.
- **Collections** (R40): one quiet toolbar (layout switch, sort, filter, group, columns; active
  conditions as removable chips) over the items. Table: 32px rows, headers at `--fs-ui-xs` muted
  regular, no zebra, `--line-soft` under the header only, the first column (the item's name with its
  kind dot) in `--text` and the others in `--muted` until edited; group headings at medium with the
  count in `--faint`. Cards: `--card` fill, `--radius-s`, the name at medium, up to four properties
  below in `--muted`, 240px wide in a wrapping grid. A click opens the peek; Enter on a focused row
  does the same; a double click or Ctrl+Enter opens the page.
- **Canvas cards**: `--card` fill, `--radius-s`, a `--line` border that takes the card's colour;
  resize handles and connection points appear on hover and selection; the grid is `--line-soft` dots.
- **Dialogs and "Find or ask"**: on `--scrim`, close with Escape, return focus to the opener. Find or
  ask (Ctrl+K) lists results under kind headings (`--fs-ui-xs`, muted) with the kind dot before each
  name, at most six a group, topics among them, an excerpt for a match in the text (not the idea's
  source), places under "Go to" once something is typed, "New note" when nothing has that name, and
  always last "Ask Engram: <what was typed>". Empty, it shows what was opened recently.
- **Put on a board**: a page's header button, beside "Show in folder", opens a dialog that picks a
  board or makes one.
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

## Information architecture
What the second brain holds, and how it is reached. Requirements: SPEC R37 to R40.

| Kind | It is | Known from | Reached by |
|---|---|---|---|
| Source | A book, chapter, article, talk or pasted text that was added | `type: source` | Sources; the source line of each of its ideas |
| Idea | One insight, with examples and action steps | `type: idea` | Ideas; its source's page; topics; connections |
| Concept | What several ideas share | `type: concept` | An idea's connections; Ideas grouped by concept; Find or ask |
| Question | Something asked, with its answer or still open | `type: question` | Home (open ones); Notes; Find or ask |
| Note | The owner's own writing | no `type` | Notes |
| Journal entry | A day's jottings | `type: journal` | The capture line on Home, Ctrl+D; Notes grouped by month |
| Board | A canvas for thinking with cards | a `.canvas` file | Boards; "On boards" of each item shown on one |
| Topic | A tag; nests with `/` | tags of any item | Topics; every tag pill |
| Connection | A link between two items with a relation and a strength | a line under "Connections" | The connections of each end; the graph |

- **Rail** (the only navigation): Home, Assistant, Sources, Ideas, Topics, Action steps, Notes,
  Boards, Graph;
  apart: History, Health, Settings. Sources, Ideas, Notes and Boards open the collection of that
  kind; Topics opens the topic tree; an item opens as its page in the same place, with a step back
  (Alt+Left) to where it was opened from. Concepts and questions have no rail entry: there are few
  of them and they are reached from ideas, from Home and by finding.
- **Find or ask** (Ctrl+K, a field in the top bar): by name, alias or text across all kinds, or
  hand the words to the Assistant. It also searches the library (the full texts of sources), apart
  from notes and ideas; a passage opens the reading copy there.
- **Folders are not shown.** Where a file lies is the last row of a page's Details and a property
  the Notes collection can group by. New items are written where their kind lives (`Sources/`,
  `Ideas/`, `Concepts/`, `Questions/`, `Notes/`, `Journal/`, `Boards/`); nothing asks where to file.
- **The top bar** carries the app name, Find or ask and the window controls. It names no folder:
  there is one second brain.
- **Two things at once**: the side peek. A link's menu, a collection row and a board card open an
  item there.

## Pages
Every page of an item is the one note surface (title, text in the readable column, three modes)
with the page header above and the kind's own sections below the text. A section is a muted label
at `--fs-ui-xs` over its list; an empty section is not drawn, except the one the page exists for,
which shows its empty sentence. The connections panel on the right holds what is common to all
kinds (linked from, unlinked mentions, outline, on boards); below 1100px it is closed and opens
over the content.

- **First run.** One glass card, centred. An `--fs-h2` heading "Where should your second brain
  live?", one sentence (plain Markdown files in one folder, yours to open with any editor), the
  proposed location as a path in `--mono` with a quiet "Choose another folder", and the primary
  button "Start". Nothing else: no list, no second choice. Error (the folder cannot be written):
  the reason under the path. After it: Home.
- **Home.** One column, 700px, on the pane's left edge. Top: a line with today's date (muted) and
  the heading "Home". Then, in this order, only the sections that have something: "Waiting for
  you" (reviews to decide and questions the Assistant asked; each a row with its request and one
  button); "Learned lately" (one entry per request that added knowledge: the source's title at
  medium, a muted line "5 new ideas, 2 added to existing notes, 7 connections", when, Undo on
  hover and on the newest); "Worth revisiting" (up to five idea titles with their source in
  muted); "Open questions". Last: the capture line "Jot something down" (compact input), which
  adds to today's journal entry and confirms with a toast that links to it. Empty (nothing learned
  yet): one sentence and the primary button "Add a source"; the capture line stays. Loading:
  skeleton rows per section.
- **Source page.** Details line: author, kind, date added. Text: the summary. Then "Ideas from
  this source": the ranked list, the page's reason to exist: each row an idea title at medium, the
  "High" chip where it applies, its topics as pills and the number of its connections in faint; low
  ones follow the high ones. Then "What this changed": the same account as on Home for this source
  (new ideas, additions to existing notes with their names, concepts created, connections), with
  "Undo this source" as a quiet button that leads to the request in History. Empty: "No ideas were kept from this source" and
  "Add ideas from it" (hands the source to the Assistant). After the ideas, "References it cites";
  last "In the library": the full text, read, and "Open the original". A reading copy always opens in
  reading mode.
- **Idea page.** Details line: source (a chip that opens the source), importance (changed in
  place), date, topics as pills. Text: the idea in the owner's words, then "Examples" as the note
  carries it. Then "Action steps" (a state select, the words changed on click, origin and passage in
  muted, a field to add one) and "Evidence" (kind in muted, words, passage); in write and read mode
  the page draws these from the note instead of the text, source mode shows the lines. Then
  "Connections": grouped by relation (Supports, Contradicts, Example of, Applies to; then Concepts),
  each row the other item's name with its kind dot, the strength bars, and under it the sentence
  around the link in muted; connections coming in from other ideas are listed in the same groups,
  marked "from". Then "Related ideas" (same concepts or wording, not yet connected), each with
  "Connect" on hover. Empty connections: "Not connected to anything yet" and "Suggest connections".
- **Concept page.** Text: what the concept is. Then "Ideas that share it": idea titles at medium
  with their source in muted, grouped by source when there are more than eight. Then "Related
  concepts" (those that share ideas with it).
- **Question page.** The question is the title. Open: the primary button "Ask Engram" and nothing
  below. Answered: the answer as the text, then "Notes used" with kind dots.
- **Note and journal entry.** The text. A journal entry's title is its date written out; the
  capture lines of the day are its list.
- **Topics.** The topic tree fills the pane: names with the count in faint, nested by `/`,
  expanded on demand, sorted by name or count. Rename and merge on hover and in the row's menu.
  Empty: "Topics appear when notes carry tags."
- **Topic page.** Title: the topic's name, its parents as a quiet path above it. Under it the
  nested topics as chips with counts. Then the topic's collection: everything under the topic,
  grouped by kind with ideas first, in the arrangement last used.
- **Briefing.** One reading column: main ideas (title, chips of its sources, first sentence), then
  "Do next", "Planned", "Done", "Open questions", "Contradictions", evidence by kind and, only when
  no idea answers, passages of the sources. Reached from a topic page and from Find or ask ("Brief
  me on", offered for two words or more).
- **Tidy up** (on Health). One card: a button that looks, then one row per proposal with its reason,
  an accept button and "Leave as it is"; an accepted row says "Done" with "Show and undo".
- **Note and journal entry as a source.** Under the text: "Ideas from this" when there are any, and
  a quiet "Extract ideas".
- **Add a source** also has "Kind of source" (told from the source unless chosen), a collapsed list
  of sections when there is more than one, and the pasted text beside a chosen file.
- **Action steps.** One column of rows. A segmented choice (Action steps, Evidence) and filters:
  topic, state (planned and suggested by default), origin, or kind. A row: the state select or the
  kind, the words, then origin, idea, sources and passage, and in faint why it stands this high. A
  topic page leads here with its topic chosen.
- **Sources, Ideas, Notes, Boards.** The collection of the kind. Defaults: Sources as a table
  (name, author, kind, added, ideas) sorted by date added, newest first; Ideas as a table (name,
  importance, source, topics, added) sorted by importance then date; Notes as a table (name,
  topics, changed) with journal entries under a "Journal" group; Boards as cards. The view's title
  is the kind's name at `--fs-ui-m` with the count in faint beside it. Empty: one sentence and the
  action that makes the first item ("Add a source"; for Ideas the same; "New note"; "New board").
- **Board.** The canvas edge to edge, its name in the pane's header. Cards that show an item carry
  the kind dot before the title; a double click opens the item in the peek.

## What each view is for
The focal element is the only thing in the view that may use semibold or the accent fill; when it is
not text, it is focal by size and position.

| View | It is for | Focal element | Recedes |
|---|---|---|---|
| First run | Saying where the second brain lives, once | "Start" as the primary button under the `--fs-h2` heading | The path, "Choose another folder" |
| Home | Seeing what needs me and what my second brain took in | The first section that has something: "Waiting for you", else "Learned lately" (titles at medium); empty: "Add a source" | Dates, counts, Undo (hover reveal), the capture line |
| Assistant | Saying what should be done and seeing it done | The instruction box (40px, `--fs-ui-m`), then the newest request | Earlier requests, their details until opened |
| Sources, Ideas, Notes, Boards (collections) | Finding and comparing the items of a kind | The items; the name column | Title and count, the toolbar, column headers, group counts |
| Source page | Seeing what a source gave me | The ranked ideas (titles at medium) under the title | Details line, "What this changed", full text |
| Idea page | Understanding one idea and where it leads | The idea's own text; the title is the only semibold UI text | Details line, strength bars, contexts, related ideas |
| Action steps | Deciding what to do next | The words of the rows | Filters, origin, links, reasons |
| Concept page | Seeing which ideas meet in a concept | The ideas that share it | Sources of those ideas, related concepts |
| Question page | Getting or reading an answer | Open: "Ask Engram"; answered: the answer's text | Notes used |
| Note, journal entry (live preview, reading) | Reading and writing | The text; the title is the only semibold UI text | Mode switch, save state, actions (hover reveal), Details |
| Note (source mode) | Seeing the exact Markdown | The text in `--mono` | The same |
| Topics | Finding knowledge by topic | The topic tree | Counts in `--faint`, rename and merge (hover reveal), sort |
| Topic page | Seeing everything about a topic | The items, grouped by kind | Parent path, nested topic chips, toolbar |
| Connections panel | Seeing what an item touches | The contexts (the sentence around each link) | Section labels (`--fs-ui-xs`, muted), counts |
| Board | Arranging ideas in space | The cards | Toolbar (quiet, bottom centre), handles and connection points (hover reveal), grid |
| Graph | Seeing the shape of what I know | The graph, edge to edge | Filters and groups in a panel that opens on demand; the legend |
| Add a source | Handing over a text | The drop and paste area, then the primary button | The instruction field, options |
| Review | Deciding which ideas to keep | The ranked ideas, each title at medium; "Save" as the primary button | Reasons, links, strengths until an idea is opened; the topic in one field (a new one with its reason and "Leave it out"), steps with their origin and evidence with its kind under each idea, edited when opened |
| Health | Fixing what is broken | The findings, grouped; each fix action on its row | Totals |
| History | Seeing and undoing what changed | The newest requests; Undo visible on the newest and on hover for the rest | Who, when (`--fs-ui-xs`, muted) |
| Settings | Changing one setting | The fields in one column | Explanations in `--muted` under each field; the location with "Show in folder" and "Move" as quiet buttons |
| Models | Seeing what each task runs on | The task-to-preset table | Preset editing until opened |
| Find or ask | Getting to an item by name, or asking | The input and the first result (tinted) | Kind headings, sources of ideas in `--faint`, hints |
| Rail | Moving between the parts of the second brain | The current entry (tinted, medium) | Every other entry (`--muted`) |

## Checks
- Mechanical (SPEC AC31, `pnpm test presentation`): sizes and weights only through the tokens above,
  no colour value outside the token file, no size, weight or colour literal in component code, no em
  dash and never the word "vault" in text the app shows. The shared Models page (`src/agent-kit/`) is styled only through its
  `--ak` variables, which map to these tokens, and is outside the check.
- By review (SPEC AC38): an independent reviewer compares screenshots of every view and state with
  this document, above all the focal-element table and the left edges.

## Not covered
No light theme yet: every colour is a role in one token block so that a second block is all a light
theme needs, but none is written or tested. No mobile or touch layout. The minimum window is 860x560;
at that size the rail shows icons only, and both side panels are closed by default and open over
the content.
