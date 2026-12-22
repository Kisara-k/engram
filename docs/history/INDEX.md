# History index

One line per record in `records/`, oldest first. Format and rules: [README.md](README.md).
Read this first, then open only the records you need.

<!-- history-index:start -->
- 2026-12-08 | decision | [AI ingestion as reviewed proposals behind one provider](records/2026-12-08-ai-proposals-one-provider.md) - AI ingestion yields reviewable proposals applied in a separate step; one OpenAI-compatible provider; lexical relatedness, no embeddings. [tags: ai, ingest]
- 2026-12-08 | decision | [In-memory index rebuilt on open](records/2026-12-08-in-memory-index.md) - Index is an in-memory Rust model plus FTS5 for text search, rebuilt on vault open; nothing derived is persisted. [tags: index, search]
- 2026-12-08 | decision | [Tauri desktop app over a plain Markdown vault](records/2026-12-08-tauri-markdown-vault.md) - Tauri 2 + React + Rust app over a plain Obsidian-compatible Markdown vault; files are the only source of truth. [tags: stack, vault]
- 2026-12-22 | decision | [Engram's own AI carries out instructions, also for Franziska](records/2026-12-22-assistant-does-the-work.md) - Engram gets an instruction box and an agent that edits the vault; Franziska delegates to it instead of doing the work herself. [tags: ai, assistant, franziska]
- 2026-12-22 | decision | [Models are user presets over three providers](records/2026-12-22-models-are-settings.md) - No model is built in; the user defines presets (provider, model, reasoning) shared across applications and assigns one per task. [tags: ai, models, settings]
- 2026-12-22 | decision | [Every change is recorded outside the vault and can be undone](records/2026-12-22-track-and-undo.md) - A journal in the app config folder records each change to notes and settings with before and after; undo by change, selection or request. [tags: history, undo]
<!-- history-index:end -->
