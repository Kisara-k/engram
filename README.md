# Engram

A local-first second brain for Windows. Engram holds what you know as sources, ideas, concepts,
questions, notes, a journal and boards, shows how they connect, and has an assistant of its own that
carries out what you ask: it can read a book chapter, article or transcript and turn it into linked
idea notes for you to review. Everything is plain Markdown (boards are JSON Canvas) in one folder,
by default `C:\Knowledge\Second Brain`, which Obsidian or any editor can open; nothing depends on
them or on Engram.

## What it does
- **Assistant**: type an instruction or a question. Engram's AI works out the steps, reads what it
  needs and makes the changes; a question is answered from your notes, naming the notes used.
  Requests run one at a time and survive closing the app. It asks only when something is missing or
  before deleting or rewriting many notes you did not name.
- **Add a source**: drop an EPUB, PDF, Markdown, text, HTML or subtitle file, paste text, or give the
  address of a web page, and say what you want from it. Each idea is compared with your notes and shown in a review, ranked, with
  its place (new note, addition to an existing note, already covered) and its links; you change the
  ticks and save. "Just add them" skips the review.
- **Home and pages**: what waits for you and what was learned lately; a page for each source, idea,
  concept and question with its connections; Sources, Ideas, Notes and Boards as tables or cards;
  topics from your tags; a graph; boards.
- **Reading, deciding, remembering**: read a source by chapter with its ideas beside it, and highlight;
  see what your notes say for and against a decision; be asked now and then about ideas you chose.
- **Capture**: a small window over any program (Ctrl+Alt+E) for a line in the journal or a source.
- **Writing**: live preview Markdown, source and reading modes, typed properties, `[[link]]` and
  `#tag` completion, also in the boxes where you type messages. Ctrl+K finds anything by name, alias
  or text, or asks Engram.
- **History**: every change to files and settings, by you, the Assistant or a connected agent, is recorded
  outside the folder. Undo one change, several, or everything a request did; restore an earlier
  version; erase a recorded change for good.
- **Health**: broken links, unconnected notes, empty notes, notes without topics.
- **Models**: no model is built in. On Settings, Models you define presets (Claude through the
  Claude Code program, OpenRouter or Ollama) and choose which one each AI task runs on; the presets
  are shared with the owner's other applications. Everything that needs no model works without one.
- **Connected agents**: another app can read the second brain, hand requests to Engram's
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
`engram.exe --quit` closes a running Engram.

## Documentation
[docs/README.md](docs/README.md) maps the specification, architecture, design, plan and history.
