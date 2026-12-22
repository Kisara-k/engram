# Engram

A local-first second brain for Windows. Engram creates and manages a vault of plain Markdown notes
(by default under `C:\Knowledge`), shows how they connect, and has an assistant of its own that
carries out what you ask: it can read a book chapter, article or transcript and turn it into linked
idea notes for you to review. The vault follows Obsidian's conventions, so Obsidian or any editor
can open it, but nothing depends on Obsidian.

## What it does
- **Assistant**: type an instruction or a question. Engram's AI works out the steps, reads what it
  needs and makes the changes; a question is answered from your notes, naming the notes used.
  Requests run one at a time and survive closing the app. It asks only when something is missing or
  before deleting or rewriting many notes you did not name.
- **Add a source**: drop an EPUB, PDF, Markdown, text, HTML or subtitle file, or paste text, and say
  what you want from it. Each idea is compared with your notes and shown in a review, ranked, with
  its place (new note, addition to an existing note, already covered) and its links; you change the
  ticks and save. "Just add them" skips the review.
- **History**: every change to notes and settings, by you, the Assistant or Franziska, is recorded
  outside the vault. Undo one change, several, or everything a request did; restore an earlier
  version of a note; erase a recorded change for good.
- **Notes**: folders, quick find (Ctrl+K), a Markdown editor with `[[link]]` and `#tag` completion,
  a reading view, autosave, safe rename (links are rewritten) and delete to `.trash`.
- **Connections**: backlinks, outgoing links, unlinked mentions, similar notes, and a local graph
  beside every note; a graph of the whole vault.
- **Health**: broken links, unconnected notes, empty notes, untagged notes.
- **Models**: no model is built in. On Settings, Models you define presets (Claude through the
  Claude Code program, OpenRouter or Ollama) and choose which one each AI task runs on; the presets
  are shared with the owner's other applications. Everything that needs no model works without one.
- **Franziska**: the owner's assistant application can read the vault, hand requests to Engram's
  Assistant, change some settings and undo changes, on this computer only, while the switch in
  Settings allows it. What this exposes is in [docs/security.md](docs/security.md).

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
