---
status: active
milestone: M5
updated: 2026-12-22
---

# M5: the second brain's architecture and presentation

Covers R28-R35, the 2026-12-22 refinements of R2-R8, R16, R17, R20, R23, N3 and N6, and AC24-AC39 of
[../SPEC.md](../SPEC.md). Look and presentation rules: [../DESIGN.md](../DESIGN.md). Facts about
Obsidian, Notion, JSON Canvas and Bases: `C:\Dev\Agentic\Reports\second-brain-apps-research.md`
(marked there as verified or not). Written against commit `fbdaa60`.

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
  `Engine::grouped` makes several writes one request. Undo merges by lines (`Applier::merge` returns
  `Merge::Lines` or `Merge::Fields`) and `Applier::apply` may refuse a result.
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

## Settled decisions
All are the agent's (2026-12-22) unless marked OWNER; none is confirmed by the owner.
- OWNER: canvas features and full Markdown and tag presentation are in scope, and the
  presentation is led by what each screen is for (two records above).
- **Files stay the only truth** ([record](../history/records/2026-12-22-canvas-and-views-as-obsidian-files.md)).
  Canvases are JSON Canvas 1.0 with no field of Engram's own; views are `.base` files in a subset
  of Obsidian Bases; frontmatter stays flat. Things that are not content (column wrapping, graph
  colour groups, open tabs, panel widths) are kept in the webview's `localStorage` per vault.
  Rejected: a database of rows; an Engram folder in the vault; own keys in `.base` or `.canvas`.
- **One note surface on CodeMirror 6**
  ([record](../history/records/2026-12-22-live-preview-on-codemirror.md)): live preview is built
  from CodeMirror decorations over the Lezer Markdown tree, in the editor that exists. Reading mode
  keeps `react-markdown`. Both share one parser module for Engram's own syntax and one set of CSS
  classes. Rejected: ProseMirror-based editors (Milkdown, Tiptap) because they own the document
  model and rewrite Markdown on save; HyperMD (CodeMirror 5, unmaintained); one renderer for both
  modes (a read-only CodeMirror for reading mode) because embeds, footnotes and tables are simpler
  and more accessible as plain DOM.
- **Canvas on `@xyflow/react`** ([record](../history/records/2026-12-22-canvas-on-xyflow.md)).
  Rejected: hand-built DOM and SVG (pan, zoom, box selection, resizing, edge routing, hit testing
  and keyboard access would all be written and tested here); tldraw (own licence with a watermark,
  own document format); Excalidraw (drawing tool, own format).
- **Views are evaluated in Rust**, next to the index, so the UI, the Assistant and Franziska get the
  same rows. The filter language is a documented subset (below); an expression outside it stops the
  view with a message. Rejected: evaluating in the UI (two evaluators once the Assistant reads views).
- **Property types are inferred from YAML values**, never stored: number, boolean, `YYYY-MM-DD`,
  `YYYY-MM-DDTHH:MM[:SS]`, sequence, `tags`, else text. A name's type across the vault (for a new
  empty value and for columns) is the most frequent one. Rejected: reading or writing
  `.obsidian/types.json` (a file the app would then depend on; see open questions).
- **Property edits are line surgery**: the lines of one top-level key are replaced; the rest of the
  frontmatter is not parsed and re-emitted. Rejected: re-serialising the YAML (loses comments,
  order and quoting).
- **Images from the web load only after a click** ("Show image from example.org"); images from the
  vault load at once through a `vault` URI scheme served by the engine with the containment check
  of N2. Reason: a note written from a source by the AI could carry an image address that leaks
  text when fetched. Rejected: Tauri's asset protocol with a scope widened per vault (a second
  containment rule next to `Vault::abs`).
- **What is deferred**
  ([record](../history/records/2026-12-22-second-brain-milestone-scope.md)), each with its reason:
  | Deferred | Reason | Until then |
  |---|---|---|
  | Light theme | Every view would need a second visual pass and review; the tokens are made ready | Dark only |
  | Split panes | Needs pane groups in the store and two live editors; the side peek covers "two things at once" | Tabs and peek |
  | Live web page cards | Loads arbitrary pages inside the app (network on open, a security surface with `csp: null`) | Link card with the address, opens the browser |
  | PDF, audio and video cards and embeds | A PDF viewer is a dependency of its own | File card with name, opens with the system |
  | Group background images | Rare; three fields | Kept in the file, not drawn |
  | Table-view cards on a canvas, canvas and view embeds in a note | Depend on two features finished late in the milestone | Link card |
  | Bases formulas, summaries, list, map and board layouts | An expression language and three more layouts beyond the table views chosen | Kept in the file; a formula column says "not supported" |
  | Mermaid | Largest dependency by far (16.7 MB unpacked, 13.0.0) for one element | Shown as code |
  | Cell-by-cell table editing in a note | An editor of its own | Table renders; the cursor inside shows its source |
  | Changing canvases and views by instruction | Reading comes first; writing needs a review form for layouts | Assistant reads them |
  | Tab drag-reorder, stacked tabs, vault-wide property rename | Not needed for the milestone's criteria | - |
  PNG export of a canvas is in, as the last and droppable canvas task (C4).

