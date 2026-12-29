# Architecture

How the system is, or is planned to be, built. States the current outcome only: reasoning and rejected
alternatives belong in [history/](history/README.md), required behavior in [SPEC.md](SPEC.md), upcoming
work in [PLAN.md](PLAN.md).

Status: implemented <!-- proposed | implemented | partly implemented; PLAN.md says which parts -->

## Context and scope
Inside: one Windows desktop application (Tauri 2) that holds the owner's one second brain.
Outside: its location, a folder of plain Markdown and JSON Canvas files (Obsidian and other editors
may change it at any time); the models the owner chose, reached through the shared `agent-kit`
library (the Claude Code program, OpenRouter, Ollama); the Windows Credential Manager (provider keys,
kept by the library); the folder shared between the owner's applications (`%APPDATA%\Agentic`: model
presets and the registrations of running applications); a connected agent, another application
on this computer, which calls Engram over a connection on this computer; source files the user picks;
and public web pages the user asks for by address.

## Overview
The files are the only source of truth. The Rust back end reads them into an in-memory index (items,
links, typed properties, connections, tags and aliases as Rust maps, plus an in-memory SQLite FTS5
table for full-text search) that is rebuilt when the location opens and updated per file on every
write and on file-watcher events. The index is never persisted and the location holds no
Engram-specific file.

Below every caller sits one `engine`: it holds the open location, the settings, the model seam, the
change log and the queue of requests, and offers every operation as a plain method. Three callers
use it and nothing else: the Tauri commands (the UI), the Assistant's tools, and the connection for
a connected agent. Every write to a file or to settings carries a `ChangeCtx` (who asked, for which request)
and is recorded in a journal outside the location before it is written, so it can be undone.

An instruction typed into the instruction box, added from "Add a source" or handed over by a connected agent
becomes a saved request. The Assistant's requests run one at a time; up to three sources are added beside it. The Assistant carries one out with tools over
the engine; adding a source is one of those tools and ends in a saved review that the owner changes
and saves. The React front end is a thin client: it calls typed Tauri commands and listens to events
(`vault-changed`, `settings-changed`, `requests-changed`, `history-changed`, `brain-move`,
`open-in-app`, `request-writing`, `capture-shown`, `source-handed`, `leaving`). "Vault" is the internal name of the location in code; the interface and
messages never use it (`presentation.test.ts` checks).

### Location
One folder, set once. `brain_setup` creates it when missing and writes the starter folders and the
welcome note only into an empty folder. `brain_move` copies every file into a missing or empty
folder, compares the list and each file's content, then carries the journal folder and the request
rows to the new path, records one History entry and opens the new folder; nothing is deleted, and on
any difference what was copied is removed and the move fails. Undoing that entry switches back
without copying. `ENGRAM_LOCATION` names a folder for one run of a debug build, saves nothing, and
refuses a move.

### Conventions of the notes
New knowledge is written in these folders and frontmatter. A file's kind comes from its `type`, never
from its folder.

