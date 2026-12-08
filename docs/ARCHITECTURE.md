# Architecture

How the system is, or is planned to be, built. States the current outcome only: reasoning and rejected
alternatives belong in [history/](history/README.md), required behavior in [SPEC.md](SPEC.md), upcoming
work in [PLAN.md](PLAN.md).

Status: implemented <!-- proposed | implemented | partly implemented; PLAN.md says which parts -->

## Context and scope
Inside: one Windows desktop application (Tauri 2) that owns a view of one open vault at a time.
Outside: the vault folder on disk (shared with Obsidian and other editors, which may change it at any
time), one OpenAI-compatible model endpoint chosen by the user, the Windows Credential Manager (API
key), and source files the user picks for ingestion.

## Overview
The Markdown files are the only source of truth. The Rust back end reads them into an in-memory
index (notes, links, tags and aliases as Rust maps, plus an in-memory SQLite FTS5 table used only for
full-text search) that is rebuilt when a vault opens and updated per file on every write and on
file-watcher events; nothing derived is persisted, so the index cannot go
stale across runs and the vault holds no Engram-specific file. The React front end is a thin client:
it calls typed Tauri commands and listens to events (`vault-changed`, `ingest-progress`, `ask-delta`).
AI features sit behind one provider trait with one implementation (OpenAI-compatible chat
completions); ingestion and question answering are pure functions over (text, index snapshot,
provider) that return proposals, and a separate apply step writes notes.

Vault conventions (created for new vaults, not required of opened ones):

| Folder / file | Holds | `type` frontmatter |
|---|---|---|
| `Ideas/` | atomic idea notes, one idea each | `idea` |
| `Sources/` | one note per ingested source: metadata, summary, links to its ideas | `source` |
| `Sources/text/` | extracted source text as Markdown, read-only by convention | `source-text` |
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
| `notes` | Note operations that combine vault and index: create, save, rename with link rewrite, delete, daily note, templates. | `src-tauri/src/notes.rs` |
| `watch` | File watcher on the vault; debounced paths go to `index` and out as `vault-changed`. | `src-tauri/src/watch.rs` |
| `ai::provider` | The only boundary to a model: `ChatProvider` trait, OpenAI-compatible implementation, scripted stub for tests. | `src-tauri/src/ai/provider.rs` |
| `ai::readers` | Source files to text and sections (txt, md, srt, vtt, html, epub, pdf). No model. | `src-tauri/src/ai/readers.rs` |
| `ai::ingest` | Section chunking, extraction prompt, tolerant JSON parsing, proposals, apply step that writes notes through `notes`. | `src-tauri/src/ai/ingest.rs` |
| `ai::ask` | Retrieval from `index`, answer prompt, connection suggestions. | `src-tauri/src/ai/ask.rs` |
| `settings` | App settings file (recent vaults, provider address and model, appearance) and the key in the credential store. | `src-tauri/src/settings.rs` |
| `commands` | Tauri commands and events: the only place that knows Tauri; holds app state (open vault, index, jobs). | `src-tauri/src/commands.rs`, `lib.rs` |
| UI shell | Window chrome, navigation, quick find, theme tokens ([DESIGN.md](DESIGN.md)), shared dialog and Markdown rendering. | `src/app/`, `src/design/` |
| UI features | Notes (tree, editor, reading view, connection panel), Graph, Ingest, Ask, Health, Settings. | `src/features/*` |
| UI core | Typed command client, event subscriptions, stores. | `src/core/` |

## Dependencies
- Rust: `commands -> notes, ai::*, watch, settings -> index -> vault, markdown`. `markdown` and
  `ai::provider` depend on nothing internal. `ai::ingest` and `ai::ask` receive the provider as a
  trait object. Only `commands`, `watch` (event emit through a callback) and `lib.rs` touch Tauri.
- The model endpoint is reached only through `ai::provider`; the credential store only through
  `settings`; the file system only through `vault` (and `ai::readers` for the picked source file).
- UI: `features -> core -> @tauri-apps/api`; features do not import each other except through the
  shell's navigation store.

## Interfaces
| Interface | Provider | Consumers | Contract (where defined) | Stability |
|---|---|---|---|---|
| Tauri commands and events | `commands` | UI core | `src/core/api.ts` mirrors `commands.rs`; serde types in each module | draft |
| `ChatProvider` | `ai::provider` | `ai::ingest`, `ai::ask` | trait in `provider.rs`: `stream(messages, on_text, cancel)` and `complete(messages, cancel)` | draft |
| Vault file conventions | `ai::ingest`, `notes` | user, Obsidian | table above; frontmatter keys `type`, `tags`, `aliases`, `source`, `author`, `created` | draft |
| Extraction JSON | `ai::ingest` prompt | `ai::ingest` parser | schema in `ingest.rs` (`summary`, `ideas[] {title, body, quote, tags, concepts, related}`) | draft |