### Libraries
Versions and licences read from the npm registry and crates.io on 2026-12-22 (verified); API
statements are from the libraries' documentation as remembered unless marked, so each first task
that uses one starts by checking the named calls against the current docs.

| Purpose | Choice | Weighed and rejected |
|---|---|---|
| Live preview | `@codemirror/view` 6.44 decorations (already here) plus `@lezer/markdown` 1.8.3 (MIT) as a direct dependency for the inline and block extensions | Milkdown, Tiptap, HyperMD (above) |
| Code colouring | `@codemirror/language-data` 6.5.2 (MIT): Lezer grammars loaded on demand, used by the editor (`markdown({ codeLanguages })`) and by reading mode (`highlightTree` from `@lezer/highlight`, already here) | Shiki 4.8.2 (MIT): a second tokenizer and theme system beside the editor's, so code would look different in the two modes |
| Math | `katex` 0.19.1 (MIT) called directly, with `remark-math` 6.0.0 (MIT) to find math in reading mode | MathJax (larger, slower to typeset); `rehype-katex` 7.0.1 (pins its own KaTeX line; one small component replaces it) |
| Canvas surface | `@xyflow/react` 13.1.0 (MIT). Verified on reactflow.dev (v13): `snapToGrid`, `snapGrid`, `fitView`, `selectionOnDrag`, `panOnScroll`, `panOnDrag`, `minZoom`, `maxZoom`, `onlyRenderVisibleElements`, `nodesDraggable`, `connectionMode`, `multiSelectionKeyCode`, `deleteKeyCode`, `<NodeResizer />`. Not built in: snapping to other cards, align and distribute, undo, export | Hand-built, tldraw, Excalidraw (above) |
| Canvas PNG | `html-to-image` 2.2.5 (MIT), only in C4 | None needed if C4 is dropped |
| YAML in Rust (frontmatter values, `.base`) | `serde_norway` 0.9.42 (maintained fork of `serde_yaml`: ordered `Mapping`, `Value`, serialising) | `serde_yaml` 0.9.34 (deprecated), `serde_yml` (unmaintained), `serde-saphyr` 3.1.0 (pure Rust; serialising a kept tree not confirmed), the existing hand parser (no numbers, booleans or nesting) |
| DOM tests | `jsdom` 31.3.0 and `@testing-library/react` 16.3.3 (both MIT), chosen per test file with `// @vitest-environment jsdom`; node stays the default | `happy-dom` 21.0.4 (faster, less complete); a browser runner (heavier than the need) |
| Presentation check | A vitest file that reads the style sheets and component sources | `stylelint` 18.2.0 (cannot see sizes and colours in `.tsx`; one more tool and config) |
| Tag tree, property strip, table, tabs, hover preview, peek | Own components on the shared ones in `design/ui.tsx` | A data-grid library (the table has six behaviours; rows use `content-visibility` as the review list does) |

## Design
### Components
| Component | Responsibility | Location |
|---|---|---|
| `markdown` (Rust) | Typed frontmatter values (`PropValue`), block ids, heading and block anchors, tag scanning and rewriting, property line surgery. Pure | `src-tauri/src/markdown.rs`, new `src-tauri/src/props.rs` |
| `vault` | `ItemKind { Note, Canvas, Base }`, `is_item_path`, listing of items | `src-tauri/src/vault.rs` |
| `index` | Per note: properties, ctime, block ids; tag tree with inherited counts; per canvas: the notes it shows; property catalogue (name, type, count) | `src-tauri/src/index.rs` |
| `notes::Workspace` | Reads and writes items of all three kinds through the one recorded write path; rename rewrites canvas `file` cards | `src-tauri/src/notes.rs` |
| `views` (new) | `.base` subset: parse to `BaseDef`, filter expressions, evaluate over the index, merge a changed `BaseDef` back into the kept YAML tree | `src-tauri/src/views/{mod,expr,query,tests}.rs` |
| `engine` | New operations: properties, tags, items, views, sections; tag rename as one `grouped` request; validation of a canvas or view before a write and after an undo merge | `src-tauri/src/engine/{properties,tags,items,views}.rs`, `engine/history.rs` |
| `commands` | Thin commands for the same | `src-tauri/src/commands/{properties,tags,items,views}.rs` |
| `core/markdown` (UI, pure) | Engram's syntax on top of CommonMark and GFM: wikilink parts, embeds, tags, callouts, highlight, comments, footnotes, math spans, image sizes; the frozen class names | `src/core/markdown/**` |
| Note editor | Live preview and source mode: Lezer extensions, inline and block decorations, widgets, completion, task toggling | `src/features/notes/editor/**` |
| Reading mode | `Markdown` component with the full element set, embeds, hover preview, heading scrolling | `src/design/Markdown.tsx`, `src/features/notes/reading/**`, `src/design/content.css` |
| Properties | The strip and its typed inputs | `src/features/notes/properties/**` |
| Tags | Tree pane, rename and merge dialog | `src/features/tags/**` |
| Views | Table and cards layouts, view toolbar, cell editors | `src/features/views/**` |
| Canvas | Pure model (types, load and save, operations, undo); the xyflow surface; tools | `src/features/canvas/{model,surface,tools}/**` |
| Shell | Tabs, peek, panel toggles, item routing, quick switcher | `src/app/**`, `src/core/store.ts` |
| Design | Tokens, base, controls, shell and content style sheets; shared components and states | `src/design/**` |