| Folder / file | Holds | `type` frontmatter |
|---|---|---|
| `Sources/` | one note per added source: `kind`, `author`, `file` (the input file's name; the file is not kept), `url` for a web page, `created`, summary, a `Full text: [[...]]` line for each text, `## Ideas` in ranked order | `source` |
| `Library/<name> (text).md` | the reading copy: the full extracted text under its section headings, a block id on every block, `source`, `whole` (fingerprint of the entire source), hash | `source-text` |
| `Library/<name>/NN <section>.md` | the same for one section of a long source (over 60,000 characters), only those that were read, with `part` | `source-text` |
| `Library/pictures/` | the pictures the reading copies show | - |
| `Sources/text/` | source text kept by earlier versions, left where it is | `source-text` |
| `Ideas/` | one idea each: `source`, `importance` (`high`, `low`), `## Examples`, `## Action steps`, `## Evidence`, `## In my words`, `## Connections`; optional `superseded_by` (a link), `superseded_on`, `keep_in_mind` | `idea` |
| `Concepts/` | what several ideas share | `concept` |
| `Questions/` | a question, `answered`, `## Answer`, `## Notes used` | `question` |
| `Notes/` | the owner's writing and quick captures | none |
| `Notes/` | a decision: `decision` (`open`, `made`), `look_back`, sections for options, for, against, disagreements, what is missing, the choice and how it turned out | none |
| `Notes/` | a kept briefing: `written_by: engram`, `briefing`, `## Ideas it rests on`; never evidence (`NoteRec::by_engram`) | none |
| `Journal/YYYY-MM-DD.md` | a day's lines | `journal` |
| `Boards/*.canvas` | JSON Canvas 1.0 boards | - |
| `log.md` | append-only record of what was added; not an item (`NoteRec::is_item`, sent as `NoteMeta.item`): not offered, counted or in the graph | none |
| `.trash/` | deleted files | - |

A line under `## Connections` of the form `- Supports|Contradicts|Example of|Applies to: [[X]]
(strong|medium|weak)`, `- Source: [[S]]` or `- Concepts: [[A]], [[B]]` is a connection known from
both ends; a line of another shape is an ordinary link. An indented line under it holds the reason, or
`Both hold: ...` once the owner has said when each side of a contradiction holds.

A source line may name the passage: `- Source: [[S]] ([[S (text)#^p1|passage]])`. An idea that
several sources state has one such line for each. The lines of the other two sections
(`src-tauri/src/lines.rs`):

- Step: `- Text (planned, from the source) [[S (text)#^p12|passage]]`. States: `suggested` (not
  written), `planned`, `done`, `dropped`. Origins: `from the source`, `from Engram`, `mine`. The
  parentheses are read only when every word in them is of this vocabulary.
- Evidence: `- Study: Text [[S (text)#^p14|passage]]`, kinds `Study`, `Figure`, `Example`, `Quote`,
  `Reference`, and `My experience` for what came of a step, which is never taken from a source. A line
  under `## Examples` counts as an example.
- Highlight: `==text==` in a reading copy. The hash check of the copy leaves these marks out
  (`marks.rs`), so a highlighted copy still counts as unchanged.

Every trailing part is optional. A passage link exists only where the quoted words were found in the
reading copy, exactly or after normalising spaces, quotes, dashes and Markdown marks. Text with the
type `source-text` is left out of search, topics, counts, the graph and matching, and renames never
rewrite it; it has a search of its own.

Nothing is enforced: a file without a `type` is a note.

## Components
| Component | Responsibility (what it owns, and what it does not) | Location |
|---|---|---|
| `vault` | The location on disk: safe relative paths, atomic read, write, rename and trash, listing of notes and boards, set-up. Knows nothing of Markdown. | `src-tauri/src/vault.rs` |
| `markdown`, `props`, `board` | Pure: frontmatter and typed properties, links, tags, headings, block ids, connection lines, link and tag rewriting; surgery on one property line; a board read as an outline. | `src-tauri/src/{markdown,props,board}.rs` |
| `index` | In-memory model plus FTS5 (path, title, aliases, headings, body, library; word stems): scan, per-file update, link resolution, search with its ranking, a vocabulary for typing errors, backlinks, mentions, related, connections both ways, graph (items only), tag tree, health. | `src-tauri/src/index.rs` |
| `knowledge` | What the index means: kinds, a page's context, ranked ideas, topic items, counts, ideas worth revisiting, open questions. | `src-tauri/src/knowledge.rs` |
| `collections` | The structured query: kind, topic, source, conditions, sorts, one grouping, typed cells. | `src-tauri/src/collections.rs` |
| `library`, `lines`, `marks` | Pure: the reading copy (blocks, ids, hash, finding a quote); the step and evidence lines; highlights in a reading copy. | `src-tauri/src/{library,lines,marks}.rs` |
| `learned` | The account of what a request added, read from the journal. | `src-tauri/src/learned.rs` |
| `notes` | `Workspace`: note, board and folder operations through the one recorded write path. | `src-tauri/src/notes.rs` |
| `assets` | The `vault` URI scheme: serves images inside the location to the webview, nothing else. | `src-tauri/src/assets.rs` |
| `watch` | File watcher on the location; debounced paths go to the engine. | `src-tauri/src/watch.rs` |
| `changes` | `ChangeCtx`, `Origin`, the `ChangeLog` contract and `JournalLog` over `agent-kit` journals. | `src-tauri/src/changes.rs` |
| `settings` | The settings file: location (also read from the earlier `last_vault`), the switch for connected agents, graph colour groups, the writing guidelines (null while built in), `keep_running` (null until asked), `notify_finished`, `capture_shortcut`. A file that cannot be read is an error. No key, no model choice. | `src-tauri/src/settings.rs` |
| `taxonomy` | The owner's lists: kinds of notes beside the fixed ones, types of source, their defaults and the checks before saving. An own kind is `Kind::Own` in the index and behaves like an idea. | `src-tauri/src/taxonomy.rs` |
| `look` | The appearance store (`theme_kit`): takes the look of an earlier `settings.json` over once, and turns the three values the Assistant and a connected agent set (`base_tint`, `accent`, `solid`) into changes of it. | `src-tauri/src/look.rs`, `src-tauri/src/commands/theme.rs` |
| `requests` | The saved queue: states, questions, transcripts, reviews. One SQLite file. Runs nothing. | `src-tauri/src/requests/` |
| `ai::model` | The only seam to models: the `Model` trait, the two tasks, a scripted model for tests. | `src-tauri/src/ai/model.rs` |
| `ai::assistant` | The Assistant: system text, tools over the engine, one request's run, the guard before destructive calls. | `src-tauri/src/ai/assistant.rs` |
| `ai::source`, `ai::check`, `ai::weigh`, `ai::readers`, `ai::plain`, `ai::kinds` | Add a source (chunk, extract, compare, review, write in the conventions above); quotes, kinds of evidence and doubt checked by code; all ideas of a review ranked together and new topics limited; files to text; headings and tables of a copied chat answer back to Markdown, no word changed. | `src-tauri/src/ai/` |
| `ai::readers::address` | One web page by its address: which addresses are allowed, redirects, limits, the article of the page. The only network access of Engram's own code. | `src-tauri/src/ai/readers/address.rs` |
| `ai::ask` | Pure: what is told apart in search results, the check of citations, the notice above an answer, questions to start with. | `src-tauri/src/ai/ask.rs` |
| `ai::decide`, `ai::remember` | The requests for a decision's points and for a question on an idea, with the checks of their answers. | `src-tauri/src/ai/` |
| `ai::writing` | The built-in writing guidelines and `guided`, which appends the ones in use to a system text; `writing_live` is the live writing test. | `src-tauri/src/ai/writing.rs` |
| `engine` | State and every operation, one file per area (`entries.rs`: the one list of steps and evidence and the change of a step; the newer areas are described below). Emits events through an `EventSink`. Knows nothing of Tauri. | `src-tauri/src/engine/` |
| `outside` | Windows itself, without Tauri: text on the clipboard, files handed over, the "Send to" entry, the shortcut, when a notice is due. | `src-tauri/src/outside/` |
| `link` | The connection for agents, its registration, and whether a launch shows the window. | `src-tauri/src/link/` |
| `commands`, `lib.rs` | Thin Tauri commands and event sink; the capture window, the notification area icon and leaving (`capture`, `tray`, `leave`); the dev profile rule. | `src-tauri/src/commands/`, `lib.rs` |
| `agent-kit` (copy) | The shared library 0.1.3: `models`, `history`, `connect`, `tools`, `paths`. Changed only in its own repository and copied in. | `src-tauri/crates/agent-kit`, `src/agent-kit/models` |
| `theme-kit` (copy) | The shared library (version in `.libraries.json`): appearance store and stylesheet (Rust), controls and the Appearance panel (React). Changed only in its own repository and copied in with `project_sync.py update-library`. First look: `theme-kit.json`. | `src-tauri/crates/theme_kit`, `src/theme-kit` |
| Shell | Rail, top bar, first run, router, current item, side peek, Find or ask (rows built by the pure `find.ts` and `match.ts`), stepping back with the scroll place (`wayback.ts`), leaving, dialogs. | `src/app/`, `src/core/store.ts` |
| Note surface | One editor (live preview, source), reading mode, the compact input form of the editor, typed property inputs, connections panel. | `src/features/notes/`, `src/design/Markdown.tsx` |
| Pages and Home | A page per kind (header, details line, sections, "Put on a board"), disagreements side by side; Home's cards. | `src/features/{pages,home}/` |
| Reading view | A reading copy by chapter with its ideas, highlights and the kept place (`core/reading.ts`). | `src/features/reader/` |
| Decisions, Keep in mind, At hand, Briefing | The view and page of a decision; the card and the mark on an idea; the ideas beside the paragraph; the briefing and a kept one. | `src/features/{decide,remember,athand,briefing}/` |
| Capture | The capture window, a page of its own (`capture.html`) with its own capability (events and dragging only). | `src/capture.tsx`, `src/features/capture/` |
| Action steps | Rows of steps and evidence, the view, the sections of an idea page and a source page. | `src/features/actions/` |
| Collections and topics | Table and cards with sort, filter, group and columns (arrangement kept in `localStorage`), selection and the change of many (`bulk/`), quick filters; topic tree, topic page, rename, merge, nest, look-alikes. | `src/features/{collections,tags}/` |
| Board | Pure model; the React Flow surface; tools. | `src/features/canvas/{model,surface,tools}/` |
| Other views | Assistant, Review, Add a source, History, Health, Graph, Models (the library's page), Settings with the location. | `src/features/*` |
| Design and UI core | Tokens, style sheets, shared components and states; typed command client, events, stores; pure Markdown extensions. | `src/design/`, `src/core/` |

## Dependencies
- Rust: `commands`, `link`, `ai::assistant` -> `engine` -> `collections`, `learned`, `knowledge`,
  `requests`, `changes`, `ai::*`, `settings`, `watch`, `notes` -> `index` -> `vault`, `markdown`,
  `props`. `collections` and `knowledge` read the index only; `markdown` depends on nothing internal.
  The engine starts the Assistant for a request and hands it a handle to itself; the Assistant never
  reaches below the engine.
- Tauri is known only to `commands`, `lib.rs`, `assets` and the two commands in `link/mod.rs`.
- Models are reached only through `ai::model`; the journals only through `changes`; files of the
  location only through `vault` (and `ai::readers` for a picked source); keys only inside `agent-kit`.
- UI: `app` -> `features/*` -> `design`, `core`. Features do not import each other, with these
  exceptions: any feature may render `design/Markdown`, mount the compact input and call the store's
  `open` and `openPeek`; `pages`, the board and the peek mount `NoteSurface`; `pages` and
  `collections` use the property inputs; `tags` and `pages` mount `CollectionView`; `pages/menu` uses
  `canvas/model` to put a card on a board, and so does `collections`; `home` mounts the cards of
  `decide`, `remember` and `actions`, `pages` those of `remember`, `briefing` and `actions`, `notes`
  mounts `athand` and the small graph; `capture` uses `ingest` to read what it was given; views with an
  Undo use `history`; features meet through `assistant/state` and `models/state`. `briefing` imports
  `app/find`, against the direction above.
- Rust: `outside` knows nothing of Tauri or the engine; `commands::{capture,tray,leave}` join them.
- Added libraries: `tauri-plugin-global-shortcut`, `tauri-plugin-notification`, Tauri's `tray-icon`,
  `rs-fsrs` (the intervals of R57).

## Interfaces
| Interface | Provider | Consumers | Contract (where defined) | Stability |
|---|---|---|---|---|
| Tauri commands and events | `commands`, `link` | UI core | `src/core/api/` mirrors `src-tauri/src/commands/*.rs` and the handler list in `lib.rs`; serde types in each module | draft |
| `Model` | `ai::model` | `ai::assistant`, `ai::source`, `engine` | trait in `model.rs`; behaviour in the library's `docs/INTERFACES.md` section 2 | draft |
| `ChangeLog` | `changes` | `notes`, `engine` | trait in `changes.rs`; journal behaviour in INTERFACES.md section 3 | draft |
| The nine functions | `link` | A connected agent | INTERFACES.md section 4.4 (names and arguments frozen); what Engram offers under them is listed by `describe` | frozen by the library |
| Models page | `agent-kit` web copy | `features/models` | one command `models_ui(cmd, args)`; INTERFACES.md sections 2.4 and 2.5 | frozen by the library |
| Look | `theme-kit` web copy, the window | `commands/theme` | one command `theme(op, args)`, event `theme-version`; the stylesheet is put into the page before its first paint | frozen by the library |
| File conventions | `ai::source`, `engine`, `notes` | user, Obsidian | table above; frontmatter keys `type`, `tags`, `aliases`, `source`, `importance`, `answered`, `author`, `kind`, `created`, `url`, `superseded_by`, `superseded_on`, `keep_in_mind`, `decision`, `look_back`, `written_by`, `briefing` | draft |
| Review form | `ai::source` prompts | `ai::source` parser, `features/review` | types in `source.rs` (`Importance`, `Place`, `Relation`, `Strength`, `Review`) | draft |

### The connection for agents
Served on `127.0.0.1` at a random port as MCP over HTTP, behind a bearer token made new at each
start; the registration file `<shared>/apps/<name>.json` tells the agent where (`name` is `engram`, or
`engram.dev` for the dev profile). What Engram puts under the nine functions
(`src-tauri/src/link/functions.rs`):

| Function | In Engram |
|---|---|
| `describe` | "The owner's second brain": its kinds, what can be read, the workflows, actions and settings, and that everything else goes to the Assistant through `request`. |
| `read` | `action_steps`, `evidence`, `briefing`, `library`, `notes`, `note`, `search`, `home`, `page`, `collection`, `topics`, `board`, `properties`, `graph`, `health`, `requests`, `request`, `review`, `history`, `versions`, `settings`. Lists are paged; a long note is paged by characters. |
| `workflow` | `ask` and `add_source` (a text or files and an instruction). Each becomes a request. |
| `request` | Hands an instruction to the Assistant with the owner's own words; with a `request_id` a follow-up, with `resume` continues a stopped one. Files are copied into the config folder. |
| `progress` | State, summary, last lines, answer, review id; long poll up to 25 seconds; answers a question; cancels. An approval is never answered here. |
| `open` | Brings the window forward and shows an item, a request, a review, Settings or History. |
| `settings` | Lists settings (the location and the access switch read only); sets appearance and the writing guidelines, each as one History request with the agent's name as origin. |
| `history` | Lists requests and single changes; `undo_change`, `undo_some`, `undo_request`. An undo that would change the access switch is refused. |
| `action` | `daily_note`, `journal_add`, `append`, `create_note`, `set_property`, `set_action_step`, `extract_from_note`, `join_ideas`, `rename_topic`, written with the agent's name as origin. |

Nothing in `link` calls a model. Review `skip` from a caller counts only when the owner's words came
with it.

### Writing style
Every request whose answer the owner reads gets the guidelines of the `writing_style` setting after
its system text, read at that moment: extraction, the comparison (its reasons), the Assistant,
connection suggestions, upkeep, a decision's points, a plan's draft and a passage's title. The
requests that answer with names, numbers and search words only get none. The short text of a briefing
and the question for an idea get none either, which R52 does not allow for. See [WRITING.md](WRITING.md).

### Asking
There is no path of its own for questions: a question is a request the Assistant answers with its tools.
The last message of the model is the answer. It is sent on while it is written (`request-writing`, at
most every 60 ms) and kept when stopped. `ai::ask` then checks each citation, tells which notes were
named or replaced, and makes the notice for an answer that rests on little; it cannot tell general
knowledge the model did not mark. A follow-up on an answered request is a further turn of the same
request (the last 8 exchanges go to the model) with a history entry of its own; on a running one it is
a new request. `answer_save` writes a turn as a question note.

### Adding a source
The kind (book, article, transcript, conversation, journal, note) is told apart by
`ai::kinds` or named by the caller and reaches the prompt. A conversation is rewritten one paragraph
per turn with its speaker, and each idea from it carries a stance; refused ones are left out unless
asked for. A journal entry or note is read in place (`source_prepare_note`): one request reads it
whole, nothing is copied or changed, and passages link to the note's headings.
A paragraph over 1,200 characters is cut at sentence ends.

`ai::readers` turns any file into the same form: a title, sections of Markdown and pictures. One file
may hold several sources (a chat export). `engine::gather` reads the files of a request side by side,
puts parts of one source together when asked, and keeps the pictures in the config folder until the
source is saved. Then those pictures, pasted texts and copies of agents' files are removed. Sources
chosen in the window (`Options.sources`) go straight to the reader; the Assistant's `add_source`
takes all attached files or those it names.

Block numbers run through the whole source whatever part of it is kept, so a chapter added later has
the numbers it would have had, and joins the source note by the fingerprint `whole`.

Reading and comparing are apart (`Run::read`, `Run::compare`). All passages of all sources of a request
are read side by side; `ai::model::Library` limits what one provider gets at once for all requests
together (Claude 6, OpenRouter 8, Ollama 2). Comparing and saving hold `Queue::comparing`, so two
sources do not add one idea twice. An idea another source of the same review already has carries
`same_as` and is saved as `covered` by that one's note.

The owner's kinds and types (`taxonomy`) are added to the extraction prompt and its schema only when
there are any: an entry of `ideas` then carries its `kind`, and a source whose type nobody named can
be given one of the owner's (`source_type`). A new note of an own kind goes to the folder named by
its plural, with the kind as `type`. A file whose `type` is not on the list is read as a plain note.

A source reads at most about 60 ideas in all at the depth `normal`, half of that at `key` and twice at
`thorough` (`Options.depth`), with a share for each passage by its length. A source of up to
12,000 characters is read whole; a longer one is cut into sections of at most
20,000 characters. Paragraphs are numbered; each request gives
ideas with quote, paragraph, one main topic (from the topic tree in the prompt, or a new one with a
reason), steps and evidence. One shortlist request then holds all new ideas and the catalogue (every
idea's name and first sentence, the closest by keywords first, within the budget of the preset's
provider: Claude 400,000 characters, Ollama 25,000, else 200,000) and
returns up to 8 existing names per idea and the new ideas that say the same, which are joined. The
names are merged with the keyword hits and judged in batches; `ai::weigh` ranks the ideas of all batches together (the best third is high)
and maps new topics onto those in use. The answer is `new`, `add_to` or `covered` (the
existing idea gains the source line, passage, steps and evidence). If the shortlist fails, the
keyword hits are used and the review says so. Saving writes the source note, the reading copies,
the pictures and the ideas as one request. Source notes and journal entries never take an idea and are
never a link's target.

Parts already read are kept with the request (`requests::save_part`) and used when it is tried again. A
source of four or more parts of which a third or more failed stops as failed. `engine::coverage` tells per
section what was read and which ideas came of it (`source_read`); `Options.deeper` reads one section
again, thoroughly, leaving out what is held.

A web page (`page_fetch`, `engine::page`) is fetched once, only by the command of the window, and kept
under `attachments/` until its source is saved or it is discarded, so what is added is what was shown.
From there it is a file like any other. The rules for addresses are in [security.md](security.md).

`engine::review_preview` runs the code that saves on a temporary copy, so that the review can show what
a note gains.

### Briefing, at hand and upkeep
`engine::briefing` reads what the notes say about a topic (no model) or a question (one request that
picks ideas from the catalogue; keywords if it fails; passages of the library only when no idea
answers), or a source. Code sorts the claims by how many independent sources state them: two by one
author count once, the owner's notes not at all, and settled contradictions are left out. Opening a
briefing sends one more request for the short text (`briefing_write`), once per run of the app; code drops
sentences without an idea or with a figure the ideas do not hold. `engine::kept` writes a briefing as a
note, tells what is new since, and only adds when updating.

`engine::athand` finds at most two ideas for a paragraph from the index alone, by words. `engine::upkeep` proposes ideas and topics that mean the same and steps unchanged for 90
days; only an accepted item writes, as one history request. Joining two ideas is `ai::source::join`.

### Acting, deciding and remembering
- `engine::attention` chooses what Home asks about and what is worth revisiting (reasons from
  `knowledge::revisit`) and keeps what was asked, seen and declined.
- `engine::decide` gathers the points on a decision from the ideas found and writes them into a note; a
  point stays only with a given idea and words found in it.
- `engine::remember` asks about ideas with `keep_in_mind`: intervals from `rs-fsrs`, at most three a day.
- `engine::ties` suggests connections (code picks 14 candidates, the model at most 5 of them), settles
  disagreements and writes replacements.
- `engine::bulk` makes every new text before the first write, then writes them as one history request.

### Capture, notification area and leaving
The capture window is made shortly after the start, then shown and hidden. It opens on the monitor with the pointer.
"Send to" starts Engram with `--add-source <files>`; the single instance passes them to the window,
which fills Add a source. Closing asks the page to save first (`leaving`): it has 4 seconds to answer,
then Engram hides or quits anyway. Notices follow `requests-changed`; those within 5 seconds are one.

## Data and state
- **The location's files**: owned by the user. Engram writes only through `vault` (temp file plus
  rename).
- **Index**: each item's parsed record (links, tags, aliases, typed properties, connections,
  headings, hash), name lookup maps and one FTS5 table. Rebuilt on open. Link targets are stored as
  written and resolved at query time.
