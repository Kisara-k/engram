# Design

Visual direction and the presentation system of the UI. Colours, corners, borders, controls and
spacing come from the shared library theme-kit (`src/theme-kit/`, a copy, never edited here); its
values are `--t-*` (the owner's look) and `--ui-*` (the controls). What Engram needs beside them is
`--app-*` in `src/design/tokens.css`. This file says what they are for and when each may be
used. Behaviour requirements are in [SPEC.md](SPEC.md) (R34 points here).

## Direction
Engram is the owner's second brain: one place that holds what they know, shown as knowledge. It is
not a file manager, and no screen is organised around folders or files (the interface never says
"vault"). The references below are a quarry for design ideas and for features that serve that
(history: `2026-12-22-references-are-a-quarry`), none a template:

- The owner's standalone `image-translate` page: dark, tinted glass. One deep green-charcoal backdrop
  with soft radial light, and frosted panels (the kit's `card flush`: translucent fill, hairline border,
  and `.glass`, a 16px blur, on those that lie over content;
  soft shadow, faint top sheen) floating on it. This is the look Engram starts with
  (`theme-kit.json`); the owner can change all of it, light mode included, in Settings, Appearance.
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
Two families: UI and note text in Segoe UI Variable Text; code and source mode in the kit's
`--ui-font-mono` (Cascadia Mono). The owner can choose another font and text size in Settings, Appearance. Sizes are
tokens; no other size appears in a style sheet or a component. The sizes below are at text size 100%.

| Token | Size / line height | Used for |
|---|---|---|
| `--ui-text-sm` | 12px / 16px | Metadata, counts, timestamps, column headers, section labels of side panels, keyboard hints |
| `--ui-text-md` | 13px / 20px | The default for the UI: rows, rail and tree items, buttons, fields, menus, table cells, card text in lists |
| `--ui-text-lg` | 15px / 22px | The app's name, an idea's title in a review, the instruction box, the "Find or ask" input |
| `--ui-title-page` | 22px, semibold | The title of a view, Home and first run included |
| `--ui-title-section` | 17px, semibold | Dialog titles |
| `--ui-title-card` | 13px, semibold | The title of a card and of a group in Settings |
| `--ui-text-base` | 14px / 20px | Inside note text only: the details line and property strip, tag pills, footnotes, captions, code (0.875 of the text size) |
| `--app-text-note` | 16px / 1.5 | Note text in live preview and reading mode, text cards on a canvas, the Assistant's answers |
| `--app-text-h6` to `--app-text-h1` | 16, 17, 19, 21, 23, 26px / 1.25 | Headings in note text (Obsidian's ratios 1, 1.076, 1.188, 1.318, 1.462, 1.618 of 16px). `--app-text-h1` is also the note title |

Note text sits in a centred column of at most 700px (`--app-measure`), with 1em between paragraphs and
2em above a heading (1.25em above h4 to h6). Source mode uses `--ui-font-mono` at 14px in the same column.
Tables, code blocks and canvases embedded in a note may grow to the pane's width and scroll sideways
inside themselves; they never widen the column.

### Weights
Three, as tokens. No other weight appears anywhere.

| Token | Weight | Allowed for |
|---|---|---|
| `--app-weight-regular` | 400 | Everything unless named below: note text, every label, row, rail and tree item, button, field, menu item, table cell, column header, pill, count, metadata |
| `--ui-weight-medium` | 500 | The label of the current item in a navigation (the current rail item, the open topic in the tree, the chosen layout); the label of the primary button; the heading of a group in a collection; headings h4 to h6 in note text; the title of an idea or a card where a list is a list of titled things |
| `--ui-weight-semibold` | 600 | The author's own `**bold**`; headings h1 to h3 and the note title; the titles of views, dialogs and cards, through the kit's title roles; the one focal element of a view when that element is text (table below) |

Never semibold: labels (also the quiet label over a list or a side panel), rows, buttons, tabs, column headers, pills, counts. Hierarchy between UI
elements comes from size, colour role and space, in that order, before weight. Italic is for the
author's emphasis and for nothing in the UI. No capitals-only labels, no letter-spacing changes
except -0.01em on `--app-text-h1` and `--app-text-h2`.

## Space and edges
Steps: `--ui-space-3xs` 2px, `2xs` 4px, `xs` 6px, `sm` 8px, `md` 10px, `lg` 12px, `xl` 16px, `2xl` 24px,
`3xl` 32px, and `--app-space-4xl` 48px. No other distance for padding, margin or gap.
These are the comfortable values; with Density on compact the kit makes each about three quarters. What must not shrink
with them (icons, list numbers, the board's handles and grips) has a size of its own.

- **One left edge per pane**: text starts `--app-edge` (16px) from the pane's border, in the header, in
  every row and in the empty state alike. Rows that highlight on hover reach 8px from the border and
  pad 8px, so their text still sits on the edge. Nested tree levels add 16px each.
- Panes are separated by 12px of backdrop; inside a pane, groups are separated by 24px and items of
  a group by 2 to 8px. Lines between rows are not drawn; `--t-line` separates only a header from
  its body and columns of a table header.
- Heights: `--app-topbar-height` 48px, `--ui-control-height` 30px (buttons, fields, table rows), `--ui-control-height-sm`
  26px (small buttons), `--app-row-height` 28px (rows of the rail, menus and properties); compact 40, 26, 22 and 24px.
- Corners follow Settings: `--ui-panel-radius` panels, `--ui-popover-radius` dialogs and menus,
  `--ui-field-radius` fields, `--ui-button-radius` buttons, `--t-radius-sm` cards of a grid or a board, `--ui-row-radius`
  rows, `--app-radius-inline` code and marks in text, `--ui-pill-radius` pills.

## Colour roles
Every colour in a style sheet is a token; raw colour values exist only in `src/design/tokens.css`
(checked by `presentation.test.ts`), each with a second value for light surfaces.

**From the owner's settings** (`--t-*`, made by theme-kit from mode, accent and background colour):

| Role | Token |
|---|---|
| Window, panels, menus and dialogs | `--t-bg`, `--t-panel` (`--t-panel-solid`), `--ui-popover-bg` |
| Text, secondary, tertiary | `--t-text`, `--t-text-2`, `--t-text-3` |
| Accent for text and marks; filled; its tint | `--t-accent-text`; `--t-accent` with `--t-on-accent`; `--t-accent-subtle` |
| Dividers | `--t-line` |
| Edge of a panel, card or box; of a field; of a button | `--ui-panel-border-color`; `--ui-field-border-color`; `--ui-button-border-color` (each follows its border setting) |
| Fills of controls and rows | `--t-raised`, `--t-raised-hover`, `--ui-hover-bg-soft`, `--ui-field-bg` |
| Errors and deleting; needs attention; done or added; neutral news | `--ui-danger`, `--ui-warning`, `--ui-success`, `--ui-info`, each with a `-subtle` fill. Their values are the first lines of the kit's `tokens.css` |

**Engram's own** (`--app-*`), because they carry a meaning that is not the accent's:

| Role | Token | Hues |
|---|---|---|
| Kinds (a dot only) | `--app-kind-*` | idea takes the accent; source amber, concept violet, question rose, journal blue, note grey, board cyan, the owner's own kinds lime, missing dim grey |
| Callouts (left bar, icon, 6% tint) | `--app-callout-*` | tip cyan, question amber, example violet, quote grey; note and info, success, warning, danger and bug take the status tokens |
| Canvas presets 1 to 6 | `--app-canvas-1` to `--app-canvas-6` | red, orange, yellow, green, cyan, purple |
| Author's highlight (`==text==`), text selection | `--app-highlight`, `--app-selection` | amber; accent |
| Code | `--app-code-*` | five low-saturation hues |

**One accent.** The accent marks exactly four things: links, tags, the selected or open item, and the
primary action. Status colours appear only on a status. Kind, callout and canvas colours are the
author's content, not UI emphasis: a type is an 8px dot (the kit's `.dot`), a callout a 3px bar with its icon and a 6%
tint, a canvas colour a card's border and a 10% tint. A tag is never coloured per tag.

Text roles: `--t-text` for content and the current item; `--t-text-2` for labels, unselected
navigation, secondary columns and metadata; `--t-text-3` for hints, placeholders, disabled items and
syntax marks in the editor, never for text a task depends on.

Transparency, animations and contrast follow Settings, which follow Windows until changed. No style
sheet names a duration of its own: `--ui-duration*` is nothing while animations are off.

## Cascade
`src/design/index.css` sets the order `base, ui-kit, app, theme, user`. Every rule of the app is in
`base` (resets the kit may override) or `app`. Outside the layers, because the styles they answer are
too: the CodeMirror rules at the end of `editor.css`.

## Components
The kit's values and classes are used as they are: no `--ui-*` or `--t-*` token gets a value for the whole
app, and no rule restyles a kit class everywhere (history: `2026-12-24-library-values`). Controls: `Select`, `Combobox`, `ToggleBar`, `NumberField`, `Slider`,
`DateField`, `TimeField`, the colour picker, checkbox, switch, tooltips and toasts. Nothing drawn by
the browser is left. Engram's own, where the kit has no counterpart, on the kit's tokens: `Menu`
(anchored) and the board's menu at a point, `Dialog`, `SuggestInput` (free text with known words to
choose from), the number field of a property (any precision, saved once), and the date and time pair.

A change made with one click says so in a notification with Undo (`undoing(request)` or `undoWith(...)` in
`features/history/undo.ts`) instead of asking first; lists of changes use the kit's `<UndoButton>`.

- **From the kit, used as it is**: `<WindowControls>`, `<SearchField>`, `kbd`, `.brand`, `.dot` (coloured by kind),
  `.truncate`, `.with-mark` (a dot, icon or checkbox before text that may wrap), `.notice`, `.progress-bar`, `.spin`, `.hint`.
- **Own on purpose**: the empty state (`.state`: on the pane's left edge, no illustration), skeletons, `.pill`, the rail,
  quiet key names in the board's menus.

- **Buttons**: `btn primary` (at most one per view, accent fill), `btn` (secondary, control fill),
  `btn ghost` (text only until hover), `btn ghost icon` (a tooltip and an accessible name). Hover and
  pressed are fills.
- **Fields**: one box, `.input`; the focus mark is the kit's. A field with `quiet` shows its box only
  on hover or focus.
- **Pills**: tags and aliases. `--ui-text-base` in note text, `--ui-text-sm` in the UI; `--t-accent-text` text on
  `--t-accent-subtle`, no border, `--ui-pill-radius`, padding 2px 8px. A removable pill shows its remove
  button on hover or focus. Note references and types use a quiet chip (muted text, control fill,
  the type dot), not a pill.
- **Selection and the open item**: `--t-accent-subtle` background, `--t-text` label at medium. No border,
  no bar. Hover is `--t-raised`.
- **Hover reveal**: secondary controls of a row, a card, a property, a heading or a table column
  (rename, remove, more, drag handle, fold) are hidden until the pointer is over the item or focus is
  inside it. They keep their place in the layout, so nothing moves when they appear, and stay
  reachable by Tab. The one action a view exists for is never hidden.
- **Focus**: every control shows the kit's mark (`--ui-focus-line`) on `:focus-visible`; a composite
  field shows it on its own edge. Never removed without a replacement.
- **Rail**: the one navigation, on the left of the window, 200px (48px with icons only below
  1100px, the name as a tooltip). Rows of 28px at `--ui-text-md`, regular, `--t-text-2`;
  the current one tinted, `--t-text`, medium. Two groups 24px apart: Home, Assistant, Sources, Ideas,
  Topics, Action steps, Decisions, Notes, Boards, Graph; then History, Health, Settings at the bottom. In the narrow rail
  the name shows beside the icon on hover and keyboard focus. "Add a source" is a
  soft button above the first group (the primary button of Home and of Add a source itself). Counts
  are not shown in the rail.
- **Page header**: in the readable column. A quiet line above the title with the kind chip (the
  kind's dot and name, muted); the title (`--app-text-h1`, the only semibold UI text of a page); under it
  the **details line**: the few properties that mean something for the kind, as values with a muted
  name before each, in one wrapping line at `--ui-text-base`, each changed in place on click or Enter
  with the input of its type. Everything else a note carries is in the property strip, folded under
  "Details" at the end of that line, with the file's place in the folder as its last, faint row.
- **Property strip**: one row per property: the name in `--t-text-2` at `--ui-text-base` in a 120px column,
  the value beside it with an input that fits its type and no visible box until hover or focus.
  Empty values show "Empty" in `--t-text-3`. "Add property" is a quiet button revealed with the strip's
  hover or focus.
- **Importance**: shown by order first (ranked lists put high above low), and by a quiet chip that
  reads "High" (muted text, control fill). Low shows no chip. Never a colour, never bold.
- **Strength of a connection**: three small bars of which one, two or three are filled in `--t-text-2`
  (the rest `--ui-panel-border-color`), with the word (strong, medium, weak) as the accessible name and tooltip.
  In the graph and on a page it is never the accent.
- **Compact input** (R41): the note editor's live preview in a field: `--ui-field-bg` fill, the focus mark,
  `--app-text-note`, one line high when empty (40px in the instruction box, 32px elsewhere), growing to
  eight lines and scrolling beyond. Inline formatting only; the placeholder in `--t-text-3`. The send
  button sits inside the field's right edge and is the view's primary button where the field is the
  focal element.
- **Side panels and the peek**: a panel has a 28px header (its title at `--ui-text-sm`, muted) and
  scrolls by itself. The peek slides over the right side of the view at 480px (the full width below
  900px) with its own close button.
- **Collections** (R40): one quiet toolbar (layout switch, sort, filter, group, columns; active
  conditions as removable chips) over the items. Table: 32px rows, headers at `--ui-text-sm` muted
  regular, no zebra, `--t-line` under the header only, the first column (the item's name with its
  kind dot) in `--t-text` and the others in `--t-text-2` until edited; group headings at medium with the
  count in `--t-text-3`. Cards: `--app-card-bg` fill, `--t-radius-sm`, the name at medium, up to four properties
  below in `--t-text-2`, 240px wide in a wrapping grid. A click opens the peek; Enter on a focused row
  does the same; a double click or Ctrl+Enter opens the page.
- **Quick filters**: a row of toggle chips under the toolbar with the usual cuts of the kind ("High",
  "Several sources", "Without topic"). They add to the filters, which stay for everything else.
- **Selection bar**: a dot before each row or card picks it (revealed by hover, focus or once something is
  picked); Space, Shift+arrows, Ctrl+A and Escape do the same. While something is picked a bar says "3 selected"
  and offers Topic, Importance, Property, Connect to, Put on a board, Move to trash and Clear. The
  result is one toast with one Undo.
- **Topic menu**: Rename (F2), Merge into another topic, Nest under another topic; dragging a topic onto
  another nests it. Each opens the same dialog, which lists what changes before its button does it.
  Topics that look the same are a quiet line above the tree with "Merge" and "Not the same".
- **An offer** (an idea at hand, one worth revisiting, a suggested connection): the item's name, the reason
  in `--t-text-2` under it, and a quiet way to decline. At most three at once, five for connections asked for. No count of what is
  due, no red, no streak.
- **Canvas cards**: `--app-card-bg` fill, `--t-radius-sm`, a `--ui-panel-border-color` border that takes the card's colour;
  resize handles and connection points appear on hover and selection; the grid is `--t-line` dots.
- **Dialogs and "Find or ask"**: on `--ui-backdrop`, close with Escape, return focus to the opener. Find or
  ask (Ctrl+K) lists the best six results without a heading, then the rest under kind headings
  (`--ui-text-sm`, muted), at most six a group, the texts of sources after the owner's own, then places and
  actions, "New note" when nothing has that name, and always last "Ask Engram: <what was typed>". Each has its
  kind dot and one line that says why it matched, the words marked. Chips above the list narrow it to one
  kind (Tab, or typed as `idea: sleep`). Ctrl+Enter opens beside the page. Empty, it shows what was opened
  lately, what changed lately and the actions.
- **Put on a board**: a page's header button, beside "Show in folder", opens a dialog that picks a
  board or makes one.
- **Menus and the link preview**: glass, `--t-radius-sm`, 13px rows of 28px; the preview shows the
  note's first 1,200 characters rendered, 360px wide.

### States
Every view that loads data has all four, built from the shared components in `src/design/ui.tsx`:

| State | Shows |
|---|---|
| Loading | Skeleton rows or blocks in the shape of the content after 150ms (nothing before, so fast loads do not flash); never a blank pane, never a spinner alone |
| Empty | One sentence saying what belongs here and one action that makes the first item; `--t-text-2`, on the pane's left edge, near the top, no illustration |
| Error | What failed in the user's words, the reason from the app, and a way on (retry, open in source mode, undo), as the kit's `notice danger` |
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

- **Rail** (the only navigation): Home, Assistant, Sources, Ideas, Topics, Action steps, Decisions,
  Notes, Boards, Graph;
  apart: History, Health, Settings. Sources, Ideas, Notes and Boards open the collection of that
  kind; Topics opens the topic tree; an item opens as its page in the same place, with a step back
  and forward (Alt+Left, Alt+Right, the mouse's side buttons) that keeps the scroll place and the row. Concepts and questions have no rail entry: there are few
  of them and they are reached from ideas, from Home and by finding.
- **The owner's own kinds** (Settings, Kinds) stand after Ideas in the rail, each opening its
  collection, and are drawn like ideas everywhere: page, collection, review, topics, graph.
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
at `--ui-text-sm` over its list; an empty section is not drawn, except the one the page exists for,
which shows its empty sentence. The connections panel on the right holds what is common to all
kinds (linked from, unlinked mentions, outline, on boards); below 1100px it is closed and opens
over the content.

- **First run.** One glass card, centred. A page title "Where should your second brain
  live?", one sentence (plain Markdown files in one folder, yours to open with any editor), the
  proposed location as a path in `--ui-font-mono` with a quiet "Choose another folder", and the primary
  button "Start". Nothing else: no list, no second choice. Error (the folder cannot be written):
  the reason under the path. After it: Home.
- **Home.** One column, 700px, on the pane's left edge. Top: a line with today's date (muted) and
  the heading "Home". Then, in this order, only the sections that have something: "Waiting for
  you" (reviews to decide and questions the Assistant asked; each a row with its request and one
  button); "How did it turn out?" (one decision due); "What you are trying" (up to three planned steps, one
  of them with "Did it work?" and Worked, Didn't, Not yet, Drop); "Continue reading" (up to three, with how
  far); the card to recall an idea; "Worth revisiting" (up to three, each with its reason, "Seen" and "Less
  like this"); "Learned lately" (one entry per request that added knowledge: the source's title at
  medium, a muted line "5 new ideas, 2 added to existing notes, 7 connections", when, Undo on
  hover and on the newest; three, then "Show more"); "Open questions" (three). Last: the capture line "Jot something down" (compact input), which
  adds to today's journal entry and confirms with a toast that links to it. Empty (nothing learned
  yet): one sentence and the primary button "Add a source"; the capture line stays. Loading:
  skeleton rows per section.
- **Source page.** Details line: author, kind, date added. Text: the summary. Then "Read it" (the primary
  "Read the text" or "Continue reading", chapters with how far each was read). Then "Ideas from
  this source": the ranked list, the page's reason to exist: each row an idea title at medium, the
  "High" chip where it applies, its topics as pills and the number of its connections in faint; low
  ones follow the high ones. Then "What this changed": the same account as on Home for this source
  (new ideas, additions to existing notes with their names, concepts created, connections), with
  "Undo this source" ("Undo these 4 sources" when they were added together, which the entry also says) as a quiet button that leads to the request in History. Empty: "No ideas were kept from this source" and
  "Add ideas from it" (hands the source to the Assistant). After the ideas, "References it cites";
  last "In the library": the kept text, read: "Full text" for one, the chapters by name, in order,
  for several. "What was read" is folded: per section what it gave, with "Look deeper". A reading copy
  opens in the reading view.
- **Reading view.** The text in the readable column, one chapter at a time, with a "Chapter 3 of 12" menu,
  previous and next. Ideas taken from a passage stand beside it. Selected text gets a small bar: Highlight,
  Make an idea, Ask about this. A passage opened from an idea is lit for a moment, with "Back to where you were".
- **Decisions.** The question field with "Gather what I know", then the lists Open and Made. A decision:
  the options side by side as cards, each with For and Against ("Nothing noted." where empty), then where
  the notes disagree and what is missing, and last the owner's own choice. Nothing is marked as better.
- **Disagreements.** The two claims side by side, equal in weight, each with its passages; under them the
  ways to settle it.
- **Idea page.** An idea that was replaced says so first, with the newer one and "It still stands". Details
  line: source (a chip that opens the source), importance (changed in place), date, topics as pills, "Keep in
  mind". Text: the idea, then "Examples" as the note
  carries it. Then "In my words", or a quiet field to say it. Then "Action steps" (a state select, the words changed on click, origin and passage in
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
- **Briefing.** One reading column: "In short" (each sentence with chips of its ideas), then "Sources agree",
  "Sources disagree", "Only one source says", what is missing or weak, the steps (what to do, planned, done), evidence by kind and,
  only when no idea answers, passages of the sources. The notes' part shows at once, the joined text
  when it is written. "Keep as a note". Reached from a topic, a question, a source and from Find or ask
  ("Brief me on").
- **Assistant, a card.** The conversation stays in its card: earlier exchanges above, the newest answer
  as text while it is written, then what it rests on as chips, "What was searched" folded, and the reply field.
  A notice stands above an answer that rests on little; what is not from the notes is a callout.
- **Capture window.** 560x272, no frame, on top: one field, the clipboard's text as an offer, and two buttons
  with their keys, "Add as a source" (Ctrl+Enter) and the primary one for the journal (Enter). Escape hides it and keeps
  the text.
- **Tidy up** (on Health). One card: a button that looks, then one row per proposal with its reason,
  an accept button and "Leave as it is"; an accepted row says "Done" with "Show" and Undo.
- **Note and journal entry as a source.** Under the text: "Ideas from this" when there are any, and
  a quiet "Extract ideas".
- **Add a source.** One column: the drop area (any files, several at once, "Choose files"; it says
  that the formatted text is kept and not the file, and of a long source only the chapters read), one
  card per file, the pasted text as one more source, then the instruction. A card shows the file's
  name with its remove button and what was found: kind, words, sections and pictures, a title field,
  "Kind of source" (told from the source unless chosen) and a collapsed list of sections when there
  is more than one. While it is read it says so; a file that cannot be read shows why in its place.
  A file with several sources (a chat export) lists its conversations in a box that scrolls, with
  All, None and, above ten, a filter; then none is chosen at first. A chosen one opens its title,
  kind and sections with "Edit". With more than one source chosen, a switch "These are parts of one
  source" with a title field appears, and the primary button counts the sources.
- **Review.** Three groups: "Needs a look" with the reason on each row, "High importance", "Low importance".
  The current row is moved with J and K; Space ticks, H and L set the importance, E edits, Enter shows the
  passage beside it, Ctrl+Enter saves, Ctrl+Z takes back. "Show what X gains" draws the note with its new lines marked.
- **Review of several sources.** The summary is grouped by source (title, kind, author); each idea
  says which source it is from, and each question too. An idea that repeats one of another source
  names it and says that saving adds its source there; it has no place, kind or topic of its own.
  After saving, every source note is linked under "Source notes". One source shows none of this.
- **Action steps.** One column of rows. A segmented choice (Action steps, Evidence) and filters:
  topic, state (planned and suggested by default), origin, or kind. A row: the state select or the
  kind, the words, then origin, idea, sources and passage, and in faint why it stands this high. A
  topic page leads here with its topic chosen.
- **Sources, Ideas, Notes, Boards.** The collection of the kind. Defaults: Sources as a table
  (name, author, kind, added, ideas) sorted by date added, newest first; Ideas as a table (name,
  importance, source, topics, added) sorted by importance then date; Notes as a table (name,
  topics, changed) with journal entries under a "Journal" group; Boards as cards. The view's title
  is the kind's name with the count in faint beside it. Empty: one sentence and the
  action that makes the first item ("Add a source"; for Ideas the same; "New note"; "New board").
- **Board.** The canvas edge to edge, its name in the pane's header. Cards that show an item carry
  the kind dot before the title; a double click opens the item in the peek. A new card takes the
  nearest free place in view, clear of the other cards and the toolbar; with no room left there, the
  board moves to it.

## What each view is for
The focal element is the only thing in the view that may use semibold or the accent fill; when it is
not text, it is focal by size and position.

| View | It is for | Focal element | Recedes |
|---|---|---|---|
| First run | Saying where the second brain lives, once | "Start" as the primary button under the page title | The path, "Choose another folder" |
| Home | Seeing what needs me and what my second brain took in | The first section that has something (titles at medium); empty: "Add a source" | Dates, counts, Undo (hover reveal), the capture line |
| Assistant | Saying what should be done and seeing it done | The instruction box (40px, `--ui-text-lg`), then the newest request | Earlier requests, their details until opened |
| Sources, Ideas, Notes, Boards (collections) | Finding and comparing the items of a kind | The items; the name column | Title and count, the toolbar, column headers, group counts |
| Source page | Seeing what a source gave me | The ranked ideas (titles at medium) under the title | Details line, "What this changed", full text |
| Idea page | Understanding one idea and where it leads | The idea's own text; the title is the only semibold UI text | Details line, strength bars, contexts, related ideas |
| Reading view | Reading a source | The text | Chapter menu, ideas beside it |
| Decisions, a decision | Weighing what I know | The question field; the options | Passages, "Look again" |
| Disagreements | Settling two claims | The two claims | Their passages, the outcomes |
| Capture window | Catching one thought | The field | The offer, the hints |
| Action steps | Deciding what to do next | The words of the rows | Filters, origin, links, reasons |
| Concept page | Seeing which ideas meet in a concept | The ideas that share it | Sources of those ideas, related concepts |
| Question page | Getting or reading an answer | Open: "Ask Engram"; answered: the answer's text | Notes used |
| Note, journal entry (live preview, reading) | Reading and writing | The text; the title is the only semibold UI text | Mode switch, save state, actions (hover reveal), Details |
| Note (source mode) | Seeing the exact Markdown | The text in `--ui-font-mono` | The same |
| Topics | Finding knowledge by topic | The topic tree | Counts in `--t-text-3`, rename and merge (hover reveal), sort |
| Topic page | Seeing everything about a topic | The items, grouped by kind | Parent path, nested topic chips, toolbar |
| Connections panel | Seeing what an item touches | The contexts (the sentence around each link) | Section labels (`--ui-text-sm`, muted), counts |
| Board | Arranging ideas in space | The cards | Toolbar (quiet, bottom centre), handles and connection points (hover reveal), grid |
| Graph | Seeing the shape of what I know | The graph, edge to edge | Filters and groups in a panel that opens on demand; the legend |
| Add a source | Handing over a text | The drop and paste area, then the primary button | The instruction field, options |
| Review | Deciding which ideas to keep | The ranked ideas, each title at medium; "Save" as the primary button | Reasons, links, strengths until an idea is opened; the topic in one field (a new one with its reason and "Leave it out"), steps with their origin and evidence with its kind under each idea, edited when opened |
| Health | Fixing what is broken | The findings, grouped; each fix action on its row | Totals |
| History | Seeing and undoing what changed | The newest requests; Undo visible on the newest and on hover for the rest | Who, when (`--ui-text-sm`, muted) |
| Settings | Changing one setting | The fields in one column | Explanations in `--t-text-2` under each field; the location with "Show in folder" and "Move" as quiet buttons |
| Models | Choosing what each task runs on | The library's page, the same in every app | |
| Find or ask | Getting to an item by name, or asking | The input and the first result (tinted) | Kind chips and headings, why it matched, hints |
| Rail | Moving between the parts of the second brain | The current entry (tinted, medium) | Every other entry (`--t-text-2`) |

## Checks
- Mechanical (SPEC AC31, `pnpm test presentation`): sizes, weights and durations only through the tokens above, every
  rule inside its layer,
  no colour value outside the token file, no size, weight or colour literal in component code, no em
  dash and never the word "vault" in text the app shows. The shared Models page (`src/agent-kit/`) is a copy with
  its own style and is outside the check; `features/models/models.css` says only where it sits.
- By review (SPEC AC38): an independent reviewer compares screenshots of every view and state with
  this document, above all the focal-element table and the left edges.

## Not covered
No mobile or touch layout. The minimum window is 860x560 at zoom 100% (at 150% that leaves 573x373 for the layout);
at that size the rail shows icons only, and both side panels are closed by default and open over
the content.