Dependency direction. Rust: `commands`, `link`, `ai::assistant` -> `engine` -> `views`, `notes` ->
`index` -> `vault`, `markdown`, `props`; `views` depends on `index` and `props` only. UI: `app` ->
`features/*` -> `design`, `core`; `core/markdown` depends on nothing in the project; features do
not import each other, with three named exceptions that go through components exported for the
purpose: any feature may render `design/Markdown` and open `store.peek`; `canvas/surface` and
`views` may mount `features/notes/NoteSurface`; nothing imports `canvas` or `views` except the
shell's router.

### Parser and index changes (M1)
- `FmValue` is replaced by `PropValue { Text, Number, Checkbox, Date, DateTime, List, Tags }`,
  read with `serde_norway` from the frontmatter block. A block that fails to parse falls back to
  the old line reader for `type`, `tags` and `aliases` and marks the note `frontmatter_broken`.
  Nested maps are kept as `Text` of their source and marked not editable.
- `props::set(src, key, Option<PropValue>) -> String` and `props::rename(src, from, to)`: find the
  line range of a top-level key (a line at column 0 matching `key:` up to the next column-0 key or
  the closing `---`), replace only it; create the block when the note has none. Keeps CRLF, BOM and
  the other lines byte for byte.
- `Link` gains `block: Option<String>`; `Parsed` gains `blocks: Vec<(String, usize)>` (`^id` at a
  line's end). `Index::anchor(path, anchor) -> Option<usize>` and
  `Index::section(path, anchor, limit) -> (String, usize)`.
- `NoteRec` gains `props: Vec<(String, PropValue)>`, `ctime`, `blocks`. `Index::tag_tree()` builds
  the tree from `a/b` names with own and inherited counts; `Index::notes_with_tag(tag)` includes
  children. `Index::props_catalogue()`.
- `markdown::rewrite_tag(src, from, to)` uses the same body-line walk as `scan_links` (so code is
  skipped) and `props::set` for the frontmatter list.
- Tasks are not indexed: ticking a box is a text edit of that line by the UI.

### `.canvas` and `.base` as vault items (M1, M3)
- `vault::is_item_path` admits `.md`, `.canvas`, `.base`; `is_note_path` stays for what the note
  index holds. `Listing` gains `files: ItemMeta[] { path, name, folder, kind, mtime }`.
- `Workspace::{read_item, save_item, create_item}` use `new_file` and `replace_file`, so the journal
  records them as `kind: "note"` with the path as id, as today; rename, delete, `put_back`,
  `content_of` and `move_back` accept all three kinds. The History view labels an entry by its
  extension.
- `save_item` validates first: a canvas must be JSON with `nodes` and `edges` arrays whose members
  have the required JSON Canvas fields; a view must parse as YAML. Unknown fields pass.
- Undo of a canvas change merges by lines; the canvas model writes one card or connection per line
  in a fixed key order so that such merges are meaningful. The engine's `Applier::apply` validates
  the merged text and refuses an invalid one, which the journal reports as a conflict to settle.
- Renaming or moving a note rewrites `file` (and keeps `subpath`) in every canvas that shows it,
  inside the same request as the wikilink rewrites. The index keeps, per canvas, the note paths it
  shows (for this and for R7).
- The watcher and `external_change` treat the two kinds like notes.

### Supported part of Bases (V1)
Top level: `filters`, `properties.<id>.displayName`, `views[]`. Per view: `type` (`table`,
`cards`), `name`, `limit`, `filters`, `order` (the columns), `sort[] { property, direction }`,
`groupBy { property, direction }`, `columnSize`. Kept untouched: `formulas`, `summaries`, every
other key, other view types (listed in the tab strip as "not supported here"). Filters: `and`,
`or`, `not` objects over expression strings `left op right` with `==`, `!=`, `>`, `>=`, `<`, `<=`,
a leading `!`, literals (string, number, `true`, `false`, a date string), and the calls
`file.hasTag(...)`, `file.inFolder(...)`, `file.hasLink(...)`, `<prop>.contains(...)`,
`<prop>.isEmpty()`. Property ids: `name` or `note.name`, `file.name`, `file.path`, `file.folder`,
`file.ext`, `file.mtime`, `file.ctime`, `file.tags`. `sort` and `columnSize` are remembered from
real files, not from the documentation read (unverified): V1 starts by confirming every key above
against help.obsidian.md/bases/syntax and a file written by Obsidian 1.9 or later if one is at hand,
and corrects this list and the fixture before coding.

### Store change for tabs (S1)
```ts
type Tab = { id: number; path: string; kind: "note" | "canvas" | "base"; trail: string[] };
// replaces current and trail
tabs: Tab[]; active: number | null;
peek: { path: string } | null;
panels: { left: boolean; right: boolean };
open(path, opts?: { newTab?: boolean; anchor?: string }): void;   // reuses the active tab unless newTab
closeTab(id): void; activate(id): void; openPeek(path): void; closePeek(): void;
```
`currentPath()` is a selector on the active tab; `flush` and `insertLink` belong to the active
tab's surface and `open`, `closeTab` and `activate` await `flush` first. Tabs, the active one and
the panel switches are saved per vault in `localStorage` and restored when their files still exist.
`NotesView` renders the tab strip and, by the active tab's kind, `NoteSurface`, `CanvasView` or
`BaseView`. Below 1100px both panels start closed and open over the content.

### Frozen interfaces
Fixed by M1 (commands registered, bodies stubbed where a later task fills them), K0 (fixtures) and
N1 (class names). A worker that needs a change reports it to the coordinator; it does not edit them.

| Command (UI name in `src/core/api/<area>.ts`) | Returns | Filled by |
|---|---|---|
| `notes_list` | `Listing { notes, folders, tags, files }`; `NoteMeta` gains `aliases` | M1 |
| `note_read` | `NoteDoc` gains `properties: { key, value: PropValue, editable }[]`, `frontmatter_broken` | M1 |
| `note_section(path, anchor \| null, limit)` | `{ text, line \| null, found }` | M1 |
| `property_set(path, key, value \| null, base_hash)`, `property_rename(path, from, to, base_hash)` | `NoteDoc` | M2 |
| `properties_catalogue()` | `{ key, type, count }[]` | M1 |
| `tags_tree()` | `TagNode { tag, name, own, count, children }[]` | M1 |
| `tag_rename(from, to)` | `{ notes: number, request: number }` | M2 |
| `daily_note(date \| null)`, `templates_list()`, `note_create(..., template)` accepting a template path | path; `{ name, path }[]` | M2 |
| `item_read(path)`, `item_save(path, content, base_hash)`, `item_create(folder, name, kind, content \| null)` | `ItemDoc { path, kind, content, hash, mtime }`; path | M3 |
| `view_def(path)`, `view_query(path, view, def \| null)`, `view_save(path, def, base_hash)`, `view_create_from({ tag } \| { type } \| { folder })` | `BaseDef`; `ViewResult { columns[], groups[{ key, count, rows[{ path, name, kind, cells[] }] }], total, unsupported[] }`; `ItemDoc`; path | V1 |
| `vault://` scheme | Bytes of an image inside the open vault | M3 |

`PropValue` in JSON: `{ type: "text" | "number" | "checkbox" | "date" | "datetime" | "list" | "tags", value }`.
Fixtures: `scripts/sample-vault/` (Markdown tour, typed properties, nested tags, `Reading.base`,
`Map.canvas` from the JSON Canvas sample, an image), read by Rust tests with `include_str!` and
copied to a temp folder by `scripts/sample-vault.mjs` for walks.

## Tasks
`[P]` marks a task that runs beside others of its wave. Every UI task states its visual and
interaction criteria from DESIGN.md and its AC before coding, and ends with the walk of its own
part at 1280x800 and 860x560.

**Wave 0 (coordinator, alone)**
- [ ] K0 Prepare the base - needs: M4 E6 merged or its files agreed (see risks); owns: `package.json`, `pnpm-lock.yaml`, `src-tauri/Cargo.toml`, `Cargo.lock`, `vite.config.ts`, `scripts/**`, `src/core/api.ts` -> `src/core/api/{index,app,notes,search,ai,history,requests,settings}.ts`; done when: dependencies of the Libraries table are added (`@lezer/markdown`, `@codemirror/language-data`, `katex`, `remark-math`, `@xyflow/react`, `html-to-image`; dev: `jsdom`, `@testing-library/react`; Rust: `serde_norway`), vitest includes `*.test.tsx`, the API client is split by area with `index.ts` re-exporting the same names, the sample vault and its script exist, behaviour is unchanged; verify: `pnpm verify`

**Wave 1**
- [ ] P1 [P] Tokens, split and the mechanical check - needs: K0; owns: `src/**` except `src/core/api/**`, `src/core/markdown/**`, `src/features/canvas/**`, `src/agent-kit/**`; done when: `src/design/{tokens,base,controls,shell,content}.css` and one `<area>.css` per feature folder replace `app.css` (imported by the feature's root component), every size, weight, distance and colour is a token of DESIGN.md (nearest value; a mapping table in the commit message), `Editor.tsx` holds no literals, `src/design/presentation.test.ts` passes, and the app looks the same apart from the snapped values; verify: `pnpm test presentation` (AC31), `pnpm verify`, screenshots of each view before and after at 1280x800
- [ ] P2 Shared components and states - needs: P1; owns: `src/design/ui.tsx`, `src/design/controls.css`, `src/design/*.test.tsx`; done when: `Pill`, `Chip`, `IconButton`, `RevealGroup`, `EmptyState`, `LoadingRows`, `ErrorState`, `TabStrip`, `Menu`, `SidePanel` and the focus mark exist as DESIGN.md describes, each with a DOM test of its states and keyboard behaviour; verify: `pnpm test design`, `pnpm verify`
- [ ] M1 [P] Note model and the frozen command surface - needs: K0; owns: `src-tauri/src/{markdown.rs,props.rs,vault.rs,index.rs,notes.rs,watch.rs,lib.rs}`, `src-tauri/src/commands/**`, `src-tauri/src/engine/{mod,notes,vault,query}.rs`, `src/core/api/{notes,properties,tags,items,views}.ts`; done when: the parser and index changes above are in, `Listing.files` is filled, every command of the frozen table is registered (stubs return a "not built yet" error), AC26 and the reading half of AC24 and AC25 pass, `bench_index` still meets N3; verify: `cargo test props_ tags_ anchor_`, `cargo test bench_index -- --ignored --nocapture`, `pnpm verify`
- [ ] M2 [P] Property and tag operations, daily and templates - needs: M1; owns: `src-tauri/src/engine/{properties,tags}.rs`, `src-tauri/src/commands/{properties,tags}.rs` (bodies), `props.rs` (writing half); done when: AC24 and AC25 in full; `daily_note(date)`, `templates_list` and template variables work; verify: `cargo test props_ tags_ daily_ template_`, `pnpm verify`
- [ ] M3 [P] Canvases and views as vault items - needs: M1; owns: `src-tauri/src/engine/{items,history}.rs`, `src-tauri/src/commands/items.rs` (bodies), `src-tauri/src/changes.rs`, the `vault://` handler in a new `src-tauri/src/assets.rs` (its one registration line in `lib.rs` goes through the coordinator); done when: AC27; an image of the sample vault is served and a path outside it refused; verify: `cargo test items_ path_ history_`, `pnpm verify`
- [ ] N1 [P] Markdown core for the UI - needs: K0; owns: `src/core/markdown/**`; done when: pure functions and Lezer extensions exist for wikilink parts, embeds, tags, callouts (types, aliases, fold), highlight, comments, footnotes, math spans, image sizes, with `classes.ts` naming every `.md-*` class both renderers use; the recognising half of AC29 passes; verify: `pnpm test markdown`
- [ ] C1 [P] Canvas model - needs: K0; owns: `src/features/canvas/model/**`; done when: AC30 (types for JSON Canvas 1.0, lossless load and save with one item per line, operations, snapping maths, undo stack, text outline for the Assistant's fixture); verify: `pnpm test canvas`
- [ ] S1 Tabs, peek, panels and item routing - needs: P2, M1; owns: `src/core/store.ts`, `src/app/**`, `src/features/notes/{NotesView,Sidebar,ConnectionsPanel}.tsx`, `src/design/shell.css`, placeholder roots `src/features/{canvas/CanvasView,views/BaseView,tags/TagsPane,notes/properties/PropertyStrip}.tsx`; done when: the store change above is in and every caller of `current`, `trail`, `flush`, `insertLink` is moved; the tree lists canvases and views and opens them as tabs showing a placeholder; the peek shows a note; both panels have a toggle (button and Ctrl+Alt+Left / Right) at every width; the files pane has a Files and a Tags switch; tabs are restored; verify: `pnpm test store`, walk of the shell at both sizes, `pnpm verify`

**Wave 2** (after S1, M2, M3, N1, C1 are merged and `pnpm verify` is green)
- [ ] N2 [P] Live preview, inline - needs: N1, S1; owns: `src/features/notes/editor/**` (from `Editor.tsx`); done when: headings, emphasis, strike, highlight, comments, inline code, links, wikilinks (alias, heading, block; unresolved dimmed), tags as pills, footnote references and inline math are formatted with their syntax hidden unless the selection touches the element; source mode is the same editor without the decorations; completion and Ctrl+click still work; decoration tests pass on `EditorState` alone; verify: `pnpm test editor`, walk
- [ ] N3 Live preview, blocks - needs: N2; owns: same; done when: lists and task boxes (click and Space write the file), quotes, callouts with icon and fold, tables (rendered; source when the cursor is inside), code blocks coloured by language, rules, images with sizes (web images behind a click), block math, note, heading and block embeds (rendered with `design/Markdown`, depth limit 3, a cycle shows a notice) and footnote definitions are in; the live-preview half of AC29 passes; a 3,000-line note types without visible delay (measured keypress to paint under 50 ms on the owner's machine); verify: `pnpm test editor markdown`, walk
- [ ] N4 [P] Reading mode, modes and the column - needs: N1, S1; owns: `src/design/Markdown.tsx`, `src/design/content.css`, `src/features/notes/reading/**`, `src/features/notes/{NoteView,NoteSurface}.tsx`, `src/features/notes/notes.css`; done when: reading mode shows every element of R28 from the shared parsers and classes (reading half of AC29); `NoteSurface` (title, strip slot, body in the 700px column, three modes on Ctrl+E with the place kept) is the component the tab, the peek and other features mount; heading links scroll; the link preview works by hover and by keyboard; loading, empty and conflict states are built from the shared components; verify: `pnpm test markdown reading`, walk
- [ ] T1 [P] Property strip - needs: M2, S1; owns: `src/features/notes/properties/**`; done when: the strip shows typed properties with inputs per type (text, number, checkbox, date, date and time, list, tag and alias pills with completion from the catalogue), adds, renames and removes by keyboard, shows "Empty" and the broken-frontmatter notice, and each change is one history entry; DOM tests cover every type and state; verify: `pnpm test properties`, walk
- [ ] T2 Tags pane and rename - needs: T1 (same worker), M2; owns: `src/features/tags/**`; done when: the tree with counts, sort by name or count, keyboard movement, narrowing the note list, and rename or merge with a preview of the number of notes and an Undo toast are in; empty state; verify: `pnpm test tags`, walk
- [ ] V1 [P] View engine - needs: M1 (may start in wave 1); owns: `src-tauri/src/views/**`, `src-tauri/src/engine/views.rs`, `src-tauri/src/commands/views.rs` (bodies); done when: AC28 and the view bench of N3; the supported-part list above is corrected against the documentation and written in the module's header comment; verify: `cargo test views_`, `cargo test bench_view -- --ignored --nocapture`, `pnpm verify`
- [ ] V2 [P] Table layout and view controls - needs: S1, the frozen `ViewResult` (V1 for the walk); owns: `src/features/views/**` except `cards/**` and `cells/**`; done when: several views of one file as a quiet tab strip; the table with sticky header, sideways scroll inside the pane, column resize, reorder, hide and wrap; filter, sort and group editors that write the file through `view_save`; counts per group; the four states; a row opens the peek; verify: `pnpm test views`, walk
- [ ] V3 Cell editing and cards - needs: V2; owns: `src/features/views/{cards,cells}/**`; done when: cells edit by type with Enter, Escape and Tab through `property_set`; the cards layout shows the name and the chosen properties; verify: `pnpm test views`, walk (AC34 minus the entry points)
- [ ] C2 [P] Canvas surface - needs: C1, M3, S1; owns: `src/features/canvas/{surface/**,CanvasView.tsx,canvas.css}`; done when: after checking the xyflow 13 calls it uses against its docs, a canvas file opens with text, note, link, image, group and unknown cards and its connections (sides, ends, labels, colours); pan, zoom, fit, zoom to selection; select, box-select, move, resize, connect, delete; autosave through `item_save` with the conflict choice and reload on outside change; text cards edit in a plain text area for now; read-only mode; keyboard access to cards; empty and error states; verify: `pnpm test canvas`, walk
- [ ] C3 Canvas tools - needs: C2; owns: `src/features/canvas/tools/**`; done when: the toolbar and menus add cards (text, note by picker, link, image from the vault), make and name groups, set colours, align, distribute and arrange, duplicate (also Alt+drag), snap to grid and to cards with guide lines, convert a text card to a note, narrow a note card to a heading, undo and redo (Ctrl+Z, Ctrl+Shift+Z); verify: walk (AC35 minus the note editor in cards)
- [ ] C4 PNG export (droppable) - needs: C3; owns: `src/features/canvas/tools/export.ts`; done when: "Export as image" saves the whole board through the save dialog; dropped without replacement if it takes more than the rest of a sitting; verify: walk
- [ ] G1 [P] Graph by tag - needs: S1, M1; owns: `src/features/graph/**`; done when: a tag chooser (nested tags included) filters the graph, colour groups by tag or type recolour nodes and are remembered, the controls sit in a panel that opens on demand, loading and empty states exist; verify: `pnpm test graph`, walk

**Wave 3** (after wave 2 is merged and green)
- [ ] S2 [P] Switcher, tab keys, daily and templates - needs: wave 2; owns: `src/app/**`, `src/core/store.ts`, `src/features/notes/Sidebar.tsx`; done when: "Open as table" on a folder and on a note type calls the views feature's `createViewFrom`; the switcher matches aliases, lists canvases and views, shows recents, Ctrl+Enter opens a new tab; Ctrl+W, Ctrl+Tab, Ctrl+click and middle click work; a daily note shows previous and next; the new-note dialog lists the templates of `Templates`; verify: `pnpm test store palette`, walk (AC36)
- [ ] I1 [P] Joins between features - needs: wave 2; owns: `src/features/{tags,views,canvas}/**`, `src/features/notes/{ConnectionsPanel.tsx,reading/**}`; done when: the views feature exports `createViewFrom` and "Open as table" on a tag opens the created view; canvas text cards edit with `NoteSurface`'s editor and note cards open the peek on double click; a canvas or view embedded in a note shows as a link card; the connections panel lists the canvases a note is on; verify: walk (rest of AC34, AC35)
- [ ] A1 [P] Assistant tools - needs: M2, M3, V1, C1's outline format; owns: `src-tauri/src/ai/assistant.rs`; done when: tools `set_properties`, `list_tags`, `rename_tag`, `read_canvas`, `read_view` exist, `list_notes` names canvases and views, a tag rename counts as named by the user for the destructive guard, and the assistant part of AC37 passes; verify: `cargo test assistant_`
- [ ] A2 [P] Franziska reads the new things - needs: M2, M3, V1; owns: `src-tauri/src/link/**`; done when: `describe` and `read` cover properties, the tag tree, canvases and views, and `action` covers property and tag changes (connection part of AC37); verify: `cargo test connect_`
- [ ] A3 [P] Typed properties from "Add a source" - needs: M1; owns: `src-tauri/src/ai/{source,ingest}.rs`, `src-tauri/src/notes.rs` (`template` only); done when: source, idea and concept notes and the built-in templates write `type`, `created` as a date, `source` as a quoted link and `tags` as a list that read back typed (source part of AC37); verify: `cargo test source_ ingest_`
- [ ] P3 [P] Presentation pass: Assistant, Add a source, Review - needs: P2; owns: `src/features/{assistant,ingest,review}/**`; done when: each view follows its row of the focal table, uses the shared states, aligns to the pane edge and passes its walk at both sizes; verify: `pnpm test presentation`, walk
- [ ] P4 [P] Presentation pass: Health, History, Settings, Models mapping, Welcome, top bar, dialogs - needs: P2; owns: `src/features/{health,history,settings,models}/**`, `src/app/{TopBar,Welcome,Toasts}.tsx` (after S2 is merged, or by S2's worker); done when: as P3; the `--ak` variables map to the tokens; verify: as P3
- [ ] Q1 Walks - needs: all above; owns: nothing (fixes go to the owner of the path); done when: AC32 to AC36 observed at both sizes with text evidence, keyboard and the empty, loading and error states included; verify: runtime walks with `scripts/devtools.mjs` on the sample vault
- [ ] Q2 Independent visual review - needs: Q1; done when: the evidence pack of AC38 is captured by a script (out of Git), contrast and focus are measured, the `ux-critic` agent has reviewed it against DESIGN.md, and findings are fixed or rejected with reasons in at most two rounds; verify: AC38
- [ ] Q3 Close - needs: Q2; owns: `docs/**`; done when: `docs/ARCHITECTURE.md` describes the engine and this milestone's components, `docs/HANDOFF.md` is rewritten, `docs/DEVELOPMENT.md` names the sample vault and DOM tests, criteria are ticked only as observed, AC39 is handed to the owner, `pnpm app:build` passes and `Engram.lnk` is refreshed, this plan is archived; verify: `pnpm verify`, `pnpm app:build`

## Parallelism and ownership
| Wave | Runs together | Join |
|---|---|---|
| 0 | K0 (coordinator) | `pnpm verify` |
| 1 | Worker A: P1 then P2. Worker B: M1, then M2 and M3 beside each other (B and one more). Worker C: N1. Worker D: C1. V1 may start once M1 is merged. Last and alone: S1 | Merge order K0, M1, P1, N1, C1, P2, M2, M3, S1; `pnpm verify` and a short shell walk after S1 |
| 2 | Up to six: N2 then N3; N4; T1 then T2; V1 (if not done) then V2 then V3 (V2 can start on the fixture result); C2, C3, C4; G1 | Merge order V1, T1, N4, N2, G1, V2, C2, T2, N3, V3, C3, C4; `pnpm verify` after each |
| 3 | S2, I1, A1, A2, A3, P3, P4 together (P4's `src/app` files after S2); then Q1, Q2, Q3 in sequence | `pnpm verify`, walks, review |

Shared files and who may edit them:

| File | Wave 0 | Wave 1 | Wave 2 | Wave 3 |
|---|---|---|---|---|
| `package.json`, `pnpm-lock.yaml`, `Cargo.toml`, `Cargo.lock`, `vite.config.ts`, `tauri*.conf.json`, `capabilities/**` | K0 | coordinator | coordinator | coordinator |
| `src-tauri/src/lib.rs`, `commands/mod.rs` | - | M1 | coordinator | coordinator |
| `src-tauri/src/{index.rs,markdown.rs,notes.rs,vault.rs}` | - | M1 (then `props.rs` writing half: M2) | coordinator | A3 (`notes.rs` `template` only) |
| `src/core/store.ts`, `src/app/**` | - | P1 (styles and imports only), then S1 | coordinator | S2 |
| `src/core/api/<area>.ts` | K0 | M1 | the area's worker adds nothing: the surface is frozen | coordinator |
| `src/design/{tokens,base,controls,shell}.css`, `ui.tsx` | - | P1, P2, S1 (`shell.css`) | coordinator | coordinator |
| `docs/**` | this plan | coordinator | coordinator | Q3 |

A dependency is added only by the coordinator, in K0. A worker who finds it needs another stops that
part, reports the package, version, licence and reason, and continues with the rest. Each worker
runs in its own worktree on a branch cut from the last green merge, edits only its owned paths and
commits locally; dispatches (base, branch, merge) are recorded at the end of this file as in M4.

## Verification
| Criterion | Check | Task |
|---|---|---|
| AC24, AC25 | `cargo test props_ tags_` | M1, M2 |
| AC26 | `cargo test anchor_` | M1 |
| AC27 | `cargo test items_` | M3 |
| AC28, N3 (views) | `cargo test views_`, `cargo test bench_view -- --ignored --nocapture` | V1 |
| AC29 | `pnpm test markdown editor reading` | N1, N3, N4 |
| AC30 | `pnpm test canvas` | C1 |
| AC31 | `pnpm test presentation` | P1, then every UI task |
| AC32 to AC36 | Runtime walks on the sample vault at 1280x800 and 860x560 | Q1 |
| AC37 | `cargo test assistant_ connect_ source_` | A1, A2, A3 |
| AC38 | Evidence pack, measured contrast and focus, `ux-critic` review | Q2 |
| AC39 | Human, in Obsidian | owner, after Q3 |

Polish criteria that stay in this plan (not in SPEC): keypress to paint under 50 ms in a 3,000-line
note; a canvas of 300 cards pans without visible stutter; first paint of a view of 500 rows under
300 ms; startup time not more than 15% above the value measured before K0; no layout shift when
hover controls appear.

Not verifiable by agents: AC39 (needs Obsidian and the owner's eye), real-DPI sharpness and the feel
of live preview while typing (`Check: human` in spirit; the walk measures proxies).

## Open questions and risks
None of these is accepted by the owner; none has been put to the owner yet.
- **Table views may be unwanted**: the owner asked to study Notion's tables, not in words to build
  table views; putting them in scope is the agent's choice
  ([record](../history/records/2026-12-22-table-views-in-scope.md)). They can be dropped alone: V1
  to V3, the view parts of M1, M3, I1, A1 and A2, and R31.
- **Requirements beyond the owner's words**: typed property editing, tag rename, tabs, the peek,
  daily previous and next and the templates folder are the agent's proposals (SPEC open questions).
- **Live preview is the hardest part.** Hidden syntax changes cursor movement, selection across
  widgets, IME input and undo; block widgets must come from a state field and change line heights.
  If N3 cannot make an element solid, that element stays as styled source in live preview and is
  complete in reading mode; this is reported, not hidden.
- **Two renderers can drift**: live preview and reading mode may show the same element differently.
  Shared parsers and class names reduce it; AC29 checks both against one fixture.
- **Bases keys not confirmed**: `sort` and `columnSize` are from memory; Obsidian may rewrite or
  drop what it does not expect, and its own save drops comments as Engram's will. Only AC39 shows
  whether a view made here looks the same there.
- **Type inference differs from Obsidian** where `.obsidian/types.json` says otherwise (a year
  stored as a number but typed as text there). Open question: read that file when present.
- **Property line surgery on unusual YAML** (multi-line scalars, flow maps over several lines, tabs,
  a key that appears twice) can pick the wrong range; such a note must be detected and treated as
  not editable rather than rewritten.
- **Undo of canvas changes** depends on one item per line; a merge that gives invalid JSON becomes a
  conflict the user settles between two whole files, which is coarse.
- **History grows faster**: every autosave of a canvas records the whole file before and after;
  dragging cards for an hour makes many records. The save is debounced; no pruning exists.
- **xyflow fit**: version 13 is new here; its groups are parents while JSON Canvas groups are plain
  rectangles (cards are grouped by geometry in the model instead); many note cards with rendered
  Markdown may be slow (`onlyRenderVisibleElements` is the planned answer).
- **The tab store change touches every feature** that reads `current` or the two hooks; S1 runs
  alone for that reason, and a missed caller shows only at runtime.
- **M4 runs beside this**: A1, A2, A3, P3 and P4 edit files M4 still changes. K0 must be cut after
  E6, or the coordinator must hold those tasks until it is.
- **Security surface**: `csp: null` stays; raw HTML is not rendered, KaTeX runs with `trust` off,
  web images wait for a click, link cards never load a page. A Markdown or KaTeX parsing flaw would
  still run in a webview that can call every command.
- **Size and startup**: KaTeX fonts, language grammars and xyflow add to the bundle; grammars and
  KaTeX are loaded on first use. Startup is measured before and after.
- **The Models page** comes from the shared `agent-kit` library and is outside the mechanical check;
  it can only be restyled through its variables.
- **DOM tests are new here**: jsdom has no layout, so sizes, clipping and scrolling are still only
  seen in walks.

## Dispatches
None yet. `docs/ARCHITECTURE.md` and `docs/HANDOFF.md` are brought up to date once, in Q3; until
then the Design section above is the current design for this milestone.
