---
status: active
milestone: M5
updated: 2026-12-22
---

# M5: the second brain

Covers R28-R30, R32-R35, R37-R41, the 2026-12-22 refinements of R1-R8, R16, R17, R20, R23, N3 and
N6, and AC24-AC27, AC29-AC33, AC35-AC39 and AC42-AC49 of [../SPEC.md](../SPEC.md). Look, information
architecture and page designs: [../DESIGN.md](../DESIGN.md). Facts about the reference apps:
`C:\Dev\Agentic\Reports\second-brain-apps-research.md` (marked there as verified or not).

First written against `fbdaa60`. **Revised on 2026-12-22 against `db34404`** after the owner's
correction (Engram is a second brain, not vault management; one tracked location; the reference
apps only as a quarry) and the owner's addition of the same day (live preview also where messages
are typed). Everything after wave 1 is replanned here; what was running is kept (table "What the
running work becomes").

## The correction in one paragraph
The first plan copied Obsidian's shell: vault items, a file tree as navigation, a screen to create
and open vaults, table views as `.base` files, tabs, a quick switcher over files, a templates
folder. The owner wants a second brain: one place that holds what they know, organised and shown as
knowledge. So: one location set once; kinds (source, idea, concept, question, note, journal entry,
board) with a page made for each; navigation by Home, Sources, Ideas, Topics, Notes and Boards;
built-in collections per kind instead of view files; and what "Add a source" and the Assistant
write lands in exactly these kinds. Markdown files in a folder stay the storage and stay readable
by Obsidian; that is how it is kept, not what it is.

## Context

Verified in the code at `fbdaa60` unless marked.
- One note surface does not exist: `features/notes/Editor.tsx` is a CodeMirror 6 source editor and
  `design/Markdown.tsx` a separate `react-markdown` reading view, switched in `NoteView.tsx`
  (`mode: "edit" | "read"`). The reading view knows GFM, wikilinks and tags only.
- `markdown.rs` reads frontmatter with a hand-written subset (`FmValue::Scalar | List`, strings
  only); `index.rs` keeps `kind` (from `type`), `tags`, `aliases` and drops the rest. Links carry
  `heading` but no block; block ids are not indexed.
- `vault::is_note_path` admits `.md` only and `notes::note_path` refuses everything else, also in
  `put_back` and `content_of` (undo). `index.rs` lists `canvas` and `base` among attachment
  extensions. So `.canvas` and `.base` are invisible and cannot be written or undone today.
- Every write goes `engine` -> `notes::Workspace::{new_file, replace_file}` with a `ChangeCtx` and
  is recorded as `Change { kind: "note", id: path, before, after }` in the `agent-kit` journal.
  `Engine::grouped` makes several writes one request; a user write without a request extends the
  newest row for the same file for 10 minutes (`autosave_row` in `agent-kit`, 0.1.3 here). Undo
  merges by lines or by JSON fields (`Applier::merge` returns `Merge::Lines` or `Merge::Fields`);
  an `Applier::apply` error retracts the write and stops the undo with an error, it does not make
  a conflict (`crates/agent-kit/src/history/undo.rs`).
- `Listing.tags` is a flat count list; a parent tag does not include its children; the sidebar shows
  the first 40. `GraphNode` carries `tags`, the graph view filters by type and text only.
- The store has one `current` note, one `trail`, and `flush` / `insertLink` hooks set by the open
  note. `src/core/api.ts` is one 390-line file; commands are one file per area and registered in
  `lib.rs`.
- `src/design/app.css` is one file of 1,968 lines with twelve font sizes (11 to 22px, among them
  12.5, 14.5 and 15.5) and seven weights (400, 600, 650, 660, 670, 680, 690). `Editor.tsx` sets
  sizes, weights and a hex colour in a `HighlightStyle`. The connections panel is removed below
  1080px by a media query with no way to bring it back.
- `vite.config.ts` runs tests in `node` and includes `src/**/*.test.ts` only. `tauri.conf.json` has
  `csp: null` and no asset protocol, so images in the vault cannot be shown.
- M4 is still active (E6 open). It touches `ai/assistant.rs`, `ai/source.rs`, `link/functions.rs`
  and `features/{assistant,review,history}`.
- History: [2026-12-22-presentation-led-by-need](../history/records/2026-12-22-presentation-led-by-need.md),
  [2026-12-22-canvas-tags-and-markdown-in-scope](../history/records/2026-12-22-canvas-tags-and-markdown-in-scope.md),
  [2026-12-22-table-views-in-scope](../history/records/2026-12-22-table-views-in-scope.md) (agent),
  and the four agent records of the same day named below.

Found for the revision (verified at `db34404` unless marked):
- `src/app/Welcome.tsx` is a create, open and recent vault screen; `TopBar.tsx` shows the vault's
  name and a view switcher (Assistant, Notes, Graph, Add a source, Health, History);
  `features/notes/Sidebar.tsx` (513 lines) is the folder tree with search, a type filter and the
  new-note dialog; Settings has "Switch vault". The word "vault" is shown in Health, History,
  Graph, Notes, Settings, the palette and several messages.
- `settings.rs`: `recent_vaults`, `last_vault`, `vault_parent`. `engine/vault.rs`: `vault_open`,
  `vault_create`, `vault_close`, and `app_start` reopening `last_vault`. `changes.rs`: one journal
  per folder at `<config>/vaults/<FNV hash of the path>/history.db`. `requests/store.rs`: each
  request row names its vault. `link/functions.rs`: `describe` says "a vault of linked Markdown
  notes", the setting `vault_parent` can be set by Franziska, the error kind `no_vault`.
- What adding a source writes (`ai/source.rs::apply`): a source note (`type: source`, `kind`,
  `author`, `created`, `tags: [source]`), idea notes in `Ideas/` (`type: idea`, `source:
  "[[...]]"`, `created`, `tags`; body with Examples and Action steps; `## Connections` with `-
  Source: [[S]] (section)`, `- Concepts: [[A]], [[B]]` and one line per ticked link, `- Supports:
  [[N]] (strong)`), concept notes (`type: concept`, `created`) for concepts two saved ideas share,
  the extracted text as `type: source-text`. **Importance and rank are in the review only and are
  not written.** `index.rs` keeps `kind` from `type` and knows nothing of relation or strength.
- On this machine (verified 2026-12-22): the release profile was never started, `C:\Knowledge`
  does not exist, the dev profile's recent list holds test folders only.
- Reported by the coordinator: M1 is merged on main as `f589744` (typed properties as
  `Vec<Property>` with `editable`, `tags_tree`, `properties_catalogue`, `note_section`, item
  commands, view commands as stubs; D1 not built). M2 and M3 are running; M3 treats view files as
  plain text only.
- History of the revision: owner records
  [second-brain-not-vault-management](../history/records/2026-12-22-second-brain-not-vault-management.md),
  [one-tracked-location](../history/records/2026-12-22-one-tracked-location.md),
  [references-are-a-quarry](../history/records/2026-12-22-references-are-a-quarry.md),
  [live-preview-also-in-inputs](../history/records/2026-12-22-live-preview-also-in-inputs.md);
  agent records
  [knowledge-kinds-and-navigation](../history/records/2026-12-22-knowledge-kinds-and-navigation.md),
  [one-location-how](../history/records/2026-12-22-one-location-how.md),
  [collections-replace-view-files](../history/records/2026-12-22-collections-replace-view-files.md),
  [second-brain-scope-after-correction](../history/records/2026-12-22-second-brain-scope-after-correction.md).

## Settled decisions
All are the agent's (2026-12-22) unless marked OWNER; none of the agent's is confirmed by the owner.
- OWNER: canvas features and full Markdown and tag presentation are in scope; the presentation is
  led by what each screen is for; Engram is a second brain, not vault management; it has one
  single tracked location; the reference apps are used only for design ideas and useful features;
  live preview Markdown, also in the boxes where messages are typed where appropriate.
- **Kinds, pages and navigation by knowledge**
  ([record](../history/records/2026-12-22-knowledge-kinds-and-navigation.md)); DESIGN.md
  "Information architecture" and "Pages". The interface says "second brain" and "location".
- **Knowledge is written in the notes.** Kind is `type`; importance is the property `importance`
  (`high`, `low`); a question's state is `answered` (a checkbox); a connection is a list line under
  a `Connections` heading, `- <Relation>: [[Target]] (<strength>)`, as `ai/source.rs` already
  writes it. The index reads them; nothing is stored beside the notes. Rejected: a table of
  connections in a database of Engram's own (the notes would not say what they mean without it);
  relation and strength in frontmatter (needs nested values, which Obsidian does not read).
- **One location** ([record](../history/records/2026-12-22-one-location-how.md)): set at first
  run, moved only from Settings by copy, check and switch; `location` also reads the old key
  `last_vault`; the journal stays keyed by path and is carried on a move; the vault commands leave
  the command surface; `ENGRAM_LOCATION` names the folder for one run in debug builds.
- **Collections are built in; no view file**
  ([record](../history/records/2026-12-22-collections-replace-view-files.md)). They are evaluated
  in Rust next to the index from a structured query, so the UI, the Assistant and Franziska get the
  same rows. An arrangement is kept in the webview's `localStorage`.
- **Files stay the only truth** ([record](../history/records/2026-12-22-canvas-and-views-as-obsidian-files.md),
  its view part replaced). Boards are JSON Canvas 1.0 with no field of Engram's own; frontmatter
  stays flat. Things that are not content (arrangements of collections, panel switches) are kept
  in `localStorage`; graph colour groups are a setting, recorded in History.

- **One note surface on CodeMirror 6**
  ([record](../history/records/2026-12-22-live-preview-on-codemirror.md)): live preview is built
  from CodeMirror decorations over the Lezer Markdown tree, in the editor that exists. Reading mode
  keeps `react-markdown`. Both share one parser module for Engram's own syntax and one set of CSS
  classes. Rejected: ProseMirror-based editors (Milkdown, Tiptap) because they own the document
  model and rewrite Markdown on save; HyperMD (CodeMirror 5, unmaintained); one renderer for both
  modes (a read-only CodeMirror for reading mode) because embeds, footnotes and tables are simpler
  and more accessible as plain DOM.
- **Canvas undo merges by card id**, through a merge kind the coordinator adds to `agent-kit`
  (0.1.5) before wave 1; every canvas gesture is one History entry. Rejected: line merge with one
  card per line (clashes on the commas between items; an invalid result is an error, not a
  conflict).
- **Canvas on `@xyflow/react`** ([record](../history/records/2026-12-22-canvas-on-xyflow.md)).
  Rejected: hand-built DOM and SVG (pan, zoom, box selection, resizing, edge routing, hit testing
  and keyboard access would all be written and tested here); tldraw (own licence with a watermark,
  own document format); Excalidraw (drawing tool, own format).
- **One editor, two forms** ([record](../history/records/2026-12-22-live-preview-also-in-inputs.md)):
  the compact input is N2's editor with the inline decorations only. Rejected: a second, lighter
  editor (two renderings would drift); a block editor of the Notion kind (rewrites the Markdown).
- **Property types are inferred from YAML values**, never stored: number, boolean, `YYYY-MM-DD`,
  `YYYY-MM-DDTHH:MM[:SS]`, sequence, `tags`, else text. A name's type across the vault (for a new
  empty value and for columns) is the most frequent one. Rejected: reading or writing
  `.obsidian/types.json` (a file the app would then depend on; see open questions).
