---
status: draft
updated: 2026-12-08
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

### S6 (P2): Use the same vault from Obsidian
Open the vault folder in Obsidian or an editor, change files there, and see the changes in Engram
without restarting. Independent check: edit a file on disk while the app runs.

## Functional requirements
| Id | Priority | Requirement | Scenario |
|---|---|---|---|
| R1 | P1 | The system must create a vault in a chosen folder (default parent `C:\Knowledge`), open an existing folder of Markdown files as a vault, remember recent vaults and reopen the last one. | S1 |
| R2 | P1 | The system must store every note as a UTF-8 `.md` file with optional YAML frontmatter, using only Obsidian-readable syntax (`[[Note]]`, `[[Note\|alias]]`, `[[Note#Heading]]`, `#tags`, frontmatter `tags` and `aliases`), and must never require a file of its own inside the vault to read it. | S1, S6 |
| R3 | P1 | The system must let the user create, edit, rename, move and delete notes and folders. Deleting moves the file to the vault's `.trash` folder. Renaming or moving a note must rewrite the wikilinks that pointed to it so they still resolve. | S1 |
| R4 | P1 | The system must offer a Markdown editor with a rendered reading view, wikilink completion while typing `[[`, link following, and automatic saving that never loses typed text. | S1 |
| R5 | P1 | The system must resolve wikilinks as Obsidian does for the default "shortest path" setting: by note name without extension, case-insensitively, by path when given, and by alias. | S1, S3 |
| R6 | P1 | The system must search notes by title and full text with ranked results and highlighted excerpts, and offer a keyboard quick switcher to open or create a note by name. | S1 |
| R7 | P1 | The system must show for the open note: backlinks with context, outgoing links (resolved and unresolved), unlinked mentions, related notes, and the heading outline. | S3 |
| R8 | P1 | The system must show a graph of notes and links: the whole vault, filterable by text, tag and note type, and a local graph around the open note; selecting a node opens the note. | S3 |
| R9 | P1 | The system must ingest sources from pasted text and from files (`.txt`, `.md`, `.srt`, `.vtt`, `.html`, `.epub`, `.pdf`), keep the extracted source text in the vault, and split long sources into chapters or sections that can be ingested selectively. | S2 |
| R10 | P1 | The system must use a configured AI model to produce, per ingested section, a summary and atomic idea notes (title, explanation in the user's words-level prose, supporting quote when present, tags, concepts, links to existing notes), and present them as proposals the user can edit, accept or reject before anything is written. An "accept all" action must exist. | S2 |
| R11 | P1 | Accepted proposals must be written as: one source note (metadata, summary, links to its ideas), one idea note each (linking the source and its concepts), and concept notes created when missing. Existing notes must never be overwritten; a title clash gets a distinct name. Every ingestion is appended to the vault's `log.md`. | S2 |
| R12 | P1 | Ingestion must run in the background with visible progress, be cancellable, survive a failed section (the rest continues, the failure is shown) and never write partial notes. | S2 |
| R13 | P2 | The system must answer questions from the vault's content using the model, cite the notes it used as wikilinks, show which notes were retrieved, and save an answer as a note on request. | S4 |
| R14 | P2 | The system must suggest connections for the open note with the model (candidate notes with a one-line reason each) and insert accepted ones as links. | S3 |
| R15 | P2 | The system must list vault health findings (unresolved links, orphans, empty notes, untagged notes) and act on them (create the missing note, open the note). | S5 |
| R16 | P2 | The system must notice notes created, changed, renamed or deleted on disk by other programs while it runs and update its views; an open note changed on disk is reloaded unless it has unsaved edits, in which case the user chooses. | S6 |
| R17 | P2 | The system must provide a daily note (`Journal/YYYY-MM-DD.md`) reachable in one action, and note templates for new idea, source and concept notes. | S1 |
| R18 | P1 | The system must work with any OpenAI-compatible chat completions endpoint (local or hosted), configured by address, model and optional key, with a connection test. Every feature that needs no model must work with none configured. | S2, S4 |
| R19 | P3 | The system must let the user set base tint, accent colour and reduced transparency, kept between runs. | S1 |
| R20 | P2 | The system must browse notes by tag and by note type (idea, source, concept, journal, other). | S3 |

## Non-functional requirements
| Id | Requirement | Measure |
|---|---|---|
| N1 | Data safety: a note write is atomic and the app never deletes a file outright. | Writes go through temp file plus rename; delete only moves into `.trash`; covered by tests. |
| N2 | Containment: no operation reads or writes outside the open vault (source import reads the picked file only). | Path traversal attempts (`..`, absolute paths, drive letters) are rejected by tests. |
| N3 | Responsiveness on a personal vault. | Index of 2,000 notes rebuilt in under 5 s and search answered in under 100 ms on the owner's machine (measured by an ignored benchmark test); the UI stays interactive during indexing and ingestion. |
| N4 | Privacy: note content leaves the machine only to the configured model endpoint and only for AI actions the user starts. The API key is stored in the Windows Credential Manager, never in a file. | Code review of the provider boundary; settings file contains no key (test). |
| N5 | Accessibility floor: every action reachable by keyboard with visible focus; text contrast at least 4.5:1 on glass surfaces; reduced-transparency and reduced-motion settings honoured. | Manual keyboard walk; computed contrast of text tokens. |
| N6 | The vault stays valid for Obsidian. | A vault produced by the tests contains only `.md` files, `.trash/` and optional attachments; frontmatter parses as YAML. |

## Constraints
- Windows 11 desktop, Tauri 2 with a React front end, Rust back end; `pnpm`.
- Vault format is plain Markdown with Obsidian-readable conventions; Obsidian itself is optional.
- Personal use before distribution: no upgrade or import code for earlier Engram data.
- Glass visual style after the owner's `image-translate` web page (see `docs/DESIGN.md`).

## Out of scope
- Obsidian plugins, canvas, Dataview queries, block references (`^id`) and embeds beyond showing them as links.
- Sync, collaboration, mobile, publishing.
- Fetching sources from the network (web pages, YouTube); the user supplies files or text.
- OCR of scanned PDFs, audio or video transcription.
- Embedding-based semantic search (lexical and link-based relatedness first; see ARCHITECTURE risks).
- Spaced repetition and flashcards.

## Acceptance criteria
- [x] AC1 (R1, R2, N6): Given an empty folder, when a vault is created, then it contains starter folders and a welcome note, all Markdown, and opening it lists the notes. Check: `cargo test vault_create`.
- [x] AC2 (R3, N1): Given note A linking `[[B]]` and `[[B|x]]`, when B is renamed to C, then A contains `[[C]]` and `[[C|x]]`, and deleting C leaves `.trash/C.md`. Check: `cargo test rename_rewrites_links delete_moves_to_trash`.
- [x] AC3 (R5): Links resolve by name, case, path and alias as specified. Check: `cargo test resolve_`.
- [x] AC4 (R6, N3): Full-text search returns ranked hits with excerpts; the benchmark meets N3. Check: `cargo test search_` and `cargo test bench_index -- --ignored --nocapture`.
- [x] AC5 (R7): Backlinks, outgoing, unlinked mentions and related notes for a fixture vault match the expected sets. Check: `cargo test connections_`.
- [ ] AC6 (R9): Each supported format yields text and sections from a fixture. Check: `cargo test reader_`. (2026-12-08: passes for text, Markdown, subtitles, HTML and EPUB; PDF has no fixture yet.)
- [x] AC7 (R10, R11, R12): Given a scripted model, when a two-section source is ingested and all proposals accepted, then the source note, idea notes and concept notes exist with resolving links, `log.md` has an entry, an existing note with a clashing title is untouched, and a failed section does not stop the other. Check: `cargo test ingest_`.
- [x] AC8 (R13): Given a scripted model, a question retrieves the relevant notes and the answer lists them as sources. Check: `cargo test ask_`.
- [x] AC9 (R15): Health lists the broken link, the orphan and the empty note of a fixture vault. Check: `cargo test health_`.
- [x] AC10 (R16): Given a running index, when a file is written on disk, then the index reflects it after a rescan of that path. Check: `cargo test external_change`.
- [x] AC11 (N2): Paths escaping the vault are rejected. Check: `cargo test path_`.
- [ ] AC12 (R4, R7, R8; UI): On a 1280x800 window, dark glass theme: create a note, type `[[`, pick a completion, switch to reading view, follow the link, see the backlink on the target, open the graph and see both nodes connected. Check: runtime walk of the dev build (steps in `docs/DEVELOPMENT.md`). (2026-12-08: observed at 1650x1050 with the completion picked by pointer; not yet at 1280x800, by keyboard, or following the link by click.)
- [ ] AC13 (R10, R12; UI): With a live model, ingesting a real chapter shows progress, proposals to review, and writes accepted notes. Check: runtime walk with a live provider (owner or dev profile). (2026-12-08: the flow was observed against a stand-in server with canned answers only.)
- [x] AC14 (R18, N4): Settings round-trip without the key in the file; with no model configured, AI actions are disabled with an explanation and the rest works. Check: `cargo test settings_` and runtime walk.
- [ ] AC15 (N5): Keyboard walk through quick switcher, note list, editor and dialogs with visible focus. Check: human, with the runtime walk as proxy.

## Open questions
- None.

## Changing this specification
Requirement changes need the user's agreement. Record the reason as a history record and, if an earlier
requirement is replaced, say which one. Refine a covered requirement in place; never renumber or reuse ids.