## Data and state
- **Vault files**: owned by the user. Engram writes only through `vault` (temp file plus rename).
- **Index**: a map from note path to its parsed record (links, tags, aliases, headings, hash) and
  name lookup maps, plus one FTS5 table over title and body. Rebuilt on open. Link targets are stored
  as written and resolved at query time by one `resolve(target, from)` function, so creating a note
  resolves waiting links without a rewrite.
- **Settings**: `settings.json` in the app config directory; API key in Windows Credential Manager
  under service `engram` (dev and test profiles use their own identifier and service).
- **Ingest jobs**: in memory. Proposals live in the job until applied or dismissed; the extracted
  source text is written to `Sources/text/` only at apply. Closing the app discards unapplied jobs.
- **Ask threads**: in memory in the UI; saved only when the user saves an answer as a note.

## Cross-cutting concerns
- **Errors**: Rust functions return `Result<T, AppError>`; `AppError` serializes to `{kind, message}`
  with messages written for the user. The UI shows them inline or as a toast; nothing fails silently.
- **Concurrency**: the index sits behind a mutex and every command takes it briefly; long work
  (scan, ingestion, model calls) runs on the async runtime or a blocking task and never holds the
  lock across a model call. One writer rule: file writes happen in `notes`/`ingest::apply` under the
  index lock so watcher events for our own writes are idempotent re-indexes.
- **Watcher echo**: an event for a file whose content hash equals the indexed one is dropped, so the
  app's own writes raise no `vault-changed`; the UI refreshes itself after its own changes. A folder
  created, moved or removed from outside triggers a full rebuild.
- **Saving**: a save carries the hash the editor loaded; if the file changed on disk since, the save
  is refused as a conflict and the user chooses which version to keep.
- **Security**: all note paths are vault-relative, normalized and rejected when they escape (N2).
  Rendered Markdown never executes HTML scripts (sanitized renderer). No shell-outs.
- **Prompt injection**: source text is data. The extraction prompt asks for JSON only; the result can
  only become proposals a user reviews, never commands or file paths (titles are sanitized to file names).
- **Configuration**: profiles by Tauri config (`tauri.dev.conf.json`, identifier suffix `.dev`), as in
  franziska-studio.

## Quality strategy
- N1, N2, N6: unit tests in `vault` and `notes` on temp directories.
- N3: an ignored benchmark test generating 2,000 notes.
- N4: the stub provider in tests; a settings test asserts no key in the file.
- Test levels: Rust unit and integration tests carry the behavior (all `cargo test`); TypeScript tests
  (vitest) cover pure UI logic (wikilink remark plugin, graph data shaping, fuzzy match). The model is
  always `StubProvider` in tests; live checks are runtime walks reported separately.
- Runtime and UI verification: the dev build with WebView2 remote debugging
  (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9224`) driven over the Chrome
  DevTools Protocol by `scripts/devtools.mjs` (same mechanism as franziska-studio); steps in
  `docs/DEVELOPMENT.md`.
- Verify: `pnpm verify` runs type-check, eslint, prettier check, vitest, `cargo fmt --check`, clippy
  with `-D warnings` and `cargo test`.

## Runtime and deployment
Windows only. `pnpm app:dev` runs the dev profile; `pnpm app:build` produces an NSIS installer and the
release executable, to which a git-ignored `Engram.lnk` in the repository root points.

## Significant design decisions
| Id | Decision | Status | History record |
|---|---|---|---|
| D1 | Tauri 2 + React + Rust, plain Markdown vault with Obsidian conventions, files as the only source of truth | accepted | [2026-12-08-tauri-markdown-vault](history/records/2026-12-08-tauri-markdown-vault.md) |
| D2 | In-memory index (Rust maps plus FTS5) rebuilt on open instead of a persisted index or cache inside the vault | accepted | [2026-12-08-in-memory-index](history/records/2026-12-08-in-memory-index.md) |
| D3 | AI ingestion produces reviewable proposals (summary, atomic ideas, concepts) following the LLM-wiki pattern, applied in a separate step; one OpenAI-compatible provider boundary | accepted | [2026-12-08-ai-proposals-one-provider](history/records/2026-12-08-ai-proposals-one-provider.md) |
| D4 | Relatedness is lexical (BM25 over key terms) plus link and tag overlap; embeddings deferred | accepted | same record as D3 |

## Risks and open questions
- Lexical relatedness misses paraphrases. Trigger to add embeddings: related notes or Ask retrieval
  visibly miss notes the owner knows are relevant. The provider boundary would gain `embed`.
- PDF text extraction quality varies by file; scanned PDFs yield nothing (reported to the user).
- Very large vaults (tens of thousands of notes) would make a rebuild on open slow; then persist the
  index keyed by mtime.
- Model output that is not valid JSON: one repair attempt, then the section is reported as failed.