- **Property edits are line surgery**: the lines of one top-level key's own value are replaced and
  the result is reparsed; an edit that would change any other key is refused. Each edit is its own
  History entry. Rejected: re-serialising the YAML (loses comments, order and quoting).
- **Images from the web load only after a click** ("Show image from example.org"); images from the
  vault load at once through a `vault` URI scheme served by the engine with the containment check
  of N2, addressed with `convertFileSrc(path, "vault")`. A content security policy replaces
  `csp: null` in K0. Reason: a note written from a source by the AI could carry an image address that leaks
  text when fetched. Rejected: Tauri's asset protocol with a scope widened per vault (a second
  containment rule next to `Vault::abs`).
- **What "tracked" adds**: nothing new is recorded; every change is already in History with undo.
  What is added is that the record is shown where knowledge is read: "Learned lately" on Home and
  "What this changed" on a source page, each computed from the journal by request (X3).
- **What is kept, dropped and deferred**
  ([record](../history/records/2026-12-22-second-brain-scope-after-correction.md)).

### What each kept feature gives the second brain
| Feature (seen in) | What it gives | Where |
|---|---|---|
| Live preview with a source toggle; callouts, math, code, embeds, images (Obsidian) | Reading and writing knowledge well; the owner asked | N2 to N5 |
| The same editor where messages are typed (owner) | Instructions and jottings read as they will be kept | N2, E1 |
| Typed objects instead of folders (Capacities, Anytype, Tana) | Each thing known has a kind and a page made for it | X1, PG1, PG2 |
| A source that yields one-idea items (Heptabase) | A source page with its ideas ranked, each pointing back | A3, PG2 |
| Nested tags as the organisation (Bear, Obsidian) | Topics with counts and a page per topic | M2, T2 |
| Backlinks with context; hover preview (Obsidian, Notion) | Following knowledge from one item to the next | CP1, N4 |
| Properties under the title, typed, edited in place (Notion, Anytype) | A source's author, an idea's importance and source, quietly | T1, PG1 |
| Table and cards over a type, with sort, filter, group and side peek (Notion, Tana) | Comparing sources or ideas; finding by property | X2, CL1, CL2 |
| Canvas with the JSON Canvas format (Obsidian); cards on many boards (Heptabase) | A board to think with ideas and sources; the owner asked | C1 to C3, I1 |
| A journal as the place to drop a thought (Logseq) | Capture without a filing decision | H1 |
| Graph with groups (Obsidian) | The shape of what is known, by topic and strength | G1 |

Dropped, because their only use is managing files: the vault screen and switching, the file tree,
tabs (old S3), the quick switcher as a file opener, the `Templates` folder and steps between daily
notes (old D1), `.base` view files (old V1 to V3), folder operations in the interface.

Deferred, each kept harmless:
| Deferred | Reason | Until then |
|---|---|---|
| Light theme | Every view would need a second visual pass and review; the tokens are made ready | Dark only |
| Split panes | Needs pane groups in the store and two live editors | The side peek |
| Live web page cards | Loads arbitrary pages inside the app | Link card with the address, opens the browser |
| PDF, audio and video cards and embeds | A PDF viewer is a dependency of its own | File card with name, opens with the system |
| Group background images | Rare; three fields | Kept in the file, not drawn |
| Board embeds in a note | Depends on features finished late | Link |
| Named or saved collections, formulas, relations | Nobody asked to name one; an expression language | The built-in collections remember their last arrangement |
| Kinds defined by the user | Schema work up front for one user | The seven kinds |
| Mermaid | Largest dependency by far (16.7 MB unpacked, 13.0.0) for one element | Shown as code |
| Cell-by-cell table editing in a note | An editor of its own | Table renders; the cursor inside shows its source |
| Changing boards by instruction | Reading comes first | The Assistant reads them |
| Renaming a property in one step; PNG export of a board | Cut after the first design review | Remove and add; none |

### Libraries
Versions and licences read from the npm registry and crates.io on 2026-12-22 (verified); API
statements are from the libraries' documentation as remembered unless marked, so each first task
that uses one starts by checking the named calls against the current docs.


| Purpose | Choice | Weighed and rejected |
|---|---|---|
| Live preview | `@codemirror/view` 6.44 decorations (already here) plus `@lezer/markdown` 1.8.3 (MIT) as a direct dependency for the inline and block extensions | Milkdown, Tiptap, HyperMD (above) |
| Code colouring | `@codemirror/language-data` 6.5.2 (MIT): Lezer grammars loaded on demand, used by the editor (`markdown({ codeLanguages })`) and by reading mode (`highlightTree` from `@lezer/highlight`, already here) | Shiki 4.8.2 (MIT): a second tokenizer and theme system beside the editor's, so code would look different in the two modes |
| Math | `katex` 0.19.1 (MIT) called directly, with `remark-math` 6.0.0 (MIT) to find math in reading mode | MathJax (larger, slower to typeset); `rehype-katex` 7.0.1 (pins its own KaTeX line; one small component replaces it) |
| Canvas surface | `@xyflow/react` 13.1.0 (MIT). Verified on reactflow.dev (v13): `snapToGrid`, `snapGrid`, `fitView`, `selectionOnDrag`, `panOnScroll`, `panOnDrag`, `minZoom`, `maxZoom`, `onlyRenderVisibleElements`, `nodesDraggable`, `connectionMode`, `multiSelectionKeyCode`, `deleteKeyCode`, `<NodeResizer />`. Not built in: snapping to other cards, align and distribute, undo | Hand-built, tldraw, Excalidraw (above) |
| YAML in Rust (frontmatter values) | `serde_norway` 0.9.42 (maintained fork of `serde_yaml`: ordered `Mapping`, `Value`, serialising) | `serde_yaml` 0.9.34 (deprecated), `serde_yml` (unmaintained), `serde-saphyr` 3.1.0 (pure Rust; serialising a kept tree not confirmed), the existing hand parser (no numbers, booleans or nesting) |
| DOM tests | `jsdom` 31.3.0 and `@testing-library/react` 16.3.3 (both MIT), chosen per test file with `// @vitest-environment jsdom`; node stays the default | `happy-dom` 21.0.4 (faster, less complete); a browser runner (heavier than the need) |
| Presentation check | A vitest file that reads the style sheets and component sources | `stylelint` 18.2.0 (cannot see sizes and colours in `.tsx`; one more tool and config) |
| Topic tree, property strip, collections, hover preview, peek, rail | Own components on the shared ones in `design/ui.tsx` | A data-grid library (the table has six behaviours; rows use `content-visibility` as the review list does) |