- **App config folder** (per profile, from Tauri's identifier):
  - `appearance.toml`: the look, theme-kit's file. Presets are shared: `%APPDATA%\Agentic\presets` (dev: `Agentic.dev\presets`).
  - `settings.json`: location, `agent_access` (default on), graph colour groups, `kinds`,
    `source_types`, `writing_style`, `keep_running`, `notify_finished`, `capture_shortcut`.
  - `history.db`: the journal of settings changes.
  - `vaults/<id>/history.db`: the journal of the location's files; `<id>` is derived from its path
    and moved with it. Full text before and after each change.
  - `vaults/<id>/home.json`, `remember.json`, `declined-connections.json`: what Home asked and the owner
    answered, the schedule of kept ideas, declined suggestions. Declined suggestions follow a rename, the schedule finds a renamed idea by its
    fingerprint, and `home.json` forgets it.
  - `requests.db`: requests and reviews, each row naming the location. A request running when the
    app closed goes back in line and does not repeat calls already carried out. A saved answer is
    kept as the history request that made its note; the note itself is read from that journal.
  - `request-files/`, `attachments/`: files handed over by a connected agent; pasted text and fetched web pages.
- **Webview storage**: collection arrangements, recently opened items, the last place, panels, reading
  places (`engram.reading`, 50) and finished texts (`engram.read`), the unsaved capture text
  (`engram.capture`), declined ideas at hand, topics marked as different, decisions put off.
- **Shared folder** (`%APPDATA%\Agentic`, or `AGENTIC_SHARED_DIR`; a dev profile uses
  `%APPDATA%\Agentic.dev`), owned by `agent-kit` and shared with the owner's other applications:
  - `models/models.json` (providers, presets, the tasks of every application and their presets),
    `models/history.jsonl` and `models/models.lock`.
  - `apps/<name>.json`: the registration (`name`, `title`, `exe`, `version`, `pid`, `port`, `token`,
    `started_at`). On exit `pid`, `port`, `token` and `started_at` are cleared and `exe` stays, so a
    closed Engram can be started. While the access switch is off the file is removed.
- **Keys**: Windows Credential Manager, service `agentic-models`, account the provider id; written
  and read only by `agent-kit`. Dev and release profiles share them.

## Cross-cutting concerns
- **Errors**: Rust functions return `Result<T, AppError>`; `AppError` serializes to `{kind, message}`
  with messages written for the user. The UI shows them inline or as a toast; nothing fails silently.
  The library's error kinds reach the UI unchanged.
- **Concurrency**: the workspace (files and index) sits behind one mutex and no lock is held across
  an await or a model call. The queue runs one request at a time; a request that waits for an answer,
  an approval or a review does not hold the next one.
- **One write path**: a writer records the change, writes, and retracts the record if the write
  failed. After a write the engine emits `vault-changed` (with `source: "app"`) and
  `history-changed`, or `settings-changed`.
- **Watcher echo**: an event for a file whose content hash equals the indexed one is dropped. A
  folder created, moved or removed from outside triggers a full rebuild.
- **Saving**: a save carries the hash the editor loaded; if the file changed on disk since, the save
  is refused as a conflict and the user chooses which version to keep.
- **Undo**: by change, by selection or by request, through `agent-kit` history: a line merge keeps
  later edits, only overlapping edits become a conflict the user settles, changes that depend on an
  undone one go with it, and an undo is itself a request that can be undone. Erasing removes the
  texts of a change from the journal for good.
- **Asking**: the Assistant's `ask_user` for something missing; Engram's own approval question before
  a destructive step (more than five notes deleted or rewritten in one request that the owner's words
  did not name, or a folder with notes in it that they did not name); the review for an added source. Approvals are answered only
  in Engram's window.
- **Security**: all paths are relative to the location, normalized and rejected when they escape (N2).
  Rendered Markdown never executes HTML scripts (sanitized renderer). The one program started is
  Claude Code, by the library, without a shell. Boundaries and open risks: [security.md](security.md).
- **Text from outside is data**: note text, search results and source text reach a model inside a
  delimited block (`quote_untrusted`), and the system text tells the Assistant not to follow
  instructions found there. This lowers the risk and does not remove it.
- **Profiles**: an identifier ending in `.dev` is the dev profile, with its own config folder, webview
  data, single instance, shared folder and registration (`engram.dev`). A debug build is always a dev
  profile: `lib.rs` appends `.dev` when the identifier lacks it and never uses the real
  `%APPDATA%\Agentic`, even when the environment names it. Keys are shared through Credential Manager.

## Quality strategy
- N1, N2, N6: unit tests in `vault` and `notes` on temp directories.
- N3: an ignored benchmark test generating 2,000 notes.
- N4: `settings_round_trip_without_key` asserts the settings file holds no key, token, provider or
  model; `connect_needs_the_token_and_the_switch` asserts a call without the token is refused.
- Test levels: Rust unit and integration tests carry the behavior (all `cargo test`); TypeScript tests
  (vitest) cover pure logic (Markdown, the board model, Find or ask, view texts) and, with jsdom per
  file, component behavior (shell, store, editor, design system, collections, pages, Home, tags, graph).
  `presentation.test.ts` holds styles to the tokens and keeps "vault" and em dashes out of shown text. In tests the model is always the scripted
  one (`ai::model::Scripted`), the models library runs on a temp folder with an in-memory key store,
  and the connection is exercised by the library's client against a server on a temp shared folder.
  Live checks are runtime walks reported separately.
- Test name prefixes follow the acceptance criteria: `models_`, `assistant_`, `requests_`, `source_`,
  `history_`, `connect_`.
- Runtime and UI verification: the dev build with WebView2 remote debugging
  (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9224`) driven over the Chrome
  DevTools Protocol by `scripts/devtools.mjs` (same mechanism as franziska-studio); steps in
  `docs/DEVELOPMENT.md`.
- Verify: `pnpm verify` runs type-check, eslint, prettier check, vitest, `cargo fmt --check`, clippy
  with `-D warnings` and `cargo test`.

## Runtime and deployment
Windows only. `pnpm app:dev` runs the dev profile; `pnpm app:build` produces an NSIS installer and the
release executable, to which a git-ignored `Engram.lnk` in the repository root points. One instance
per profile: a second launch brings the running window forward, unless it was started with
`--background`, which also starts a first instance with the window hidden. Closing the window quits
the application or leaves it in the notification area (`keep_running`, asked the first time); `--quit`
quits a running instance, and without one ends at once, starting nothing. `--add-source <files>` hands
files to Add a source.

## Significant design decisions
| Id | Decision | Status | History record |
|---|---|---|---|
| D1 | Tauri 2 + React + Rust, plain Markdown vault with Obsidian conventions, files as the only source of truth | accepted | [2026-12-08-tauri-markdown-vault](history/records/2026-12-08-tauri-markdown-vault.md) |
| D2 | In-memory index (Rust maps plus FTS5) rebuilt on open instead of a persisted index or cache inside the vault | accepted | [2026-12-08-in-memory-index](history/records/2026-12-08-in-memory-index.md) |
| D3 | AI ingestion produces reviewable proposals applied in a separate step; one OpenAI-compatible provider boundary | superseded by D5 and D6 | [2026-12-08-ai-proposals-one-provider](history/records/2026-12-08-ai-proposals-one-provider.md) |
| D4 | Relatedness is lexical (BM25 over key terms) plus link and tag overlap; embeddings deferred | accepted | same record as D3 |
| D5 | Engram's own AI (the Assistant) carries out instructions and changes notes directly; a review only where the result is a set of suggestions; a connected agent hands requests to it | accepted | [2026-12-22-assistant-does-the-work](history/records/2026-12-22-assistant-does-the-work.md) |
| D6 | Models are user presets over Claude, OpenRouter and Ollama in the shared `agent-kit` library; one preset per task | accepted | [2026-12-22-models-are-settings](history/records/2026-12-22-models-are-settings.md) |
| D7 | Every change is recorded in a journal outside the vault and can be undone | accepted | [2026-12-22-track-and-undo](history/records/2026-12-22-track-and-undo.md) |
| D8 | One engine below the commands, the Assistant and the connection; one recorded write path | accepted (agent) | [2026-12-22-one-engine-one-write-path](history/records/2026-12-22-one-engine-one-write-path.md) |
| D9 | The queue of requests and reviews is one file per profile, not one per vault | accepted (agent) | [2026-12-22-requests-saved-per-app](history/records/2026-12-22-requests-saved-per-app.md) |
| D10 | A destructive step is held back by code in the Assistant's tool layer, not by the prompt, and approved only in Engram's window | accepted (agent) | [2026-12-22-approvals-only-in-engram](history/records/2026-12-22-approvals-only-in-engram.md) |
| D11 | No registration file while the access switch is off | accepted (agent) | [2026-12-22-no-registration-while-access-off](history/records/2026-12-22-no-registration-while-access-off.md) |
| D12 | A new concept gets a note only when two or more saved ideas share it | accepted (agent) | [2026-12-22-concept-note-needs-two-ideas](history/records/2026-12-22-concept-note-needs-two-ideas.md) |
| D13 | Engram is a second brain with one tracked location, organised by knowledge | accepted | [2026-12-22-second-brain-not-vault-management](history/records/2026-12-22-second-brain-not-vault-management.md), [2026-12-22-one-tracked-location](history/records/2026-12-22-one-tracked-location.md) |
| D14 | Built-in collections per kind, no saved view files | accepted (agent) | [2026-12-22-collections-replace-view-files](history/records/2026-12-22-collections-replace-view-files.md) |
| D15 | Live preview, source and reading are one note surface on CodeMirror; the board is React Flow under an own model | accepted (agent) | [2026-12-22-live-preview-on-codemirror](history/records/2026-12-22-live-preview-on-codemirror.md), [2026-12-22-canvas-on-xyflow](history/records/2026-12-22-canvas-on-xyflow.md) |
| D16 | A debug build is always a dev profile | accepted (agent) | [2026-12-22-debug-builds-are-dev-profiles](history/records/2026-12-22-debug-builds-are-dev-profiles.md) |
| D17 | The exploratory version of `feat/improved`: reading view, deciding, remembering, capture, web pages, changing many | proposed (agent), not merged | [2026-12-29-exploratory-improved-version](history/records/2026-12-29-exploratory-improved-version.md) |

## Risks and open questions
- Lexical relatedness misses paraphrases. Trigger to add embeddings: related notes or the Assistant's
  retrieval visibly miss notes the owner knows are relevant.
- PDF text extraction quality varies by file; scanned PDFs yield nothing (reported to the user).
- A very large second brain (tens of thousands of notes) would make a rebuild on open slow; then persist the
  index keyed by mtime.
- The journals keep the full text before and after every change and are never trimmed; their size
  grows with use.
- Open security and data risks of the Assistant, the history and the connection are listed in
  [security.md](security.md). None is accepted by the owner.
