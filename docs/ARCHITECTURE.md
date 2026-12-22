# Architecture

How the system is, or is planned to be, built. States the current outcome only: reasoning and rejected
alternatives belong in [history/](history/README.md), required behavior in [SPEC.md](SPEC.md), upcoming
work in [PLAN.md](PLAN.md).

Status: implemented <!-- proposed | implemented | partly implemented; PLAN.md says which parts -->

## Context and scope
Inside: one Windows desktop application (Tauri 2) that owns a view of one open vault at a time.
Outside: the vault folder on disk (shared with Obsidian and other editors, which may change it at any
time); the models the owner chose, reached through the shared `agent-kit` library (the Claude Code
program, OpenRouter, Ollama); the Windows Credential Manager (provider keys, kept by the library);
the folder shared between the owner's applications (`%APPDATA%\Agentic`: model presets and the
registrations of running applications); Franziska, the owner's assistant application, which calls
Engram over a connection on this computer; and source files the user picks.

## Overview
The Markdown files are the only source of truth. The Rust back end reads them into an in-memory
index (notes, links, tags and aliases as Rust maps, plus an in-memory SQLite FTS5 table used only for
full-text search) that is rebuilt when a vault opens and updated per file on every write and on
file-watcher events; the index is never persisted and the vault holds no Engram-specific file.

Below every caller sits one `engine`: it holds the open vault, the settings, the model seam, the
change log and the queue of requests, and offers every operation as a plain method. Three callers
use it and nothing else: the Tauri commands (the UI), the Assistant's tools, and the connection for
Franziska. Every write to the vault or to settings carries a `ChangeCtx` (who asked, for which
request) and is recorded in a journal outside the vault before it is written, so it can be undone.

An instruction typed into the instruction box, added from "Add a source" or handed over by Franziska
becomes a saved request. Requests run one at a time. The Assistant carries one out with tools over
the engine; adding a source is one of those tools and ends in a saved review that the owner changes
and saves. The React front end is a thin client: it calls typed Tauri commands and listens to events
(`vault-changed`, `settings-changed`, `requests-changed`, `history-changed`, `open-in-app`,
`ask-delta`).

Vault conventions (created for new vaults, not required of opened ones):