No dependency is added by the revision.

## Design
### Components
| Component | Responsibility | Location |
|---|---|---|
| `markdown` (Rust) | As built by M1 (typed frontmatter, block ids, anchors, tag scanning and rewriting), plus `ties(src)`: the lines under a `Connections` heading as relation, target and strength. Pure | `src-tauri/src/markdown.rs` |
| `props` | Property line surgery (M2) | `src-tauri/src/props.rs` |
| `vault` | The folder on disk: safe paths, atomic writes, trash, listing of notes and boards. The name is internal | `src-tauri/src/vault.rs` |
| `index` | As built by M1, plus per note its ties and per target the ties coming in | `src-tauri/src/index.rs` |
| `knowledge` (new) | What the index means: `Kind`, a page's context (source, ranked ideas, sharing ideas, ties both ways, boards, related), topic items by kind, counts, ideas worth revisiting, open questions. Pure over the index | `src-tauri/src/knowledge.rs` |
| `collections` (new) | The structured query over the index: kind, topic, source, conditions, sorts, one grouping, columns; typed cells | `src-tauri/src/collections.rs` |
| `learned` (new) | The account of what a request added, read from the journal: new ideas, additions, concepts, connections; per source and for Home | `src-tauri/src/learned.rs` |
| `notes::Workspace` | As built by M1 and M3: notes and boards through the one recorded write path | `src-tauri/src/notes.rs` |
| `settings`, location | `location` (alias `last_vault`); set-up and move | `src-tauri/src/settings.rs`, `engine/vault.rs` |
| `engine` | Operations for all of the above, one file per area | `src-tauri/src/engine/{properties,tags,items,knowledge,collections,learned,vault}.rs` |
| `assets` | The `vault` URI scheme for images inside the location (M3) | `src-tauri/src/assets.rs` |
| `commands` | Thin commands for the same | `src-tauri/src/commands/**` |
| `ai::source`, `ai::ask` | Write sources, ideas, concepts and questions in the frozen conventions below | `src-tauri/src/ai/{source,ask}.rs` |
| `core/markdown` (UI, pure) | Engram's syntax on top of CommonMark and GFM; the frozen class names (N1) | `src/core/markdown/**` |
| Note editor | Live preview and source mode; the compact input form of the same editor | `src/features/notes/editor/**` |
| Reading mode, note surface | `Markdown` component, `NoteSurface` with a header and a below slot | `src/design/Markdown.tsx`, `src/features/notes/**` |
| Properties | The strip and its typed inputs (also used by the details line and by cells) | `src/features/notes/properties/**` |
| Pages | The page frame: header with kind chip and details line, and the sections of each kind | `src/features/pages/**` |
| Home | Waiting, learned lately, worth revisiting, open questions, capture line | `src/features/home/**` |
| Topics | Topic tree, topic page, rename and merge | `src/features/tags/**` |
| Collections | Table and cards layouts, toolbar, cell editors, arrangement memory | `src/features/collections/**` |
| Board | Pure model; the xyflow surface; tools | `src/features/canvas/{model,surface,tools}/**` |
| Shell | Rail, top bar, first run, router, current item, peek, panels, Find or ask | `src/app/**`, `src/core/store.ts` |
| Design | Tokens, style sheets, shared components and states | `src/design/**` |

Dependency direction. Rust: `commands`, `link`, `ai::assistant` -> `engine` -> `collections`,
`learned`, `knowledge`, `notes` -> `index` -> `vault`, `markdown`, `props`; `collections` and
`knowledge` depend on `index` only; `learned` on the journal (`changes`) and `knowledge`; `assets`
on `vault`. UI: `app` -> `features/*` -> `design`, `core`; `core/markdown` depends on nothing in
the project; features do not import each other, with these named exceptions: any feature may render
`design/Markdown`, mount the compact input (`features/notes/editor`) and call the store's `open`
and `openPeek`; `pages`, `canvas/surface` and the peek mount `features/notes/NoteSurface`; `pages`
and `collections` use `features/notes/properties` inputs; `tags` and `pages` mount
`collections/CollectionView`; nothing imports `pages`, `home`, `canvas` or `collections/**`
otherwise except the shell's router.

### Conventions of the notes (frozen here; written by A3, read by X1)
| Kind | Folder for new ones | Frontmatter | Body |
|---|---|---|---|
| source | `Sources/` | `type: source`, `kind`, `author`, `created` (date), `tags` | Summary; `## Ideas` listing its ideas as wikilinks in ranked order |
| source text | `Sources/text/` | `type: source-text`, `source` (link) | The extracted text. Not a kind of its own: shown only from its source's page |
| idea | `Ideas/` | `type: idea`, `source` (quoted wikilink), `importance` (`high` or `low`), `created`, `tags` | The idea; `## Examples`; `## Action steps`; `## Connections` |
| concept | `Concepts/` | `type: concept`, `created`, `tags` | What it is; `## Ideas` |
| question | `Questions/` | `type: question`, `answered` (checkbox), `created`, `tags` | `## Answer`; `## Notes used` as wikilinks |
| journal entry | `Journal/YYYY-MM-DD.md` | `type: journal` | Lines of the day |
| note | `Notes/` (earlier ones stay where they are) | none required | Free |
| board | `Boards/` | - | JSON Canvas 1.0 |

Connections lines, one per connection, directly under `## Connections`:
`- Source: [[S]]` (optionally ` (section)`), `- Concepts: [[A]], [[B]]`, and
`- Supports|Contradicts|Example of|Applies to: [[Target]] (strong|medium|weak)`. Matching is
case-insensitive; a line of another shape is an ordinary link. A connection is known from both
ends: the target's page lists it as coming in. The folder is never read to decide a kind.

### Parser and index changes (M1, merged as `f589744`)

- `FmValue` and `markdown::frontmatter` stay as they are for writing, so `ai/ingest.rs`,
  `ai/source.rs` and `notes::template` compile untouched. Beside them, `PropValue { Text, Number,
  Checkbox, Date, DateTime, List, Tags }` is read with `serde_norway` from the frontmatter block. A
  block that fails to parse falls back to the old line reader for `type`, `tags` and `aliases` and
  marks the note `frontmatter_broken`. Nested maps are kept as `Text` of their source and marked not
  editable.
