# Engram

A local-first second brain for Windows. Engram creates and manages a vault of plain Markdown notes
(by default under `C:\Knowledge`), shows how they connect, and can read a book chapter, article or
transcript and turn it into linked idea notes for you to review. The vault follows Obsidian's
conventions, so Obsidian or any editor can open it, but nothing depends on Obsidian.

## What it does
- **Notes**: folders, quick find (Ctrl+K), a Markdown editor with `[[link]]` and `#tag` completion,
  a reading view, autosave, safe rename (links are rewritten) and delete to `.trash`.
- **Connections**: backlinks, outgoing links, unlinked mentions, similar notes, and a local graph
  beside every note; a graph of the whole vault.
- **Ingest**: drop an EPUB, PDF, Markdown, text, HTML or subtitle file, or paste text. The model
  proposes a summary and one note per idea, linked to the source, to shared concepts and to existing
  notes. You accept, edit or reject before anything is written.
- **Ask**: questions answered from your notes, naming the notes used; answers can be saved as notes.
- **Health**: broken links, unconnected notes, empty notes.

AI features need an OpenAI-compatible model provider, set in Settings. Everything else works without.

## Quick start
Needs Node with pnpm, the Rust toolchain and the WebView2 runtime.

```powershell
pnpm install
```

```powershell
pnpm app:dev
```

`pnpm app:build` produces the release executable and installer under `src-tauri/target/release`.

## Documentation
[docs/README.md](docs/README.md) maps the specification, architecture, design, plan and history.
