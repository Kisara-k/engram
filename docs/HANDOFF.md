---
updated: 2026-12-08
branch: main
history: [2026-12-08-tauri-markdown-vault, 2026-12-08-in-memory-index, 2026-12-08-ai-proposals-one-provider]
plan: docs/PLAN.md
---

# Handoff

Current development state, written so a different person or coding agent can continue without the
previous conversation. Overwrite it at each handoff (git keeps earlier versions). Durable decisions
go to `docs/history/`, not here.

## Goal
Deliver what [SPEC.md](SPEC.md) specifies. Milestone M1 (first usable version) is built; M2 proves it
on the owner's real books and a live model.

## Constraints
- Requirements and criteria are in [SPEC.md](SPEC.md); design in [ARCHITECTURE.md](ARCHITECTURE.md).
- Never type or read a real provider key ([security.md](security.md)). Test vaults go in a temporary
  folder, never under `C:\Knowledge`.

## State
- [verified] `pnpm verify` passes: type-check, eslint, prettier, 9 vitest tests, cargo fmt, clippy
  with `-D warnings`, 36 Rust tests.
- [verified] Benchmark (`cargo test --release bench_index -- --ignored --nocapture`): 2,000 notes
  indexed in 1.12 s, search 2.2 ms, connections 20 ms, graph 2.9 ms. Meets N3.
- [verified] Runtime walk of the dev build on a temporary vault: create vault, notes list, reading and
  editing views, connections panel, graph, health, quick find, settings with connection test, ingest
  (paste, sections, review, apply, source note with links) and Ask (streamed answer, sources, save
  as note), an externally written file appearing with its backlink, rename rewriting links, stale
  save refused as a conflict, path escape refused, delete to `.trash`.
- [verified with a stand-in model only] The AI screens were driven against a local server returning
  canned answers. Extraction and answer quality with a real model is unknown.
- [unverified] PDF reading on real files (EPUB is covered by a synthetic test only). Drag and drop of
  a file onto Ingest. The minimum window size (860x560). The keyboard walk (AC15). Opening the
  vault in Obsidian.

## Done since last handoff
- Project created; back end, UI and documents written; first commit.

## In progress
- Nothing.

## Working tree
- Branch `main`, clean after the first commit.

## Next steps
1. Owner: set a model provider in Settings, ingest a real chapter, and report what the proposals are
   like (PLAN T1, T3).
2. Try real EPUB and PDF books in Ingest preview (PLAN T2).
3. Keyboard and narrow-window passes (PLAN T4, T5).

## Blockers and open questions
- None blocking. Which provider and model the owner will use is open.

## Relevant files and records
- Plan: [PLAN.md](PLAN.md). Specification: [SPEC.md](SPEC.md). Architecture: [ARCHITECTURE.md](ARCHITECTURE.md). Design: [DESIGN.md](DESIGN.md). History: [history/INDEX.md](history/INDEX.md).

## Run and verify
Commands are listed under Commands in [../AGENTS.md](../AGENTS.md); they are not repeated here.
Runtime walk steps: "This project" in [DEVELOPMENT.md](DEVELOPMENT.md).
Last verification run: 2026-12-08, `pnpm verify` passed.

## Gotchas
- WebView2 returns a promise from `scrollIntoView`; returning it from a `useEffect` callback crashes
  the view on unmount ("destroy is not a function").
- `tsc` and eslint do not catch a command name or argument that differs between `src/core/api.ts`
  and `commands.rs`; only a runtime walk does.
- Port 8765 is in use on the owner's machine; pick another for a stand-in model server.