- `Link` gains `block: Option<String>`; `Parsed` gains `blocks: Vec<(String, usize)>` (`^id` at a
  line's end). `Index::anchor(path, anchor) -> Option<usize>` and
  `Index::section(path, anchor, limit) -> (String, usize)`.
- `NoteRec` gains `props: Vec<(String, PropValue)>`, `ctime`, `blocks`. `Index::tag_tree()` builds
  the tree from `a/b` names with own and inherited counts; `Index::notes_with_tag(tag)` includes
  children. `Index::props_catalogue()`.
- `markdown::rewrite_tag(src, from, to)` uses the same body-line walk as `scan_links` (so code is
  skipped) and `props::set` for the frontmatter list.
- Tasks are not indexed: ticking a box is a text edit of that line by the UI.

Added by X1: `markdown::ties`, `NoteRec.ties`, the incoming map, `GraphEdge.strength`, and the
`knowledge` module on top. `importance`, `source` and `answered` are read from `NoteRec.props`.

### Property line surgery (M2)

`props::set(src, key, Option<PropValue>) -> Result<String>`:
1. Find the key's line at column 0 inside the frontmatter block. Its range ends at the last line of
   its own value (the key line for a scalar on that line; the last more-indented or `- ` item line
   of a block value; the closing bracket line of a flow value), never at the next key. Comment and
   blank lines after the value are not part of the range.
2. Replace that range (or append before the closing `---`; create the block when the note has none).
   CRLF, BOM and all other lines stay byte for byte.
3. Reparse the old and the new frontmatter and compare every other key's value; if any differs, or
   the key appears twice, or the new block does not parse, return an error and write nothing.

### Boards as files (M1, M3)
A board is a `.canvas` file. M1 and M3 built the item path for `.canvas` and, at no extra cost, for
`.base` as plain text; K1 takes `.base` out of the listed kinds again (such a file stays on disk,
unlisted, as before M1). The points below are the first plan's, kept as written: the merge kind was
released as `Merge::Items` in `agent-kit` 0.1.5, and where they speak of views or `.base`, only the
canvas part still applies.

- **Undo of a canvas** uses a merge kind for JSON documents that the coordinator adds to
  `agent-kit` before wave 1 (0.1.5; the copy here is 0.1.3): `Merge::JsonById { arrays: ["nodes",
  "edges"] }` (name final when released) merges those arrays by `id` and the other top-level keys
  as fields. The engine's `Applier::merge` returns it for `.canvas` targets and `Merge::Lines` for
  `.base`. Reason, verified in `crates/agent-kit/src/history/undo.rs`: an `Applier::apply` error
  does not become a conflict (the write is retracted and the undo stops with `Error::Apply`), and a
  line merge clashes on the commas between array items (add B, add C, undo B). The canvas model
  writes any stable formatting; it keeps one item per line only for readable diffs in Git.
- **Canvas gestures are history entries**: `item_save` takes a `label`; with one, the engine runs
  the write through `Engine::grouped`, so a move, an add, a delete or an edit of a card is each one
  row that can be undone alone. Without it (verified in `agent-kit` `autosave_row`) a user write
  without a request extends the newest row for the same file for 10 minutes.
- Renaming or moving a note rewrites `file` (and keeps `subpath`) in every canvas that shows it;
  renaming or moving a folder rewrites the path prefix of every canvas `file` card under it. Both
  happen inside the same request as the rename. The index keeps, per canvas, the note paths it
  shows (for this and for R7). (Found: `rename_folder` rewrites nothing in notes today, also not
  wikilinks written with a path; that is outside this milestone and listed under risks.)
- **Own-save echo**: the index keeps a content hash per canvas and view, so the watcher drops the
  event for the app's own write as it does for notes; each open canvas and view also keeps the hash
  of its last save and ignores a `vault-changed` whose file still has that hash.

### One location (L1)
- `Settings { location: Option<String> /* alias last_vault */, appearance, franziska_access,
  graph_groups }`; `recent_vaults` and `vault_parent` are dropped (unknown keys in an old file are
  ignored, as today).
- `AppInfo { settings, ai_ready, brain: { root, notes } | null, proposed_location }`.
- `brain_setup(path)`: refused when a location is set; creates the folder when missing; writes the
  starter folders and welcome note only into an empty folder; records the setting; opens it.
- `brain_move(path)`: target must be missing or empty. Steps: flush is the caller's duty (the UI
  calls `flushAll` first); stop the watcher; copy every file (also `.trash` and attachments); compare
  the list and the content hash of each file; on any difference remove what was copied and fail
  with the reason; rename the journal folder to the new path's key; rewrite the location named in
  the rows of `requests.db`; record the setting change as one History entry by the user; open the
  new folder. Progress is emitted as events. Undoing the entry runs the same switch back without
  copying, and is refused with a message when the old folder is gone.
- `vault_open`, `vault_create`, `vault_close` and their API functions are removed; `Engine::open`
  stays internal and the tests use it. `ENGRAM_LOCATION` (debug builds only) overrides the setting
  for the run without saving. `AppError::no_vault` keeps its kind and says "Engram has not been set
  up yet. Open its window and choose where your second brain lives."

### Knowledge, collections and the learned account (X1, X2, X3)
- `knowledge_page(path)` gives the page its sections in one call; the UI does not assemble them.
  Ranking of a source's ideas: importance high first, then the order of the source's `## Ideas`
  list, then name. Related: the existing `Index::related`, minus items already connected.
