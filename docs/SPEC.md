---
status: draft
updated: 2026-12-22
---

# Specification: engram

Required product behavior: what must be true and why, not how. Design is in
[ARCHITECTURE.md](ARCHITECTURE.md), work in [PLAN.md](PLAN.md). Requirements and acceptance criteria
exist only here (no separate PRD or requirements document); other documents refer to their ids.
Lasting behavior only; per-change visual detail belongs in design, plan or tests.

## Objective
The owner reads books, watches talks and collects articles, and wants what they learn to end up as a
connected, durable knowledge base (a "second brain") instead of scattered highlights. Engram is a
desktop application that creates and manages such a knowledge base as a folder of plain Markdown
notes, makes the connections between notes visible and easy to follow, and uses an AI model to turn
long sources (book chapters, transcripts, articles) into linked idea notes that the owner reviews.
Success: a book chapter dropped into the app becomes, within minutes, a source summary plus a set of
atomic idea notes linked to each other and to existing notes, and the whole vault stays readable and
editable in any Markdown tool, including Obsidian, without Engram.

## Users and scenarios
One user (the owner) on Windows. Prioritized journeys; a P1 scenario delivered alone is usable.

### S1 (P1): Keep a vault of linked notes
Create a vault under `C:\Knowledge`, write notes in Markdown, link them with `[[wikilinks]]`, tag
them, rename and move them without breaking links, find them by name or content. Independent check:
create a vault, write two linked notes, rename one, search for a phrase.

### S2 (P1): Ingest a source with AI
Add a book chapter, transcript or article (file or pasted text). The app extracts a summary and atomic
ideas with a model, proposes them for review, and writes the accepted ones as notes linked to the
source, to shared concepts and to existing notes. Independent check: ingest a text file against a
scripted model and inspect the written notes.

### S3 (P1): Explore connections
For any note see what links to it, what it links to, notes that mention it without linking, and
related notes; see the vault as a graph, globally and around one note. Independent check: open a note
with known links and compare the panels and the graph with the files.

### S4 (P2): Ask the knowledge base
Ask a question in natural language; get an answer grounded in the vault's notes with links to the
notes used; keep a useful answer as a note. Independent check: ask a question against a scripted model
and confirm the cited notes exist and were retrieved.

### S5 (P2): Keep the vault healthy
See unresolved links, orphan notes and untagged or empty notes, and fix them (create the missing
note, open the orphan). Independent check: a vault with one broken link and one orphan lists both.

### S7 (P1): Tell Engram what to do
Type an instruction, such as "extract the key insights from this chapter with examples and action
steps and add them to my second brain", or a question. Engram's own AI works out the steps and does
the work. Clear requests are simply done and can be undone; when the result is a set of suggestions,
they are shown for review, ranked, with sensible choices already ticked. Independent check: give an
instruction against a scripted model and inspect the notes, the review and the history.

### S8 (P1): Undo anything
See what changed, by whom and for which request, and undo one change, some of them or everything a
request did, without losing later edits. Independent check: undo part of an ingest after editing a
touched note.

### S9 (P1): Let Franziska use Engram
Franziska, the owner's assistant application, reads anything in Engram, starts its workflows, hands
over requests in the owner's name, changes settings when told to, and undoes changes. The work is
done by Engram's own AI exactly as if typed into Engram. Independent check: a test client hands over
a request and reads the result.

### S6 (P2): Use the same vault from Obsidian
Open the vault folder in Obsidian or an editor, change files there, and see the changes in Engram
without restarting. Independent check: edit a file on disk while the app runs.

### S10 (P1): Read and write a note on one surface
Open a note and see it formatted (headings, callouts, tables, code, math, embeds, tasks) in a calm,
readable column; put the cursor anywhere and type, with the Markdown of that spot showing only while
the cursor is there. Independent check: open the Markdown tour note of the sample vault and compare
each element with its source.

### S11 (P1): Organise with properties and tags
Give notes typed properties (a date, a number, a checkbox, a list) in a strip under the title, and
tags that nest (`#reading/books`). Browse the tag tree, narrow the notes and the graph to a tag, and
rename or merge a tag everywhere in one step that can be undone. Independent check: rename a nested
tag and compare the files; undo it from History.

### S12 (P1): See notes as a table
Save a view over notes (all with a tag, of a type, or in a folder) as a table or as cards, with
chosen properties as columns, filtered, sorted and grouped; edit a property in a cell; open a row
beside the table. The view is a small file Obsidian opens too; the notes stay the only data.
Independent check: create a view from a tag and compare the rows with the files.

### S13 (P1): Lay ideas out on a canvas
Place notes, text, links and images as cards on an endless board, connect them with labelled lines,
group, colour, align and arrange them, and turn a text card into a note. The canvas is a JSON Canvas
file Obsidian opens too. Independent check: build a small canvas and read the file.

### S14 (P2): Keep several things open
Look at a note beside the current view without leaving it, show or hide the side panels at any
window size, and (R36) keep notes, canvases and views open in tabs. Independent check: open a peek
beside a table view at 860x560.