| Folder / file | Holds | `type` frontmatter |
|---|---|---|
| `Ideas/` | atomic idea notes, one idea each | `idea` |
| `Sources/` | one note per added source: metadata, summary, links to its ideas | `source` |
| `Sources/text/` | extracted source text as Markdown (`<title> (text).md`), read-only by convention | `source-text` |
| `Concepts/` | hub notes for recurring concepts, people and works | `concept` |
| `Journal/` | daily notes `YYYY-MM-DD.md` | `journal` |
| `Inbox/` | quick captures and saved answers | none |
| `log.md` | append-only record: `## [YYYY-MM-DD] ingest \| Title` | none |
| `.trash/` | deleted notes (same convention as Obsidian's vault trash) | - |

Types are navigation aids read from frontmatter; a note without one is `note`. Nothing is enforced.

## Components
| Component | Responsibility (what it owns, and what it does not) | Location |
|---|---|---|
| `vault` | Vault root, safe relative paths, atomic file read/write/rename/trash, folder listing, vault creation. Knows nothing of Markdown. | `src-tauri/src/vault.rs` |
| `markdown` | Pure parsing: frontmatter, title, wikilinks, tags, headings, plain text; link rewriting for renames; frontmatter writing. No I/O. | `src-tauri/src/markdown.rs` |
| `index` | In-memory model plus FTS5: scan, per-file update, link resolution, search, backlinks, mentions, related notes, graph, tags, health. Reads files through `vault`. | `src-tauri/src/index.rs` |
| `notes` | `Workspace`: note and folder operations over vault and index (create, save, append, rename with link rewrite, delete, daily note, templates). Each write takes a `ChangeCtx` and is recorded before it is written. | `src-tauri/src/notes.rs` |
| `watch` | File watcher on the vault; debounced paths go to the engine. | `src-tauri/src/watch.rs` |
| `changes` | `ChangeCtx` and `Origin` (user, Engram's AI, Franziska); the `ChangeLog` contract (`record`, `record_move`, `retract`); `JournalLog`, which keeps the records in `agent-kit` journals. | `src-tauri/src/changes.rs` |
| `settings` | The settings file (recent vaults, vault parent, appearance, the switch for Franziska). Saved atomically; a file that cannot be read is an error, never replaced by defaults. Holds no key and no model choice. | `src-tauri/src/settings.rs` |
| `requests` | The saved queue: request states, questions, the transcript of tool calls, reviews. One SQLite file. Does not run anything. | `src-tauri/src/requests/` |
| `ai::model` | The only seam to models: the `Model` trait over `agent-kit` models (`answer`, `run`, `available`, `ui`), the two registered tasks (`engram.assistant`, `engram.add_source`), and a scripted model for tests. | `src-tauri/src/ai/model.rs` |
| `ai::assistant` | The Assistant: system text, its tools over the engine, the run of one request, and the guard that holds a destructive call back until the owner says yes. | `src-tauri/src/ai/assistant.rs` |
| `ai::source` | Add a source: chunking, extraction by the user's instruction, comparison with existing notes, the review (importance, place, links, starting ticks), and the writer that applies what was picked. The model only proposes. | `src-tauri/src/ai/source.rs` |
| `ai::readers` | Source files to text and sections (txt, md, srt, vtt, html, epub, pdf). No model. | `src-tauri/src/ai/readers.rs` |
| `ai::ask` | Retrieval from `index`, answer prompt, connection suggestions. Its commands remain; no view calls them since the Assistant replaced the Ask view. | `src-tauri/src/ai/ask.rs` |
| `engine` | The application below its callers: state and every operation, one file per area (vault, notes, query, settings, history, requests, source, ask, link). Emits the events through an `EventSink`. Knows nothing of Tauri. | `src-tauri/src/engine/` |
| `link` | The connection for Franziska: serves the nine functions over the engine while the owner allows it, keeps or removes the registration, and decides whether a launch shows the window (`--background`). | `src-tauri/src/link/` |
| `commands` | Thin Tauri commands, one file per area, and the event sink to the webview. With `lib.rs` and the two commands in `link`, the only code that knows Tauri. | `src-tauri/src/commands/`, `lib.rs` |
| `agent-kit` (copy) | The shared library, version 0.1.3: `models` (providers, presets, tasks), `history` (journal and undo), `connect` (registration, server, client), `tools`, `paths`. Changed only in `C:\Dev\Agentic\Libraries\agent-kit` and copied in. | `src-tauri/crates/agent-kit`, `src/agent-kit/models` |
| UI shell | Window chrome, navigation, quick find, theme tokens ([DESIGN.md](DESIGN.md)), shared dialog and Markdown rendering. | `src/app/`, `src/design/` |
| UI features | Assistant (instruction box, request cards, questions), Review, History (with earlier versions and conflicts), Models (the library's page), Add a source (`ingest`), Settings, Notes, Graph, Health. | `src/features/*` |
| UI core | Typed command client, event subscriptions, stores. | `src/core/` |

## Dependencies
- Rust: `commands`, `link`, `ai::assistant` -> `engine` -> `requests`, `changes`, `ai::model`,
  `ai::source`, `ai::ask`, `ai::readers`, `settings`, `watch`, `notes` -> `index` -> `vault`,
  `markdown`. `markdown` depends on nothing internal. The engine starts the Assistant for a request
  and hands it a handle to itself; the Assistant never reaches below the engine.
- Tauri is known only to `commands`, `lib.rs` and the two commands in `link/mod.rs`. Events leave the
  engine through the `EventSink` trait; the window is shown through a closure that `lib.rs` gives
  `link`.
- Models are reached only through `ai::model` (and from there `agent-kit`); the journals only
  through `changes`; the file system of the vault only through `vault` (and `ai::readers` for the
  picked source file); keys only inside `agent-kit`.
- UI: `features -> core -> @tauri-apps/api`. Features meet through the shell's navigation store and
  a few shared state modules (`assistant/state`, `models/state`).

## Interfaces
| Interface | Provider | Consumers | Contract (where defined) | Stability |
|---|---|---|---|---|
| Tauri commands and events | `commands`, `link` | UI core | `src/core/api.ts` mirrors `src-tauri/src/commands/*.rs` and the handler list in `lib.rs`; serde types in each module | draft |
| `Model` | `ai::model` | `ai::assistant`, `ai::source`, `ai::ask`, `engine` | trait in `model.rs`; behaviour in the library's `docs/INTERFACES.md` section 2 | draft |
| `ChangeLog` | `changes` | `notes`, `engine` | trait in `changes.rs`; journal behaviour in INTERFACES.md section 3 | draft |
| The nine functions | `link` | Franziska | INTERFACES.md section 4.4 (names and arguments frozen); what Engram offers under them is listed by `describe` | frozen by the library |
| Models page | `agent-kit` web copy | `features/models` | one command `models_ui(cmd, args)`; INTERFACES.md sections 2.4 and 2.5 | frozen by the library |
| Vault file conventions | `ai::source`, `notes` | user, Obsidian | table above; frontmatter keys `type`, `tags`, `aliases`, `source`, `author`, `created` | draft |
| Review form | `ai::source` prompts | `ai::source` parser, `features/review` | types in `source.rs` (`Importance`, `Place`, `Relation`, `Strength`, `Review`) | draft |

### The connection for Franziska
Served on `127.0.0.1` at a random port as MCP over HTTP, behind a bearer token made new at each
start; the registration file `<shared>/apps/<name>.json` tells her where (`name` is `engram`, or
`engram.dev` for the dev profile). What Engram puts under the nine functions
(`src-tauri/src/link/functions.rs`):

| Function | In Engram |
|---|---|
| `describe` | What can be read, the workflows, actions and settings below, and the statement that everything not listed goes to the Assistant through `request`. |
| `read` | `notes`, `note`, `search`, `graph`, `health`, `requests`, `request`, `review`, `history`, `versions`, `settings`. Lists are paged; a long note is paged by characters. |
| `workflow` | `ask` (a question answered from the notes) and `add_source` (a text or files and an instruction). Each becomes a request. |
| `request` | Hands an instruction to the Assistant with the owner's own words; with a `request_id` it is a follow-up, with `resume` it continues a stopped request. Files are copied into the config folder. |
| `progress` | State, summary, last progress lines, answer, review id; long poll up to 25 seconds; answers a question; cancels. An approval is never answered here. |
| `open` | Brings the window forward and shows a note, a request, a review, Settings or History. |
| `settings` | Lists five settings; sets appearance and the vault parent, each as one history request by Franziska. The access switch is read only. |
| `history` | Lists requests and the single changes made outside a request; `undo_change`, `undo_some`, `undo_request`. An undo that would change the access switch is refused. |
| `action` | `daily_note`, `append`, `create_note`, written with origin Franziska. |

Nothing in `link` calls a model. Review `skip` from a caller counts only when the owner's words came
with it.

## Data and state
- **Vault files**: owned by the user. Engram writes only through `vault` (temp file plus rename).
- **Index**: a map from note path to its parsed record (links, tags, aliases, headings, hash) and
  name lookup maps, plus one FTS5 table over title and body. Rebuilt on open. Link targets are stored
  as written and resolved at query time by one `resolve(target, from)` function, so creating a note
  resolves waiting links without a rewrite.
- **App config folder** (per profile, from Tauri's identifier; `<config>` below):
  - `settings.json`: recent vaults, vault parent, appearance, `franziska_access` (default on).
  - `history.db`: the journal of settings changes.
  - `vaults/<id>/history.db`: the journal of one vault's notes and folders; `<id>` is derived from
    the vault's path. Full text before and after each change.
  - `requests.db`: the queue for all vaults (table `requests`, each row naming its vault, and table
    `reviews`). A request holds its text, the owner's words, its questions, the transcript of tool
    calls and their results. A request that was running when the app closed goes back in line and
    does not repeat the calls already carried out.
  - `request-files/`: copies of the files handed over with a request by Franziska.
  - `attachments/`: text pasted into the instruction box or "Add a source", saved as a file.
- **Shared folder** (`%APPDATA%\Agentic`, or `AGENTIC_SHARED_DIR`; the dev profile sets it to
  `%APPDATA%\Agentic.dev`), owned by `agent-kit` and shared with the owner's other applications:
  - `models/models.json` (providers, presets, the tasks of every application and their presets),
    `models/history.jsonl` and `models/models.lock`.
  - `apps/<name>.json`: the registration (`name`, `title`, `exe`, `version`, `pid`, `port`, `token`,
    `started_at`). On exit `pid`, `port`, `token` and `started_at` are cleared and `exe` stays, so a
    closed Engram can be started. While the access switch is off the file is removed.
- **Keys**: Windows Credential Manager, service `agentic-models`, account the provider id; written
  and read only by `agent-kit`. Dev and release profiles share them.
- **Ask**: `ask-delta` events while an answer is written; nothing is saved.

## Cross-cutting concerns
- **Errors**: Rust functions return `Result<T, AppError>`; `AppError` serializes to `{kind, message}`
  with messages written for the user. The UI shows them inline or as a toast; nothing fails silently.
  The library's error kinds reach the UI unchanged.
- **Concurrency**: the workspace (vault and index) sits behind one mutex and no lock is held across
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
- **Security**: all note paths are vault-relative, normalized and rejected when they escape (N2).
  Rendered Markdown never executes HTML scripts (sanitized renderer). The one program started is
  Claude Code, by the library, without a shell. Boundaries and open risks: [security.md](security.md).
- **Text from outside is data**: note text, search results and source text reach a model inside a
  delimited block (`quote_untrusted`), and the system text tells the Assistant not to follow
  instructions found there. This lowers the risk and does not remove it.
- **Configuration**: profiles by Tauri config (`tauri.dev.conf.json`, identifier suffix `.dev`): the
  dev profile has its own config folder, shared folder and registration name.

## Quality strategy
- N1, N2, N6: unit tests in `vault` and `notes` on temp directories.
- N3: an ignored benchmark test generating 2,000 notes.
- N4: `settings_round_trip_without_key` asserts the settings file holds no key, token, provider or
  model; `connect_needs_the_token_and_the_switch` asserts a call without the token is refused.
- Test levels: Rust unit and integration tests carry the behavior (all `cargo test`); TypeScript tests
  (vitest) cover pure UI logic (text helpers of the Assistant, Review and History views, wikilink and
  fuzzy matching, and the library's Models page logic). In tests the model is always the scripted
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
the application.

## Significant design decisions
| Id | Decision | Status | History record |
|---|---|---|---|
| D1 | Tauri 2 + React + Rust, plain Markdown vault with Obsidian conventions, files as the only source of truth | accepted | [2026-12-08-tauri-markdown-vault](history/records/2026-12-08-tauri-markdown-vault.md) |
| D2 | In-memory index (Rust maps plus FTS5) rebuilt on open instead of a persisted index or cache inside the vault | accepted | [2026-12-08-in-memory-index](history/records/2026-12-08-in-memory-index.md) |
| D3 | AI ingestion produces reviewable proposals applied in a separate step; one OpenAI-compatible provider boundary | superseded by D5 and D6 | [2026-12-08-ai-proposals-one-provider](history/records/2026-12-08-ai-proposals-one-provider.md) |
| D4 | Relatedness is lexical (BM25 over key terms) plus link and tag overlap; embeddings deferred | accepted | same record as D3 |
| D5 | Engram's own AI (the Assistant) carries out instructions and changes notes directly; a review only where the result is a set of suggestions; Franziska hands requests to it | accepted | [2026-12-22-assistant-does-the-work](history/records/2026-12-22-assistant-does-the-work.md) |
| D6 | Models are user presets over Claude, OpenRouter and Ollama in the shared `agent-kit` library; one preset per task | accepted | [2026-12-22-models-are-settings](history/records/2026-12-22-models-are-settings.md) |
| D7 | Every change is recorded in a journal outside the vault and can be undone | accepted | [2026-12-22-track-and-undo](history/records/2026-12-22-track-and-undo.md) |
| D8 | One engine below the commands, the Assistant and the connection; one recorded write path | accepted (agent) | [2026-12-22-one-engine-one-write-path](history/records/2026-12-22-one-engine-one-write-path.md) |
| D9 | The queue of requests and reviews is one file per profile, not one per vault | accepted (agent) | [2026-12-22-requests-saved-per-app](history/records/2026-12-22-requests-saved-per-app.md) |
| D10 | A destructive step is held back by code in the Assistant's tool layer, not by the prompt, and approved only in Engram's window | accepted (agent) | [2026-12-22-approvals-only-in-engram](history/records/2026-12-22-approvals-only-in-engram.md) |
| D11 | No registration file while the access switch is off | accepted (agent) | [2026-12-22-no-registration-while-access-off](history/records/2026-12-22-no-registration-while-access-off.md) |
| D12 | A new concept gets a note only when two or more saved ideas share it | accepted (agent) | [2026-12-22-concept-note-needs-two-ideas](history/records/2026-12-22-concept-note-needs-two-ideas.md) |

## Risks and open questions
- Lexical relatedness misses paraphrases. Trigger to add embeddings: related notes or the Assistant's
  retrieval visibly miss notes the owner knows are relevant.
- PDF text extraction quality varies by file; scanned PDFs yield nothing (reported to the user).
- Very large vaults (tens of thousands of notes) would make a rebuild on open slow; then persist the
  index keyed by mtime.
- The journals keep the full text before and after every change and are never trimmed; their size
  grows with use.
- Open security and data risks of the Assistant, the history and the connection are listed in
  [security.md](security.md). None is accepted by the owner.