- `collection_query(spec)`: conditions are structured (`property`, `op`, `value`), joined by "and";
  ops: `is`, `is_not`, `contains`, `gt`, `lt`, `before`, `after`, `empty`, `not_empty`. Built-in
  columns besides properties: `name`, `kind`, `folder`, `changed`, `ideas` (a source's count),
  `connections` (an item's count). A property's column type is the most frequent type of its values
  (M1's catalogue); a cell is read by its own type.
- `learned(path | null, limit)`: from the journal, per request that created or appended to notes of
  kind source, idea, concept or question: the source it created (if any), counts of new ideas,
  additions to existing notes, new concepts and connection lines added, when and who. With a path:
  the requests that created or changed that source and its ideas. Changes later undone are not
  counted.
- `knowledge_home()`: waiting reviews and questions (from `requests`), `learned(null, 8)`, up to
  five ideas worth revisiting, the open questions, counts per kind.

### Shell and the editor contract (S1)
```ts
type Kind = "source" | "idea" | "concept" | "question" | "journal" | "note" | "board";
type Place =                                   // what the main area shows
  | { at: "home" | "assistant" | "topics" | "graph" | "history" | "health" | "add_source" }
  | { at: "collection"; kind: "source" | "idea" | "note" | "board" }
  | { at: "topic"; topic: string }
  | { at: "review"; id: number }
  | { at: "item"; path: string; anchor?: string };   // a page or a board
// store
place: Place;  trail: Place[];                 // back() steps through the trail
peek: { path: string } | null;                 // notes of any kind, not boards
panels: { rail: boolean; right: boolean };
go(place: Place): Promise<void>;               // flushes, then shows
open(path: string, opts?: { anchor?: string }): Promise<void>;   // go({ at: "item", ... })
openPeek(path: string): void;                  // an item already current is focused there instead
closePeek(): void;
currentPath(): string | null;

// every editable surface (page, peek, board) registers; replaces `flush`
surfaces: Map<symbol, { path: string; flush(): Promise<void> }>;
register(surface): () => void;
flushAll(): Promise<void>;                  // awaited by go, rename, delete, undo and restore,
                                            // topic rename, brain_move, and before a request is submitted
flushPath(path: string): Promise<void>;     // awaited before property_set on that note
saved(path: string, content: string, hash: string, from: symbol): void;  // other surfaces of the
                                            // same path apply it in place
insertLink: ((name: string, reason?: string) => void) | null;   // of the current note, as today
```
Editor props, frozen here and built in N2: `{ path, text, hash, mode, onChange, onSaved }` and a
handle `applyText(text: string, hash: string)` that replaces the document by a minimal change
inside one transaction, so the cursor, the scroll place and the undo history survive a property
edit, a save from another surface and an outside change without unsaved edits.

The compact input, exported by N2 from `src/features/notes/editor/input.tsx`:
```ts
MessageInput(props: {
  value: string; onChange(text: string): void;
  onSubmit(text: string): void;
  submitOn?: "enter" | "mod-enter";          // default "enter": Enter sends, Shift+Enter breaks a line;
                                             // "mod-enter": Enter breaks a line, Ctrl+Enter sends
  placeholder?: string; maxLines?: number;   // default 8
  ariaLabel: string; disabled?: boolean; autoFocus?: boolean;
}): JSX.Element                              // and a handle { focus(), clear() }
```
It uses the inline decorations only, completes `[[` and `#` from the store's listing, and inserts
pasted text unchanged (no smart quotes, no list continuation on paste).

`NoteSurface`, built by N4: `{ path, header?: ReactNode, below?: ReactNode }`. It draws the title,
the body in the 700px column and the modes; `header` goes between title and body (the details line
and Details), `below` after the body (the kind's sections). The page frame (PG1) supplies both; the
peek mounts the same frame.

Panel switches are kept in `localStorage`. Below 1100px the rail shows icons only and the right
panel starts closed and opens over the content.

### Frozen interfaces
Fixed by K0 (fixtures, the image address form), M1 (note, property, tag and item commands), K1 (the
commands of the revision, registered as stubs, and the sample folder's learned set), S1 (the
contract above) and N1 (class names). A worker that needs a change reports it to the coordinator.

| Command (UI name in `src/core/api/<area>.ts`) | Returns | Filled by |
|---|---|---|
| `notes_list`, `note_read`, `note_section`, `properties_catalogue`, `tags_tree` | as built | M1 |
| `property_set(path, key, value \| null)`, `tag_rename(from, to)`, `settings_set` with `graph_groups` | `NoteDoc`; `{ notes, request }`; `AppInfo` | M2 |
| `item_read`, `item_save(path, content, base_hash, label \| null)`, `item_create(folder, name, kind, content \| null)` with kind `canvas` only after K1 | `ItemDoc`; path | M1, M3 |
| Images: `convertFileSrc(relativePath, "vault")` (the scheme's name is internal) | An address the webview loads | M3 |
| `app_start()`, `brain_setup(path)`, `brain_move(path)`; event `brain-move` `{ done, total }` | `AppInfo` | L1 |
| `knowledge_page(path)` | `PageContext` | X1 |
| `topic_items(topic)` | `{ kind: Kind; items: ItemRef[] }[]` | X1 |
| `collection_query(spec)` | `CollectionResult` | X2 |
| `learned(path \| null, limit)` | `Learned[]` | X3 |
| `knowledge_home()` | `Home` | X3 |
| `journal_add(text)` (appends a line to today's entry, creating it) | path | X3 |
| Removed by K1: `view_def`, `view_query`, `view_save`, `view_create_from`, `daily_note(date)`, `templates_list`; removed by L1: `vault_open`, `vault_create`, `vault_close` | - | - |

```ts
type PropType = "text" | "number" | "checkbox" | "date" | "datetime" | "list" | "tags";
type PropValue =
  | { type: "text" | "date" | "datetime"; value: string }
  | { type: "number"; value: number }
  | { type: "checkbox"; value: boolean }
  | { type: "list" | "tags"; value: string[] };
interface Property { key: string; value: PropValue; editable: boolean }

interface ItemRef { path: string; name: string; kind: Kind }
type Relation = "supports" | "contradicts" | "example_of" | "applies_to" | "source" | "concept";
type Strength = "strong" | "medium" | "weak";
interface Tie {
  item: ItemRef; relation: Relation; strength: Strength | null;   // null for source and concept
  direction: "out" | "in";
  context: string;                             // the line, or for "in" the sentence in the other note
}
interface IdeaRef extends ItemRef { importance: "high" | "low" | null; source: ItemRef | null; topics: string[]; connections: number }
interface PageContext {
  item: ItemRef; folder: string;
  ties: Tie[];
  source: ItemRef | null; source_text: string | null;   // idea: its source; source: path of its text
  ideas: IdeaRef[];                            // source: ranked; concept: the ideas that share it
  related: ItemRef[];                          // idea: not yet connected; concept: related concepts
  used: ItemRef[];                             // question: the notes used
  boards: ItemRef[];
}
interface Learned {
  request: number; title: string; when: number; who: "user" | "assistant" | "franziska";
  source: ItemRef | null;
  new_ideas: number; added_to: ItemRef[]; concepts: number; connections: number;
}
interface Home {
  waiting: { request: number; title: string; what: "review" | "question"; review: number | null }[];
  learned: Learned[]; revisit: IdeaRef[]; open_questions: ItemRef[];
  counts: Record<Kind, number>;
}

type PropId = string;                          // a property name, or name, kind, folder, changed, ideas, connections
type Direction = "ASC" | "DESC";
interface Condition {
  property: PropId;
  op: "is" | "is_not" | "contains" | "gt" | "lt" | "before" | "after" | "empty" | "not_empty";
  value: PropValue | null;
}
interface CollectionSpec {
  kind: Kind | null; topic: string | null; source: string | null;   // at least one of kind and topic
  where: Condition[];
  sort: { property: PropId; direction: Direction }[];
  group: { property: PropId; direction: Direction } | null;
  columns: PropId[] | null;                    // null: the kind's defaults
  limit: number | null;
}
interface CollectionResult { columns: Column[]; groups: Group[]; total: number }
interface Column { id: PropId; label: string; type: PropType | "built_in"; editable: boolean }
interface Group { key: PropValue | null; label: string; count: number; rows: Row[] }
interface Row { item: ItemRef; cells: (PropValue | null)[] }   // cells[i] belongs to columns[i]
```
Fixtures: `scripts/sample-vault/` (the folder keeps its name; Markdown tour, typed properties,
nested tags, `Map.canvas`, an image, and after K1 the learned set: two sources with their ideas,
importance and Connections lines, a concept two ideas share, an open and an answered question, a
journal entry, a note without a type), read by Rust tests with `include_str!` and copied to a temp
folder by `scripts/sample-vault.mjs` for walks, which start the dev build with `ENGRAM_LOCATION`.

## What the running work becomes
| Task | State at the revision | Becomes |
|---|---|---|
| K0 Groundwork | merged (`db34404`) | Unchanged. Its placeholder roots `features/views/BaseView.tsx` and the `Reading.base` fixture are removed by K1; `features/tags/TagsPane.tsx` becomes Topics (T2) |
| P1 Tokens, CSS split, mechanical check | running | Unchanged. The files it restyles that are later removed (`Welcome.tsx`, `Sidebar.tsx`) cost nothing more |
| N1 Markdown core, then N2 live preview inline | running | Unchanged, plus: N2 also exports the compact input (`MessageInput`) |
| C1 Canvas model, then C2 canvas surface | running | Unchanged build. In the product it is the Board: reached from Boards, cards are items of the second brain |
| M1 Note model | merged (`f589744`) | Kept: typed properties, tag tree, anchors, items. Its view command stubs and the `.base` item kind are removed by K1; `tags_tree` serves Topics |
| M2 Property and tag operations, graph groups | running | Unchanged. `tag_rename` is "rename topic" in the interface |
| M3 Canvas saving, image scheme | running | Unchanged; view files as plain text are taken out of the listing by K1 |
| D1 Daily note by date, templates folder | dropped before start | Dropped. Today's journal entry and the capture line are X3 and H1 |

## Tasks

State on 2026-12-22: every build task is merged; a tick means merged with its own checks, not that
its acceptance criteria were observed (SPEC carries those). Left: Q1 (walked in part; the clauses not
observed are listed in HANDOFF), Q2 (the evidence pack is captured, the independent review is not
run), and of Q3 the release build, the shortcut and archiving this plan.
`[P]` marks a task that runs beside others of its wave. Every UI task states its visual and
interaction criteria from DESIGN.md and its AC before coding, and ends with the walk of its own
part at 1280x800 and 860x560. `cargo test` takes one filter before `--`; several go after it. No
text a task adds to the interface says "vault" or holds an em dash.

**Wave 0 and wave 1 (done or running; unchanged unless said)**
- [x] K0 Prepare the base - merged as `db34404`
- [x] M1 Note model, items and the first frozen command surface - merged as `f589744`
- [x] P1 [P] Tokens, split and the mechanical check - running; needs: K0; owns: `src/**` except `src/core/api/**`, `src/core/markdown/**`, `src/features/notes/editor/**`, `src/features/canvas/**`, `src/agent-kit/**` and K0's placeholder roots; done when and verify: as first planned (AC31, `pnpm test presentation`, `pnpm verify`, before and after screenshots)
- [x] P2 Shared components and states - needs: P1 (same worker); owns: `src/design/ui.tsx`, `src/design/controls.css`, `src/design/*.test.tsx`; done when: `Pill`, `Chip`, `KindChip` (dot and name), `ImportanceChip`, `StrengthBars` (with the word as accessible name), `IconButton`, `RevealGroup`, `EmptyState`, `LoadingRows`, `ErrorState`, `Menu`, `SidePanel` and the focus mark exist as DESIGN.md describes, each with a DOM test of its states and keyboard behaviour; verify: `pnpm test design`, `pnpm verify`
- [x] M2 [P] Property and tag operations, graph groups setting - running; owns: `src-tauri/src/props.rs`, `src-tauri/src/engine/{properties,tags,settings}.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/commands/{properties,tags,settings}.rs`; done when: AC24 and AC25 in full, each change one History entry; verify: `cargo test -- props_ tags_ settings_ history_`, `pnpm verify`
- [x] M3 [P] Board files in the engine, images - running; owns: `src-tauri/src/engine/{items,history}.rs`, `src-tauri/src/commands/items.rs`, `src-tauri/src/changes.rs`, `src-tauri/src/assets.rs`; done when: AC27 in full for `.canvas` and an image loads through the scheme; verify: `cargo test -- items_ path_ history_`, a walk loading one image, `pnpm verify`
- [x] N1 [P] Markdown core for the UI - running; owns: `src/core/markdown/**`; done when: the recognising half of AC29; verify: `pnpm test markdown`
- [x] N2 Live preview, inline, and the compact input - running, extended; needs: N1; owns: `src/features/notes/editor/**`; done when: as first planned (the editor with the frozen props and `applyText`; the YAML block hidden in live preview; inline elements formatted with syntax at the cursor; source mode; completion; decoration tests on `EditorState`), and `MessageInput` with the frozen props: inline decorations, grows to `maxLines` then scrolls, Enter and Shift+Enter per `submitOn`, `[[` and `#` completion, pasted text unchanged, placeholder, focus mark, the tested half of AC49; verify: `pnpm test editor`
- [x] C1 [P] Canvas model - running; owns: `src/features/canvas/model/**`; done when: AC30; verify: `pnpm test canvas`
- [x] C2 Canvas surface - running; needs: C1; for the walk: M3, S1; owns: `src/features/canvas/{surface/**,CanvasView.tsx,canvas.css}`; done when: as first planned (a board opens with all card kinds and connections; pan, zoom, select, move, resize, connect, delete; each gesture saved with its label; conflict choice; read-only mode; keyboard access; empty and error states); verify: `pnpm test canvas`, walk

**Wave 2: the model of the second brain (Rust; starts when M2 and M3 are merged)**
- [x] K1 Re-freeze the surface for the revision (coordinator, alone, first) - needs: M1, M2, M3 merged; owns: `src-tauri/src/lib.rs`, `src-tauri/src/commands/mod.rs`, removal of `src-tauri/src/commands/views.rs` and `src/core/api/views.ts`, `src-tauri/src/vault.rs` (`is_item_path`, the item kinds), new stub files `src-tauri/src/commands/{brain,knowledge,collections,learned}.rs`, `src/core/api/{brain,knowledge,collections}.ts`, `scripts/**`, removal of `src/features/views/**`; done when: the view and D1 commands are gone from Rust and the API client; `.base` is no longer listed or creatable (a test shows a `.base` file in the folder is left alone and not listed); the commands and types of "Frozen interfaces" are registered and typed, stubs returning "not built yet"; the sample folder holds the learned set in the frozen conventions and loses `Reading.base` and `Templates/`; `scripts/sample-vault.mjs` documents `ENGRAM_LOCATION`; behaviour is otherwise unchanged; verify: `pnpm verify`
- [x] L1 [P] One location - needs: K1; owns: `src-tauri/src/settings.rs`, `src-tauri/src/engine/{vault,settings}.rs`, `src-tauri/src/commands/{brain,vault,settings}.rs` (`vault.rs` removed), `src-tauri/src/error.rs`, `src-tauri/src/changes.rs`, `src-tauri/src/requests/**`, `src-tauri/src/vault.rs` (`create` and the starter folders only, after K1), `src/core/api/{app,brain}.ts`; done when: the design "One location" is built; starter folders are `Sources`, `Ideas`, `Concepts`, `Questions`, `Notes`, `Journal`, `Boards` and the welcome note says "second brain"; AC42 passes and AC1's check still does; requests of the location run as before; verify: `cargo test location_`, `cargo test -- vault_create requests_ settings_ history_`, `pnpm verify` (the UI still compiles against `AppInfo.brain` through a shim in `src/core/api/app.ts` until S1)
- [x] X1 [P] Knowledge in the index - needs: K1; owns: `src-tauri/src/{markdown.rs,index.rs,knowledge.rs}`, `src-tauri/src/engine/{knowledge,query}.rs`, `src-tauri/src/commands/knowledge.rs`; done when: `markdown::ties`, ties both ways in the index, `Kind`, `knowledge_page`, `topic_items`, the worth-revisiting rule, open questions, counts, `GraphEdge.strength`; AC43 passes; `bench_index` still meets N3; verify: `cargo test knowledge_`, `cargo test bench_index -- --ignored --nocapture`, `pnpm verify`
- [x] X2 Collections - needs: X1 (same worker); owns: `src-tauri/src/collections.rs`, `src-tauri/src/engine/collections.rs`, `src-tauri/src/commands/collections.rs`; done when: AC44 and the collection bench of N3; verify: `cargo test collections_`, `cargo test bench_collection -- --ignored --nocapture`, `pnpm verify`
- [x] A3 [P] What "Add a source" and saved answers write - needs: K1 (the frozen conventions and the fixture); owns: `src-tauri/src/ai/{source,ask}.rs`, `src-tauri/src/engine/{source,ask}.rs`, `src-tauri/src/notes.rs` (`template` only); done when: ideas carry `importance` (from the review, also after the owner changed it there) and the other frozen properties; the source note lists its ideas in ranked order under `## Ideas`; Connections lines are exactly the frozen form; a saved answer is a question note in `Questions/` with `answered: true` and its notes used; the built-in templates for idea, source, concept and question write the same properties; everything reads back typed through M1 (the source part of AC37); verify: `cargo test -- source_ ask_`, `pnpm verify`
- [x] X3 The learned account, Home and the journal line - needs: X1, A3, M3 merged; owns: `src-tauri/src/learned.rs`, `src-tauri/src/engine/learned.rs`, `src-tauri/src/commands/learned.rs`; done when: `learned`, `knowledge_home` and `journal_add` as designed; AC45 passes; verify: `cargo test learned_`, `pnpm verify`

**The shell (alone, between the waves)**
- [x] S1 Navigation by knowledge - needs: P2, K1, L1 merged; every open UI branch merged first (N2 and C2 with their finished part, continuing from S1's merge); owns: all of `src/**` for this step; done when: the store and editor contract above are in and every caller of `view`, `current`, `trail`, `flush`, `insertLink` is moved; the rail, the top bar without a folder name, and the router are in, with placeholder roots `features/home/HomeView`, `features/pages/PageFrame`, `features/collections/CollectionView` and the existing `tags/TagsPane` rendering an empty state where their task has not landed (an item opens in the old `NoteView` until N4 and PG1); the first-run screen replaces `Welcome.tsx` and calls `brain_setup`; `Sidebar.tsx` and its tree are removed (the new-note dialog moves to `src/app/NewNote.tsx` and asks for a name only); "Switch vault" is gone from Settings; `flushAll` runs before go, rename, delete, undo, restore, topic rename and submitting a request; the peek shows a note and focuses the main surface when the item is already current; a save in one surface updates the other surface of the same path; the rail and the right panel have a toggle (button and Ctrl+Alt+Left / Right) at every width; Ctrl+D opens today's journal entry; tokens `--kind-question` and `--kind-board` are added; verify: `pnpm test store`, walk of first run, rail, peek and panels at both sizes (the shell part of AC46 and AC36), `pnpm verify`

**Wave 3: pages, collections, editor (UI; after S1 is merged and `pnpm verify` is green)**
- [x] N3 [P] Live preview, blocks - needs: N2; owns: `src/features/notes/editor/**` except `input.tsx` and `embeds/**`; done when: as first planned (lists and task boxes, quotes, callouts, tables, code by language, rules, block math, footnote definitions; the live-preview half of AC29 for these; a 3,000-line note types without visible delay); verify: `pnpm test editor markdown`, walk
- [x] N4 [P] Reading mode, modes, the column and the surface slots - needs: N1, S1, N2's editor; owns: `src/design/Markdown.tsx`, `src/design/content.css`, `src/features/notes/reading/**`, `src/features/notes/{NoteView,NoteSurface}.tsx`, `src/features/notes/notes.css`, removal of `src/features/notes/Editor.tsx`; done when: as first planned (reading mode with every element of R28, images through the frozen address form and web images behind a click, three modes on Ctrl+E, heading links, link preview, states), and `NoteSurface` takes `header` and `below`; verify: `pnpm test markdown reading`, walk
- [x] N5 Embeds and images in live preview - needs: N3, N4, M3; owns: `src/features/notes/editor/embeds/**`; done when and verify: as first planned (AC32)
- [x] E1 [P] The compact input where messages are typed - needs: N2 (`MessageInput`), S1; owns: `src/features/assistant/{AssistantView,RequestCard,Attach}.tsx`, `src/features/ingest/AddSourceView.tsx`; done when: the Assistant's instruction box, the follow-up field and the answer field of a request card (mounted only in the card being answered) use `MessageInput` with Enter to send; the instruction field of Add a source uses it with `submitOn: "mod-enter"`; what is sent is the Markdown as typed; the Assistant's answers and request texts render through `design/Markdown`; search, name and settings fields are untouched; the walked half of AC49 except the capture line (H1); verify: `pnpm test assistant`, walk
- [x] T1 [P] Property strip and typed inputs - needs: M2, S1; owns: `src/features/notes/properties/**`; done when: as first planned (the strip with inputs per type, add, change and remove by keyboard, `flushPath` before `property_set`, "Empty", the broken-frontmatter notice, one History entry per change, DOM tests), and the inputs are exported one per type (`inputs.tsx`) for the details line and for cells; verify: `pnpm test properties`, walk
- [x] T2 Topics: tree, topic page, rename - needs: T1 (same worker), M2, X1; for the collection on the page: CL1; owns: `src/features/tags/**`; done when: the topic tree with counts, sort by name or count, keyboard movement, Enter opens the topic page; the topic page with parent path, nested topic chips and `CollectionView` over the topic grouped by kind; rename or merge with a preview of the number of notes and an Undo toast; empty state; verify: `pnpm test tags`, walk (the topic parts of AC33 and AC47)
- [x] CL1 [P] Collections: table and controls - needs: S1, the frozen `CollectionResult` (X2 for the walk); owns: `src/features/collections/**` except `cards/**` and `cells/**`; done when: `CollectionView({ spec, title })` with the toolbar (layout, sort, filter, group, columns; conditions as chips), the table with sticky header, sideways scroll inside the pane, column resize, reorder, hide and wrap, counts per group, the four states, a row opening the peek (double click or Ctrl+Enter the page), the kind defaults of DESIGN.md, and the arrangement kept per collection in `localStorage`; verify: `pnpm test collections`, walk
- [x] CL2 Collections: cells and cards - needs: CL1 (same worker), T1's inputs, M2; owns: `src/features/collections/{cards,cells}/**`; done when: cells edit by type with Enter, Escape and Tab through `property_set`; the cards layout; verify: `pnpm test collections`, walk (AC48)
- [x] PG1 [P] Page frame; idea, concept, question, note and journal pages - needs: S1, X1, the frozen `NoteSurface` slots (N4 for the walk), T1's inputs, P2's chips; owns: `src/features/pages/**` except `source/**`; done when: the page frame (kind chip, details line with in-place editing per kind, Details with the strip and the file's place) mounts `NoteSurface` for the main view and the peek; the sections of the idea page (connections grouped by relation with strength and context, incoming marked, related ideas with "Connect"), concept page, question page (open: "Ask Engram" hands the question to the Assistant; answered: notes used) as DESIGN.md "Pages"; each section's empty rule; loading and error states; DOM tests on fixture contexts; verify: `pnpm test pages`, walk (the idea, concept and question parts of AC47)
- [x] PG2 Source page - needs: PG1 (same worker), X3; owns: `src/features/pages/source/**`; done when: the ranked ideas, "What this changed" with "Undo this source" leading to the request in History, "Full text" in the peek, and the empty state with "Add ideas from it"; the Review's Save lands on this page; verify: `pnpm test pages`, walk (the source part of AC47)
- [x] H1 [P] Home - needs: S1, X3 (may start on fixture data), N2's `MessageInput`; owns: `src/features/home/**`; done when: the sections of DESIGN.md "Home" in order, only those with content; Undo on a learned entry; the capture line through `journal_add` with its toast; the empty, loading and error states; verify: `pnpm test home`, walk (the Home part of AC47, the capture part of AC49)
- [x] CP1 [P] Connections panel - needs: S1, X1; owns: `src/features/notes/ConnectionsPanel.tsx`, `src/features/notes/connections/**`; done when: the right panel shows what is common to all kinds (linked from with context, unlinked mentions, outline, on boards) with the shared states, and no longer repeats what the page shows for the kind; verify: `pnpm test connections`, walk
- [x] C3 [P] Board tools - needs: C2; owns: `src/features/canvas/tools/**`; done when: as first planned (toolbar and menus: add text, item by picker, link, image; groups, colours, align, distribute, arrange, duplicate, snapping with guides, text card to note, narrow to a heading, undo and redo, each one labelled History entry), with the item picker finding by name across kinds and showing the kind dot; verify: walk (AC35 minus the note editor in cards)
- [x] G1 [P] Graph by topic, kind and strength - needs: S1, M2, X1; owns: `src/features/graph/**`; done when: a topic chooser (nested included) and a kind filter narrow the graph; edges with a strength are drawn by it; colour groups by topic or kind are saved through `settings_set`; the controls sit in a panel that opens on demand; loading and empty states; verify: `pnpm test graph`, walk (the graph part of AC33)

**Wave 4: reach, joins, passes and close (after wave 3 is merged and green)**
- [x] S2 [P] Find or ask - needs: wave 3; owns: `src/app/**`, `src/core/store.ts`; done when: `Palette.tsx` becomes Find or ask: recents when empty, results by name, alias and text grouped by kind with topics among them, a board opens, "New note" from a name nothing matches, and the last row hands the text to the Assistant; Ctrl+K; the top bar field opens it; verify: `pnpm test store find`, walk (AC36)
- [x] I1 [P] Joins between features - needs: wave 3; owns: `src/features/canvas/{surface,tools}/**`, `src/features/pages/menu/**`; done when: board text cards edit with the note editor; item cards show the kind dot and open the peek on double click; a page's menu has "Put on a board" (pick or make one) and "Show in folder"; a board link in a note opens the board; verify: walk (rest of AC35)
- [x] A1 [P] Assistant tools - needs: M2, M3, X1, X2, X3, C1's outline format; owns: `src-tauri/src/ai/assistant.rs`; done when: tools `set_properties`, `list_topics`, `rename_topic`, `read_board`, `read_collection`, `read_home`, `read_page` exist; `list_notes` names kinds; the system text speaks of the second brain and its kinds and tells the Assistant to write new knowledge in the frozen conventions; a topic rename counts as named by the user for the destructive guard; the assistant part of AC37; verify: `cargo test assistant_`
- [x] A2 [P] Franziska reaches the second brain - needs: L1, M2, M3, X1, X2, X3; owns: `src-tauri/src/link/**`; done when: `describe` says "the owner's second brain" and names the kinds; `read` covers `home`, `page`, `collection`, `topics`, `board`, `properties`; `action` covers property and topic changes and `journal_add`; `settings` lists `location` read-only and no longer `vault_parent`; the not-set-up message is the new one; the connection part of AC37; verify: `cargo test connect_`
- [x] P3 [P] Presentation pass: Assistant, Add a source, Review - needs: P2, E1 (same worker as E1); owns: `src/features/{assistant,ingest,review}/**`; done when: each view follows its row of the focal table, uses the shared states and chips (importance, strength), aligns to the pane edge, says "second brain" where it named the vault, and passes its walk at both sizes; verify: `pnpm test presentation`, walk
- [x] P4 [P] Presentation pass: Health, History, Settings with the location, Models mapping, top bar, dialogs, and the word check - needs: P2, L1, S2 merged for `src/app`; owns: `src/features/{health,history,settings,models}/**`, `src/app/{TopBar,Toasts}.tsx`, `src/design/presentation.test.ts`; done when: as P3; Settings shows the location with "Show in folder" and "Move" (folder picker, progress from `brain-move`, the result naming the old folder, errors in the user's words; `flushAll` first); History labels a board entry and the location change; the `--ak` variables map to the tokens; `presentation.test.ts` also fails on the word "vault" in text the app shows, and passes; verify: `pnpm test presentation`, walk (the Settings part of AC46)
- [ ] Q1 Walks - needs: all above; owns: nothing (fixes go to the owner of the path); done when: AC32, AC33, AC35, AC36, AC46 to AC49 observed at both sizes with text evidence, keyboard and the empty, loading and error states included; verify: runtime walks with `scripts/devtools.mjs` on the sample folder, the source added with a scripted model and once with a live one
- [ ] Q2 Independent visual review - needs: Q1; done when: the evidence pack of AC38 is captured by a script (out of Git), contrast and focus are measured, the `ux-critic` agent has reviewed it against DESIGN.md, and findings are fixed or rejected with reasons in at most two rounds; verify: AC38
- [ ] Q3 Close - needs: Q2; owns: `docs/**`, `AGENTS.md` (its first line still says "vault manager"), `README.md`; done when: `docs/ARCHITECTURE.md` describes the engine, the one location and this milestone's components, `docs/HANDOFF.md` is rewritten, `docs/DEVELOPMENT.md` names the sample folder, `ENGRAM_LOCATION` and DOM tests, `docs/security.md` covers the move and the image scheme, criteria are ticked only as observed, AC39 is handed to the owner, `pnpm app:build` passes and `Engram.lnk` is refreshed, this plan is archived; verify: `pnpm verify`, `pnpm app:build`

**Dropped** (ids not reused): D1 (daily note by date, templates folder), V1, V2, V3 (view engine and table views over `.base` files; X2, CL1 and CL2 take their place), old S2's "Open as table" and templates entry points, S3 (tabs).

## Parallelism and ownership
| Wave | Runs together | Join |
|---|---|---|
| 0, 1 | K0 and M1 merged. Running: worker A P1 then P2; worker B M2; worker E M3; worker C N1 then N2; worker D C1 then C2 | Merge order P1, N1, C1, M2, M3, P2, then the finished parts of N2 and C2; `pnpm verify` after each |
| 2 | K1 (coordinator, alone). Then worker B: L1. Worker F: X1 then X2. Worker G: A3. Then X3 (worker G) once X1 and A3 are merged | Merge order K1, L1, X1, A3, X2, X3; `pnpm verify` after each. Wave 2 touches no file under `src/` except `src/core/api/**`, so it runs beside the end of wave 1 |
| shell | S1 alone, after P2, K1 and L1 | `pnpm verify` and a shell walk |
| 3 | Up to six at a time: N2 (rest) then N3 then N5; N4; E1; T1 then T2; CL1 then CL2; PG1 then PG2; C2 (rest) then C3; then H1, CP1, G1 as workers free up | Merge order N2, T1, N4, E1, CL1, PG1, CP1, G1, H1, C2, T2, N3, CL2, PG2, C3, N5; `pnpm verify` after each |
| 4 | S2, I1, A1, A2, P3 together; P4 after S2; then Q1, Q2, Q3 in sequence | `pnpm verify`, walks, review |

Shared files and their single owner per wave (anyone else goes through the coordinator):

| File | Wave 1 | Wave 2 | Shell | Wave 3 | Wave 4 |
|---|---|---|---|---|---|
| `package.json`, lock files, `Cargo.toml`, `vite.config.ts`, `tauri*.conf.json`, `capabilities/**`, `crates/agent-kit/**` | coordinator | coordinator | coordinator | coordinator | coordinator |
| `src-tauri/src/lib.rs`, `commands/mod.rs` | coordinator | K1, then coordinator | - | coordinator | coordinator |
| `src-tauri/src/{index.rs,markdown.rs}` | coordinator | X1 | - | coordinator | coordinator |
| `src-tauri/src/vault.rs` | coordinator | K1, then L1 | - | coordinator | coordinator |
| `src-tauri/src/notes.rs` | coordinator | A3 (`template` only) | - | coordinator | coordinator |
| `src-tauri/src/settings.rs`, `engine/settings.rs`, `changes.rs` | M2 (settings), M3 (`changes.rs`) | L1 | - | coordinator | coordinator |
| `src/core/api/<area>.ts` | frozen | K1, then L1 (`app`, `brain`) | S1 (the shim's removal) | frozen | coordinator |
| `src/core/store.ts`, `src/app/**` | P1 (styles and imports only) | - | S1 | coordinator | S2, then P4 (two files) |
| `src/design/{tokens,base,controls,shell}.css`, `ui.tsx` | P1, then P2 | - | S1 | coordinator | coordinator |
| `src/design/presentation.test.ts` | P1 | - | - | coordinator | P4 |
| `scripts/**` | coordinator | K1 | - | coordinator | coordinator |
| `docs/**` | coordinator | coordinator | coordinator | coordinator | Q3 |

A dependency is added only by the coordinator. A worker who finds it needs one stops that part,
reports the package, version, licence and reason, and continues with the rest. Each worker runs in
its own worktree on a branch cut from the last green merge, edits only its owned paths and commits
locally; dispatches (base, branch, merge) are recorded at the end of this file as in M4.

## Verification
| Criterion | Check | Task |
|---|---|---|
| AC24, AC25 | `cargo test -- props_ tags_` | M1, M2 |
| AC26 | `cargo test anchor_` | M1 |
| AC27 | `cargo test items_` | M1, M3, K1 |
| AC29 | `pnpm test markdown editor reading` | N1, N3, N4, N5 |
| AC30 | `pnpm test canvas` | C1 |
| AC31 | `pnpm test presentation` | P1, then every UI task; the word check in P4 |
| AC42 | `cargo test location_` | L1 |
| AC43 | `cargo test knowledge_` | X1 |
| AC44, N3 (collections) | `cargo test collections_`, `cargo test bench_collection -- --ignored --nocapture` | X2 |
| AC45 | `cargo test learned_` | X3 |
| AC37 | `cargo test -- assistant_ connect_ source_` | A1, A2, A3 |
| AC49 | `pnpm test editor`, runtime walk | N2, E1, H1, Q1 |
| AC32, AC33, AC35, AC36, AC46, AC47, AC48 | Runtime walks on the sample folder at 1280x800 and 860x560 | Q1 |
| AC38 | Evidence pack, measured contrast and focus, `ux-critic` review | Q2 |
| AC39 | Human, in Obsidian | owner, after Q3 |
| AC28, AC34, AC40, AC41 | Withdrawn | - |

Polish criteria that stay in this plan (not in SPEC): keypress to paint under 50 ms in a 3,000-line
note; a board of 300 cards pans without visible stutter; first paint of a collection of 500 rows
under 300 ms; Home painted within 200 ms of `knowledge_home` answering; startup time not more than
15% above the value measured before K0; no layout shift when hover controls appear.

Not verifiable by agents: AC39 (needs Obsidian and the owner's eye), real-DPI sharpness, the feel of
live preview while typing, and whether the pages read as "my knowledge" to the owner (the walk
measures proxies only).

## Open questions and risks
None of these is accepted by the owner; none has been put to the owner yet.
- **The information architecture is the agent's reading** of "a second brain, not a vault
  exploration": the seven kinds, the rail, Home's four sections, concepts and questions without a
  rail entry, and the word "second brain" in the interface. The owner may want other kinds or
  another Home.
- **Collections may still be more than was asked.** The owner asked to study Notion's tables;
  built-in collections are the agent's choice of what is useful in them. They can be reduced to
  plain sorted lists without touching pages or Home (CL2 and the filter and group controls of CL1).
- **Concepts and topics may feel like the same thing.** A concept is a note ideas share; a topic is
  a tag. Both are kept; merging them later would be a migration of notes.
- **"Worth revisiting" is a plain rule** (high importance, longest unchanged), not spaced
  repetition; it may surface the same ideas until they are edited.
- **Notes brought in from elsewhere have no kind.** They are plain notes, reachable by Notes
  (grouped by folder), topics and search; a large Obsidian folder loses its tree in the interface.
- **Importance was never written before A3.** Ideas saved earlier have none and rank after those
  that have; on this machine there are none of the owner's.
- **Connections depend on the shape of a list line.** An owner or another program that rewords a
  line under "Connections" turns it into an ordinary link without a message. X1 keeps matching
  loose (case, spacing) and the idea page shows such lines under "Other links".
- **The move of the location** copies before it switches and never deletes; it is not tested across
  drives or with a large folder yet, the old folder stays and can be mistaken for the live one, and
  undoing a move after edits goes back to the older copy. The one alias for `last_vault` bends
  SPEC's "no upgrade code" constraint.
- **`ENGRAM_LOCATION` is a second way to point Engram at a folder.** It exists in debug builds only
  and saves nothing; a release build ignores it (L1 tests that).
- **The arrangement of a collection lives in `localStorage`**, outside History and lost with the
  webview's data.
- **Removing work just built**: M1's view stubs and the `.base` item kind, K0's placeholder and
  fixture for views, and P1's restyling of `Welcome.tsx` and `Sidebar.tsx` are thrown away. Small,
  but it is cost the first plan caused.
- **S1 is larger than before** (rail, router, first run, removal of the tree) and still runs alone;
  a missed caller of the old `view` or `current` shows only at runtime. If it does not fit one
  sitting, the first-run screen is split off as S1b on the same paths, right after.
- **K1 waits for M2 and M3**, so wave 2 starts later than wave 1's other branches end; X1 and A3
  depend only on K1 and can be reordered before L1 if L1 is late.
- **Live preview is the hardest part.** Hidden syntax changes cursor movement, selection across
  widgets, IME input and undo. If N3 or N5 cannot make an element solid, it stays as styled source
  in live preview and is complete in reading mode; this is reported, not hidden.
- **The compact input**: one CodeMirror instance per mounted field (kept to the fields in use);
  Enter to send in a field that also formats lists may surprise; IME composition must not send. If
  it proves fragile in a place, that place keeps a plain text area and the fact is reported.
- **Two renderers can drift** (live preview and reading mode); shared parsers and class names
  reduce it and AC29 checks both against one fixture.
- **Applying new text in place** (`applyText`) can clash with unsaved edits; then the existing
  conflict choice is shown. A missed surface registration shows stale text, loses nothing.
- **Type inference differs from Obsidian** where `.obsidian/types.json` says otherwise. Open
  question: read that file when present.
- **Property line surgery on unusual YAML** refuses instead of guessing, so some valid notes are
  "edit in source mode" only.
- **Board undo is coarse per gesture**; a long drag is one entry.
- **Folder renames rewrite no links in notes** (found in `notes::rename_folder`); with folders out
  of the interface only the Assistant and Franziska can trigger it. Not fixed here.
- **xyflow fit**: version 13 is new here; many item cards with rendered Markdown may be slow
  (`onlyRenderVisibleElements` is the planned answer).
- **The content security policy** (K0) can still break KaTeX's inline styles or grammar loading in
  wave 3; a directive loosened to make something work is recorded with its reason.
- **Security surface**: raw HTML is not rendered, KaTeX runs with `trust` off, web images wait for a
  click, link cards never load a page. A Markdown or KaTeX parsing flaw would still run in a webview
  that can call every command, `brain_move` included; `brain_move` therefore only ever writes into
  an empty folder and deletes nothing.
- **Franziska's side is not changed here.** Her application may show or rely on `vault_parent` or
  on the word "vault" in `describe`; A2 changes Engram's answers only, and what Franziska Studio
  needs is reported to its owner, not edited.
- **Size and startup**: KaTeX fonts, language grammars and xyflow add to the bundle; measured
  before and after.
- **The Models page** comes from the shared library and can only be restyled through its variables.
- **DOM tests have no layout**: sizes, clipping and scrolling are seen in walks only.
- **AGENTS.md, README.md and ARCHITECTURE.md still describe a vault manager** until Q3; the
  revision was limited to `docs/SPEC.md`, `docs/DESIGN.md`, the plans and the history.

## Dispatches
Wave 1 was dispatched from `db34404` (P1, N1 then N2, C1 then C2, M1) and M1 is merged as
`f589744`; M2 and M3 were dispatched after it. Branch names and merges are recorded here by the
coordinator. `docs/ARCHITECTURE.md` and `docs/HANDOFF.md` are brought up to date once, in Q3; until
then the Design section above is the current design for this milestone.