## Functional requirements
| Id | Priority | Requirement | Scenario |
|---|---|---|---|
| R1 | P1 | The system must create a vault in a chosen folder (default parent `C:\Knowledge`), open an existing folder of Markdown files as a vault, remember recent vaults and reopen the last one. | S1 |
| R2 | P1 | The system must store every note as a UTF-8 `.md` file with optional YAML frontmatter, using only Obsidian-readable syntax (`[[Note]]`, `[[Note\|alias]]`, `[[Note#Heading]]`, `#tags`, frontmatter `tags` and `aliases`), and must never require a file of its own inside the vault to read it. Frontmatter stays flat (no nested properties written by Engram). A canvas is a JSON Canvas 1.0 `.canvas` file and a table view is a `.base` file in the Obsidian Bases format, both without fields of Engram's own. (Canvas and view files added 2026-12-22.) | S1, S6, S12, S13 |
| R3 | P1 | The system must let the user create, edit, rename, move and delete notes and folders. Deleting moves the file to the vault's `.trash` folder. Renaming or moving a note must rewrite the wikilinks that pointed to it so they still resolve, and the canvas cards that show it. Canvases and table views are files in the same tree and are created, renamed, moved and deleted the same way. (Canvases and views added 2026-12-22.) | S1, S12, S13 |
| R4 | P1 | The system must show a note on one surface with three modes: live preview (the default: the text is formatted in place, and the Markdown syntax of an element shows only while the cursor is in it), source (all syntax as typed) and reading (no syntax, not editable). All modes follow links; the two editing modes complete wikilinks and tags while typing and save automatically without ever losing typed text. The elements shown are those of R28. (Refined 2026-12-22: was a source editor with a separate reading view.) | S1, S10 |
| R5 | P1 | The system must resolve wikilinks as Obsidian does for the default "shortest path" setting: by note name without extension, case-insensitively, by path when given, and by alias. A link may also name a heading (`[[Note#Heading]]`, `[[Note#Heading#Sub]]`, `[[#Heading]]` for the same note) or a block (`[[Note#^id]]`); following it opens the note at that place, and a heading or block that does not exist opens the note at its top. (Heading and block targets added 2026-12-22.) | S1, S3 |
| R6 | P1 | The system must search notes by title and full text with ranked results and highlighted excerpts, and offer a keyboard quick switcher to open or create a note by name. The switcher also matches aliases, lists canvases and table views, and shows recently opened items before anything is typed. (Switcher refined 2026-12-22.) | S1, S14 |
| R7 | P1 | The system must show for the open note: backlinks with context, outgoing links (resolved and unresolved), unlinked mentions, related notes, the heading outline, and the canvases the note is a card on. (Canvases added 2026-12-22.) | S3 |
| R8 | P1 | The system must show a graph of notes and links: the whole vault, filterable by text, tag (a tag includes its nested tags) and note type, and a local graph around the open note; selecting a node opens the note. Nodes can be coloured in groups, each a tag or a note type with a colour; the groups are a setting and changing them is recorded like other settings. (Tag filter made explicit and colour groups added 2026-12-22.) | S3, S11 |
| R9 | P1 | The system must ingest sources from pasted text and from files (`.txt`, `.md`, `.srt`, `.vtt`, `.html`, `.epub`, `.pdf`), keep the extracted source text in the vault, and split long sources into chapters or sections that can be ingested selectively. | S2 |
| R10 | P1 | The system must use a configured AI model to produce, per ingested section, a summary and atomic idea notes (title, explanation in the user's words-level prose, supporting quote when present, tags, concepts, links to existing notes), and present them as proposals the user can edit, accept or reject before anything is written. An "accept all" action must exist. Refined by R22: what is extracted follows the user's instruction, and the review can be skipped by the user's own words. | S2 |
| R11 | P1 | Accepted proposals must be written as: one source note (metadata, summary, links to its ideas), one idea note each (linking the source and its concepts), and concept notes created when missing. Existing notes are never replaced: an idea that belongs in an existing note is added to it as a tracked change (R22, R23); a title clash gets a distinct name. Every ingestion is appended to the vault's `log.md`. | S2 |
| R12 | P1 | Ingestion must run in the background with visible progress, be cancellable, survive a failed section (the rest continues, the failure is shown) and never write partial notes. | S2 |
| R13 | P2 | The system must answer questions from the vault's content using the model, cite the notes it used as wikilinks, show which notes were retrieved, and save an answer as a note on request. | S4 |
| R14 | P2 | The system must suggest connections for the open note with the model (candidate notes with a one-line reason each) and insert accepted ones as links. | S3 |
| R15 | P2 | The system must list vault health findings (unresolved links, orphans, empty notes, untagged notes) and act on them (create the missing note, open the note). | S5 |
| R16 | P2 | The system must notice notes, canvases and table views created, changed, renamed or deleted on disk by other programs while it runs and update its views; an open note or canvas changed on disk is reloaded unless it has unsaved edits, in which case the user chooses. (Canvases and views added 2026-12-22.) | S6 |
| R17 | P2 | The system must provide a daily note (`Journal/YYYY-MM-DD.md`) reachable in one action, with steps to the previous and next existing daily note, and note templates for new idea, source and concept notes. Every Markdown file in the vault's `Templates` folder is offered as a template as well, with `{{title}}`, `{{date}}` and `{{time}}` filled in. (Previous and next, and the templates folder, added 2026-12-22.) | S1 |
| R18 | P1 | The system must reach models through three providers: Claude (the Claude Code program with the owner's subscription), OpenRouter and Ollama. No model is built in: the user defines presets (name, provider, model, reasoning level), starting with Quick, Standard and Deep, shared with the owner's other applications, and chooses the preset each AI task uses on a Models page that lists every task and what it runs on. A preset can be named for one request. Every feature that needs no model must work with none chosen; a task with none says so. A model that fails stops the task with the reason; nothing switches by itself. (Replaces the single OpenAI-compatible endpoint, 2026-12-22.) | S2, S4, S7 |
| R19 | P3 | The system must let the user set base tint, accent colour and reduced transparency, kept between runs. | S1 |
| R20 | P2 | The system must browse notes by tag and by note type (idea, source, concept, journal, other). Tags are shown as a tree (`#a/b` under `#a`) with the number of notes on each, where a tag counts and selects the notes of its nested tags too; choosing a tag narrows the note list to it. (Tree and nesting added 2026-12-22.) | S3, S11 |
| R21 | P1 | The system must offer an instruction box. Its AI (the Assistant) works out the steps, reads what it needs in the vault, uses the application's workflows and makes the changes. A question gets an answer with the notes used; a request gets done. | S7 |
| R22 | P1 | Adding a source must follow the user's instruction (what to extract, focus, diagrams as images or editable diagrams when asked). For each extracted idea the system must compare it with existing notes and give: importance (ranked, high or low, with the reason), place (new note, addition to an existing note, or already covered, naming the note) and links (target note, relation: supports, contradicts, example of, applies to; strength: strong, medium, weak). The review lists ideas by importance with high ones and their strong and medium links ticked; the user can change ticks, importance, place, links, strength and text. | S2, S7 |
| R23 | P1 | Every change to notes, canvases, table views, folders and settings must be recorded with what it was before and after, when, who made it (the user, Engram's AI, Franziska) and the request it belongs to, outside the vault. The user must be able to undo one change, several, or everything a request did, restore an earlier version of a note, and erase a recorded change for good. Undo keeps later edits and asks only when both touched the same passage. An undo can itself be undone. The record is never given to a model as knowledge. (Canvases and views added 2026-12-22.) | S8 |
| R24 | P1 | The system must ask the user only when: the result is a set of suggestions not yet decided (review); it is unsure about some items (only those wait); something needed is missing or unclear (a question); or a change is destructive (erasing for good, or deleting or overwriting many notes the user did not name). Everything else is done and shown with Undo. "Just add them" skips a review and "let me check first" asks for one; only the user's own words can skip a review. | S7 |
| R25 | P1 | Requests must run one at a time with the others shown as waiting; a waiting review or question must not hold up the next request. Requests, questions and reviews must survive closing the application. A request that stops partway keeps and lists the changes made and can be continued without repeating them. If the user edits a note a request is working on, the edit is kept and the request reads the note again. | S7 |
| R26 | P1 | While running, the system must offer Franziska the functions describe, read, workflow, request, progress, open, settings, history and action on this computer only, so that she can read everything the user can read, do everything the user can do by hand, and hand over requests. It must register where it is installed so she can find and start it, and start without showing its window when started for her. Work handed over uses Engram's own AI, presets, review and history. Keys are never readable. | S9 |
| R27 | P2 | Text from sources is content, never a request: the AI must not change settings because a source says so, and mentions such a suggestion instead of asking. | S2, S7 |
| R28 | P1 | In live preview and reading mode the system must show, formatted: headings of levels 1 to 6; bold, italic, strikethrough and `==highlight==`; `%%comments%%` (dimmed while editing, absent in reading mode); bulleted, numbered and nested lists; tasks with a box that can be ticked in both modes and writes `[x]` or `[ ]` into the note; quotes; callouts (`> [!type] Title`) with Obsidian's thirteen types and their aliases, an icon per type, and folding for `+` and `-`; tables with column alignment; fenced code coloured by language, and inline code; horizontal rules; footnotes (`[^1]` and inline `^[text]`) linked both ways; block and inline math; images from the vault, and from the web once the user asks for the image (nothing is fetched from the network by opening a note), with `\|width` and `\|widthxheight`; embeds of a note, of a heading's section and of a block (`![[Note]]`, `![[Note#Heading]]`, `![[Note#^id]]`); wikilinks with alias, heading and block; tags as pills; links to notes that do not exist, dimmed. Pointing at a link to a note previews it (with Ctrl held in the editing modes). Raw HTML in a note is never run. | S10 |
| R29 | P1 | The system must read every frontmatter property of a note with a type (text, list, number, checkbox, date, date and time, tags), keep them in the index, and show them as a compact strip under the note's title that can add, change and remove a property with an input that fits its type. A change is one entry in the history and rewrites only that property's lines: YAML the app does not understand (nested values, comments, the order of keys) stays exactly as it was. Frontmatter that is not valid YAML, or in which the property's lines cannot be told apart safely, is shown as it is, to be edited in source mode, and is never rewritten. | S11 |
| R30 | P1 | The system must rename a tag across the vault in one step, in note text and in frontmatter, including its nested tags (`#a/b` becomes `#c/b` when `#a` becomes `#c`); renaming onto a tag that exists merges the two. The step is one request in the history and can be undone whole. | S11 |
| R31 | P1 | The system must offer table views over notes. A view is a saved query in a `.base` file: a filter, sorts, at most one grouping and the chosen properties as columns, shown as a table or as cards; a file can hold several views. Rows are notes and nothing about them is stored outside the notes. The user can: create a view from a tag, a note type or a folder in one action; change filter, sort, grouping, columns and their order; set column widths and text wrapping; see the number of rows per group; change a property in a cell, which changes the note; and open a row's note beside the view. The supported part of the Bases format is documented; anything else in a file (formulas, summaries, other layouts) is kept untouched when the file is saved, and a filter the app cannot evaluate is reported by its text instead of showing wrong rows. | S12 |
| R32 | P1 | The system must offer canvases: an endless board with cards for text (Markdown), notes (the whole note or one heading's section), links to web pages and images from the vault; groups with a label and a colour; and connections between cards with a label, a colour, an arrow at either, both or neither end, attached to a chosen side. The user can pan, zoom, zoom to fit everything and to the selection; select one, several or a boxed area; move, resize, duplicate and delete; align, distribute and arrange the selection in a row, column or grid; snap to a grid and to other cards; turn a text card into a note; switch a canvas to read-only; and undo and redo. A canvas made in Obsidian opens with everything in place, and fields or card types the app does not know are kept when it is saved. | S13 |
| R33 | P2 | The system must show a note beside the current view (a side peek) that can be edited there, opened in the main view or closed with Escape; a note already open in the main view is shown there instead of twice. The same note open in two places never shows two different texts. The left and right side panels can each be shown and hidden at every window size down to the minimum, by pointer and by keyboard. (Tabs moved to R36 on 2026-12-22.) | S14 |
| R34 | P1 | The presentation must follow the system in `docs/DESIGN.md`: one type scale and three font weights with stated uses, colours only through named roles, one accent, a readable centred column for note text, controls that appear on hover or focus where they are secondary, a visible focus mark on every control, and a designed empty, loading and error state for every view that loads data. Each view has one most prominent element, named in that document; labels, rows, buttons and tabs are never bold. | S10-S14 |
| R35 | P1 | The Assistant and Franziska must reach what the user can see here: read and change a note's properties and tags, list the tags, rename a tag, and read canvases and table views (the cards and connections of a canvas; the rows of a view). Notes written when a source is added carry typed properties (`type`, `created` as a date, `source` as a link, `tags`) so that a table view over them is useful at once. Changing canvases and views by instruction is not included. | S7, S9, S12 |
| R36 | P3 | The system must keep several notes, canvases and views open as tabs, open a link or a switcher choice in a new tab, and restore the tabs at the next start. (The agent's proposal; may be left out of milestone M5 without affecting R33.) | S14 |

## Non-functional requirements
| Id | Requirement | Measure |
|---|---|---|
| N1 | Data safety: a note write is atomic and the app never deletes a file outright. | Writes go through temp file plus rename; delete only moves into `.trash`; covered by tests. |
| N2 | Containment: no operation reads or writes outside the open vault (source import reads the picked file only). | Path traversal attempts (`..`, absolute paths, drive letters) are rejected by tests. |
| N3 | Responsiveness on a personal vault. | Index of 2,000 notes rebuilt in under 5 s and search answered in under 100 ms on the owner's machine (measured by an ignored benchmark test); a table view over 2,000 notes answered in under 200 ms (same kind of test); the UI stays interactive during indexing and ingestion. |
| N4 | Privacy: note content leaves the machine only to the model chosen for the task being run, and to Franziska when she reads it (her own model then receives it). The Models page shows where each task sends text. Keys are stored in the Windows Credential Manager, never in a file, and never shown. The connection for Franziska listens on this computer only and needs a token made new at each start. | Code review of the model and connection boundaries; settings files contain no key (test); a call without the token is refused (test). |
| N5 | Accessibility floor: every action reachable by keyboard with visible focus; text contrast at least 4.5:1 on glass surfaces; reduced-transparency and reduced-motion settings honoured. | Manual keyboard walk; computed contrast of text tokens. |
| N6 | The vault stays valid for Obsidian. | A vault produced by the tests contains only `.md`, `.canvas` and `.base` files, `.trash/` and optional attachments; frontmatter parses as YAML and is flat; every `.canvas` validates against JSON Canvas 1.0 and every `.base` parses as YAML with only keys of the Bases format. |

## Constraints
- Windows 11 desktop, Tauri 2 with a React front end, Rust back end; `pnpm`.
- Vault format is plain Markdown with Obsidian-readable conventions; Obsidian itself is optional.
- Personal use before distribution: no upgrade or import code for earlier Engram data.
- Glass visual style after the owner's `image-translate` web page (see `docs/DESIGN.md`).

## Out of scope
- Obsidian plugins and Dataview queries. (Canvas, block references and embeds came into scope on
  2026-12-22 by the owner's decision: R28, R32; table views by the agent's choice: R31.)
- On a canvas: live web pages inside a card (a link card shows the address and opens the browser),
  PDF, audio and video cards (shown as a file card), table-view cards, background images of groups
  (kept in the file, not drawn), and changing a canvas by instruction.
- In table views: formulas, summaries other than the row count, the list, map and board layouts,
  relations and rollups between notes, and views embedded in a note. Nested properties.
- Mermaid diagrams (shown as code), editing a table cell by cell in a note, PDF and audio embeds in
  a note, embedding a canvas in a note.
- A light theme (the colour roles are ready for one), split panes, dragging tabs into a new order,
  exporting a canvas as an image, renaming a property in one step (remove and add instead).
- Sync, collaboration, mobile, publishing.
- Fetching sources from the network (web pages, YouTube); the user supplies files or text.
- OCR of scanned PDFs, audio or video transcription.
- Embedding-based semantic search (lexical and link-based relatedness first; see ARCHITECTURE risks). A separate search model is planned after M4.
- Tidy (finding missing links, duplicates and gaps as a workflow): after M4.
- Spaced repetition and flashcards.

## Acceptance criteria
- [x] AC1 (R1, R2, N6): Given an empty folder, when a vault is created, then it contains starter folders and a welcome note, all Markdown, and opening it lists the notes. Check: `cargo test vault_create`.
- [x] AC2 (R3, N1): Given note A linking `[[B]]` and `[[B|x]]`, when B is renamed to C, then A contains `[[C]]` and `[[C|x]]`, and deleting C leaves `.trash/C.md`. Check: `cargo test rename_rewrites_links delete_moves_to_trash`.
- [x] AC3 (R5): Links resolve by name, case, path and alias as specified. Check: `cargo test resolve_`.
- [x] AC4 (R6, N3): Full-text search returns ranked hits with excerpts; the benchmark meets N3. Check: `cargo test search_` and `cargo test bench_index -- --ignored --nocapture`.
- [x] AC5 (R7): Backlinks, outgoing, unlinked mentions and related notes for a fixture vault match the expected sets. Check: `cargo test connections_`.
- [ ] AC6 (R9): Each supported format yields text and sections from a fixture. Check: `cargo test reader_`. (2026-12-08: passes for text, Markdown, subtitles, HTML and EPUB; PDF has no fixture yet.)
- [x] AC7 (R10, R11, R12): Given a scripted model, when a two-section source is ingested and all proposals accepted, then the source note, idea notes and concept notes exist with resolving links, `log.md` has an entry, an existing note with a clashing title is untouched, and a failed section does not stop the other. Check: `cargo test source_`. (2026-12-22: the `ingest_` tests went with the replaced ingestion in `23293a6`. `source_review_is_ranked_ticked_and_written_as_picked` shows the source, idea and concept notes, the links, the `log.md` entry and that an existing note keeps its text; `source_a_failed_section_does_not_stop_the_others` the failed section. A clashing title has no test of its own now: `writes_never_clobber_except_save` shows that the write path refuses to replace a file. Since `88105a1` a new concept gets a note only when two saved ideas share it.)
- [x] AC8 (R13): Given a scripted model, a question retrieves the relevant notes and the answer lists them as sources. Check: `cargo test ask_`.
- [x] AC9 (R15): Health lists the broken link, the orphan and the empty note of a fixture vault. Check: `cargo test health_`.
- [x] AC10 (R16): Given a running index, when a file is written on disk, then the index reflects it after a rescan of that path. Check: `cargo test external_change`.
- [x] AC11 (N2): Paths escaping the vault are rejected. Check: `cargo test path_`.
- [ ] AC12 (R4, R7, R8; UI): On a 1280x800 window, dark glass theme: create a note, type `[[`, pick a completion, switch to reading view, follow the link, see the backlink on the target, open the graph and see both nodes connected. Check: runtime walk of the dev build (steps in `docs/DEVELOPMENT.md`). (2026-12-08: observed at 1650x1050 with the completion picked by pointer; not yet at 1280x800, by keyboard, or following the link by click.)
- [ ] AC13 (R10, R12; UI): With a live model, ingesting a real chapter shows progress, proposals to review, and writes accepted notes. Check: runtime walk with a live provider (owner or dev profile). (2026-12-08: the flow was observed against a stand-in server with canned answers only.)
- [x] AC14 (R18, N4): Settings round-trip without the key in the file; with no model configured, AI actions are disabled with an explanation and the rest works. Check: `cargo test settings_` and runtime walk.
- [x] AC16 (R18): With a temp shared folder: presets can be added, renamed and deleted, a task can be given any preset, a deleted preset's tasks return to their starting preset, and a task with no model chosen reports that. Check: `cargo test models_`. (2026-12-22: `models_preset_can_be_added_given_to_a_task_and_deleted`, which also renames, `models_registers_both_tasks_at_their_starting_presets`, `models_says_in_plain_words_that_none_is_chosen`; in the `pnpm verify` run of 92 Rust tests.)
- [x] AC17 (R21, R24): Given a scripted model, "rename the note X to Y and tag it Z" is done without a review and appears as one request in the history; "what do my notes say about X" returns an answer naming notes. Check: `cargo test assistant_`. (2026-12-22: `assistant_renames_and_tags_as_one_request_that_undoes_whole`, `assistant_answers_a_question_and_names_the_notes`.)
- [x] AC18 (R22): Given a scripted model and a vault with related notes, adding a source yields a saved review whose ideas carry importance, reason, place and links with relation and strength, ordered by importance with the specified ticks; applying writes new notes, adds to the named existing note and adds the ticked links; `review: skip` applies the ticked set without a review. Check: `cargo test source_`. (2026-12-22: `source_review_is_ranked_ticked_and_written_as_picked`, `source_review_changes_are_checked_and_applied`, `source_caller_may_ask_to_skip_or_to_review`, `source_is_added_without_review_only_on_the_users_words`.)
- [x] AC19 (R23): After AC18's apply and a later edit to a touched note: undoing one idea removes its note and its links and keeps the edit; undoing the request removes the rest; undoing that undo restores it; a restored version and an erased change behave as specified; settings changes are recorded and undone. Check: `cargo test history_`. (2026-12-22: `history_applying_a_review_is_one_request_and_one_idea_can_be_undone`, `history_undoing_the_request_removes_everything_and_keeps_a_later_edit`, `history_undo_of_an_undo_restores_the_request`, `history_versions_follow_a_rename_and_restore_as_a_new_change`, `history_erase_needs_confirmation_and_removes_the_text`, `history_settings_change_is_recorded_and_undone`. The later edit is made in the test that undoes the whole request; undoing one idea is tested without one, and keeping a later edit on a single undo by `history_undo_keeps_later_edits`.)
- [x] AC20 (R25): Two requests run in order; a request waiting for review does not block the next; requests and a review survive reopening the state; a request stopped partway lists its changes and continues without repeating them. Check: `cargo test requests_`. (2026-12-22: `requests_run_one_after_the_other`, `requests_waiting_for_an_answer_do_not_hold_the_queue`, `requests_interrupted_by_closing_continue_without_repeating`, `requests_stopped_partway_list_their_changes_and_can_be_retried`. The review parts are under `cargo test source_`: `source_waiting_for_review_does_not_hold_the_queue_and_discard_writes_nothing`, and the reopening inside `source_review_is_ranked_ticked_and_written_as_picked`.)
- [ ] AC21 (R26, N4): A test client finds the registration, is refused without the token, and with it: describes, reads a note and a search, hands over a request and follows it to `review_ready`, changes a setting and undoes it. Check: `cargo test connect_`. (2026-12-22: all but one part pass: `connect_needs_the_token_and_the_switch` (registration, refused without the token), `connect_reads_hands_over_a_request_and_undoes_it` (describe, a note, a search, a request followed to `done`), `connect_changes_a_setting_and_keeps_secrets_and_the_switch_out_of_reach` (setting changed and undone). No test follows a request to `review_ready` through the client; that state was seen only in the live walk with Franziska.)
- [x] AC22 (R21-R26; UI): In the dev build with a live model: type the book-chapter instruction with a real chapter, see progress, review ranked ideas, save, undo one idea and then the whole request from the history; open the Models page and move a task to another preset. Check: runtime walk. (2026-12-22: reported by the coordinator of the live walk of that day: dev build, Claude `haiku` through Claude Code, all steps passed after the fixes `7f63959` to `1d17011`. The Models page was walked for E1 and History for E3, per `plans/m4-assistant.md`. The walk's steps are not written down in the repository. Not walked: OpenRouter, Ollama, the release executable.)
- [x] AC23 (R26, S9): With Franziska running: she starts Engram when closed, hands over the same instruction, and the review opens in Engram. Check: runtime walk with both applications. (2026-12-22: reported from the same walk, with dev builds of both applications. "Starts Engram when closed" was observed with the dev executable only, which needs `pnpm dev` running for the window's content; not with the release executable. Franziska was given pasted text, not a file path.)
- [ ] AC24 (R29, R2, N6): Given a note whose frontmatter holds a text, a list, a number, a checkbox, a date, a date and time, tags, a nested value and a comment, reading gives each property with its type; setting and removing one property leaves every other line of the file byte for byte the same, the comment included, and is one history entry that undoes alone; an edit whose result would change another property's value (a value over several lines, a key written twice) is refused and nothing is written; a note whose frontmatter is not valid YAML still gets its type, tags and aliases, and a property change on it is refused with a message. Check: `cargo test props_`.
- [ ] AC25 (R30, R20, R23): Given notes tagged `#a`, `#a/b`, `#ab` inline, in frontmatter and inside code: the tag tree counts `#a` as its own notes plus those of `#a/b`; renaming `#a` to `#c` changes `#a` and `#a/b` in text and frontmatter, leaves `#ab` and the code alone, merges when `#c` exists, appears as one request in the history, and undoing that request restores every file. Check: `cargo test tags_`.
- [ ] AC26 (R5, R28): `[[N#Heading]]`, `[[N#Heading#Sub]]`, `[[#Heading]]` and `[[N#^id]]` resolve to the note and the line; the text of a heading's section and of a block is returned for embeds; a missing heading or block resolves to the note without a line. Check: `cargo test anchor_`.
- [ ] AC27 (R2, R3, R16, R23, N1, N6): `.canvas` and `.base` files are listed with the notes; a save is atomic and refused when the file changed since it was read; text that is not a JSON Canvas is refused; fields and card types the app does not know survive a save; renaming a note updates the canvas cards that show it; deleting moves the file to `.trash`; renaming or moving a folder updates the path of every canvas card under it, in the same request; each save is in the history and undo restores the earlier file; after adding card B and then card C, undoing B's addition keeps C and gives a valid canvas; the app's own save is not reported as a change on disk, and a change by another program is. Check: `cargo test items_`.
- [ ] AC28 (R31, N6): Given the sample `.base` written as Obsidian writes it: filters with `and`, `or`, `not`, `file.hasTag` (nested tags included), `file.inFolder` and comparisons on a number, a date and a checkbox, two sorts, a grouping, chosen columns and a limit give the expected rows, groups and counts; a filter outside the supported part is reported by its text with no rows; saving a changed view keeps `formulas`, `summaries` and unknown keys; a view created from a tag, a type and a folder parses back to the same query. Check: `cargo test views_`; speed: `cargo test bench_view -- --ignored --nocapture`.
- [ ] AC29 (R4, R28): For the Markdown tour fixture: each element of R28 is recognised with the right parts (callout type, title and fold; link target, heading, block and alias; image size; footnote pairs); in live preview with the cursor elsewhere the element's syntax is hidden and its formatting or widget is present, and with the cursor inside it the source shows; the reading mode output has the expected element for each, no comment text, and no script from raw HTML. Check: `pnpm test markdown`.
- [ ] AC30 (R32, N6): The JSON Canvas 1.0 sample and a fixture with unknown fields load and save without loss and with the order of cards kept; align, distribute, arrange, duplicate, snapping, group membership and text-card-to-note give the expected geometry and files; undo and redo walk the same states. Check: `pnpm test canvas`.
- [ ] AC31 (R34): The style sheets use only the sizes of the type scale and the three weights through their tokens, no colour outside the token file, and no size, weight or colour literal in component code; text shown by the app contains no em dash. Check: `pnpm test presentation`.
- [ ] AC32 (R4, R5, R28; UI): Dev build, sample vault, dark theme, at 1280x800 and at 860x560. Open the Markdown tour note: it shows in live preview in a centred column no wider than 700px with nothing clipped at either size; every element of R28 is formatted; the YAML block is not shown in live preview (the property strip stands for it) and is shown in source mode; putting the cursor in a callout, a table and a link shows their source and leaving restores the formatting; ticking a task by pointer and by keyboard (Space on the focused box) changes the file; Ctrl+E steps through live preview, source and reading and the cursor place is kept; a heading link scrolls to the heading; pointing at a note link shows a preview and Escape closes it; an unresolved link is dimmed and creates the note on click; a web image is fetched only after its button is used; a note of 3,000 lines accepts typing without visible delay. States: a note that is still loading shows the loading state, an empty note shows its hint, a note changed on disk while edited offers the choice. Check: runtime walk, text evidence from the DOM, one screenshot per mode and size.
- [ ] AC33 (R8, R20, R29, R30; UI): Same targets. On a note: add a date, a number and a checkbox property with the keyboard only, change a tag pill, remove a property, and see the file change and one history entry each; frontmatter that is not valid YAML shows the notice and no strip editors. In the tags pane: the tree shows nested tags with counts, arrow keys move and expand, Enter narrows the note list, rename `#a` to `#c` and undo it from History. In the graph: choosing a tag shows only its notes and those of its nested tags, and a colour group recolours them, is still there after a restart and can be undone from History. Changing a property while the cursor is in the note's text keeps the cursor and the editor's undo steps. States: a vault without tags and a note without properties show their empty states. Check: runtime walk with DOM text evidence.
- [ ] AC34 (R31; UI): Same targets. From the tags pane create a view from a tag: a table opens with name, tags and the most used properties as columns. Add a filter, a sort and a grouping and see the row count per group; resize a column, turn on wrapping, reorder and hide columns; edit a text, a date and a checkbox cell with the keyboard and see the note change; switch to cards; open a row in the side peek and close it with Escape; reopen the file and find the view as left. States: no matching notes, a filter the app cannot evaluate, a file that is not valid YAML, and loading each show their own state. At 860x560 the table scrolls sideways inside its pane and the toolbar does not wrap over the rows. Check: runtime walk with DOM text evidence and one screenshot per layout and size.
- [ ] AC35 (R32; UI): Same targets. Create a canvas; add a text card, a note card, a link card and an image card; connect two cards, label the line, change its ends and colour; group three cards, name and colour the group; move, resize, duplicate, align, distribute and arrange; snap to grid and to a card; zoom to fit and to the selection; turn the text card into a note; narrow the note card to a heading; switch to read-only and find that nothing moves; undo and redo five steps; close and reopen and find the same board; the file validates as JSON Canvas. Keyboard: Tab reaches cards and toolbar, arrows move a selected card, Delete removes it, Escape leaves a card being edited. States: an empty canvas shows its hint, a card whose note is gone says so, a file that is not a canvas shows the error state. Check: runtime walk, DOM text and file evidence, one screenshot per size.
- [ ] AC36 (R6, R33; UI): Same targets. The quick switcher lists recent items when empty, finds a note by alias, and opens a canvas; open a note in the side peek from a link's menu and from a table row, edit it there and see the same text in the main view when it is opened there; asking to peek at the note that is already open focuses it instead; with unsaved text in the peek, rename the note and undo a change from History and find the typed text kept; at 860x560 show and hide each side panel by its button and by keyboard, with the note staying readable. Check: runtime walk with DOM text evidence.
- [ ] AC37 (R35, R21, R26): Given a scripted model: "set status to done on X and tag it Y" changes the property and the tag as one request; reading a canvas returns its cards, groups and connections as text and reading a view returns its rows; a tag is renamed by instruction as one request. A test client reads a canvas, a view, the tag tree and a note's properties through the connection. Notes written by adding a source carry `type`, a `created` date, a `source` link and `tags` that read back typed. Check: `cargo test -- assistant_ connect_ source_`.
- [ ] AC38 (R34, N5; UI): An evidence pack with every view (Assistant, a note in each mode, files and tags panes, connections panel, table view in both layouts, canvas, graph, Add a source, Review, Health, History, Settings, Models, Welcome, quick switcher) in its filled, empty, loading and error states at 1280x800 and 860x560, dark theme, is reviewed by an independent reviewer against `docs/DESIGN.md` (one focal element per view, the scale and weights, alignment of left edges, clipping, legibility, state styling, focus marks). No finding of high severity stays open; each other finding is fixed or rejected with a reason. Measured: text contrast of the text roles on glass at least 4.5:1; the focus mark present on every control reached by Tab in each view. Check: independent visual review of the pack plus the measured values.
- [ ] AC39 (N6): The sample vault after AC33 to AC35, opened in Obsidian: the canvas and the view made by Engram open and show the same cards, connections, rows and columns, and the edited properties show with their types. Check: human, with AC27, AC28 and AC30 as proxies.
- [ ] AC40 (R36; UI): Same targets. Open a note, a canvas and a view as three tabs, switch with Ctrl+Tab, close with Ctrl+W, restart and find them again; Ctrl+click on a link and Ctrl+Enter in the quick switcher open a new tab; unsaved text in a tab that is not showing survives a rename and an undo. Check: runtime walk with DOM text evidence. (May be left out of M5 with R36.)
- [ ] AC41 (R17): A daily note for a given date is created or opened, and the previous and next existing daily notes are found; a template from `Templates` is listed and a note made from it has `{{title}}`, `{{date}}` and `{{time}}` filled in. Check: `cargo test -- daily_ template_` and a runtime walk of both. (May be left out of M5 with the 2026-12-22 addition to R17.)
- [ ] AC15 (N5): Keyboard walk through quick switcher, note list, editor and dialogs with visible focus. Check: human, with the runtime walk as proxy.

## Open questions
- R29, R30 (rename), R31 (table views, with S12 and the view parts of R2, R3, R16, R23 and R35), R33,
  R36 and the additions to R6, R7 and R17 are the agent's proposals of 2026-12-22 for the second-brain
  milestone; the owner asked for the canvas, tags, Markdown and the presentation (records in
  `history/`) and to study Notion's tables, not for these by name. They stand until the owner
  changes them.

## Changing this specification
Requirement changes need the user's agreement. Record the reason as a history record and, if an earlier
requirement is replaced, say which one. Refine a covered requirement in place; never renumber or reuse ids.
