---
updated: 2026-12-22
branch: main
history: [2026-12-22-m4-finished, 2026-12-22-assistant-does-the-work, 2026-12-22-models-are-settings, 2026-12-22-track-and-undo, 2026-12-22-one-engine-one-write-path]
plan: docs/plans/m5-second-brain.md
---

# Handoff

Current development state, written so a different person or coding agent can continue without the
previous conversation. Overwrite it at each handoff (git keeps earlier versions). Durable decisions
go to `docs/history/`, not here.

## Goal
Deliver what [SPEC.md](SPEC.md) specifies. Milestone M4 (the Assistant, tracked changes with undo,
model presets, the review for added sources, the connection for Franziska) is built and walked.
Milestone M5 (the second brain's architecture and presentation) is starting:
[plans/m5-second-brain.md](plans/m5-second-brain.md).

## Constraints
- Requirements and criteria are in [SPEC.md](SPEC.md); design in [ARCHITECTURE.md](ARCHITECTURE.md).
- Never type or read a real provider key ([security.md](security.md)). Runtime walks use the Claude
  provider, which needs none. Test vaults go in a temporary folder, never under `C:\Knowledge`.
- The `agent-kit` copies (`src-tauri/crates/agent-kit`, `src/agent-kit/models`, version 0.1.3) are
  changed only in `C:\Dev\Agentic\Libraries\agent-kit` and copied in.

## State
State of the code at `3e6674f`; the documents were brought up to date afterwards without code changes.
- [reported] `pnpm verify` exit 0 after the last code change: 33 UI tests, 92 Rust tests, 1 ignored
  (the benchmark). `pnpm app:build` succeeded. Both were run by the coordinator of the M4 walk on
  2026-12-22 and not again for this handoff.
- [reported] Live walk on 2026-12-22 with dev builds of Engram and Franziska Studio and Claude
  `haiku` through Claude Code: eight steps, all passed after seven fixes. Details and observations:
  the E6 entry in [plans/m4-assistant.md](plans/m4-assistant.md).
- [verified by reading the code] The tests named as evidence for AC16 to AC21 in SPEC exist and
  assert what the ticks say.
- [open] AC21: no test follows a request to `review_ready` through the connection's client.
- [not tested] OpenRouter and Ollama. A real key in Credential Manager. Starting a closed Engram
  from Franziska with the release executable (seen with the dev executable only). A file path given
  to Franziska instead of pasted text. Grouped link rows in History with more than two links. The
  release executable was built and not started.
- [unverified, from M1 and M2] PDF reading on real files; the keyboard walk (AC15); AC12 at
  1280x800; AC13 with a real chapter in the release build; opening the vault in Obsidian.

## Done since last handoff
- M4, tasks E0 to E6: one engine below all callers with one recorded write path; model presets from
  the shared library; the change history with undo, earlier versions and erase; saved requests run
  by the Assistant; adding a source by instruction with a saved, ranked review; the connection for
  Franziska; the live walk and its fixes. The old ingestion (`ai/ingest.rs`, `engine/ingest.rs`) and
  the Ask view are gone.
- Documents: ARCHITECTURE, security, SPEC ticks, the M4 plan, DEVELOPMENT, README and six history
  records.
- M5 is planned ([plans/m5-second-brain.md](plans/m5-second-brain.md), SPEC R28 to R36, AC24 to AC41).

## In progress
- Nothing of M4. M5 was replanned on 2026-12-22 after the owner's correction (a second brain with
  one tracked location, not a vault manager; history records of that day): SPEC R1, R37 to R41 and
  AC42 to AC49, DESIGN.md "Information architecture" and "Pages", and the plan's waves 2 to 4 are
  new. Wave 1 of the first plan keeps running; the plan's table "What the running work becomes"
  says what each task is now. `AGENTS.md`, `README.md` and `ARCHITECTURE.md` still describe a vault
  manager until the plan's task Q3.

## Working tree
- Branch `main`. Confirm with `git status` before starting.

## Next steps
1. M5: follow [plans/m5-second-brain.md](plans/m5-second-brain.md).
2. M4 leftovers ([plans/m4-assistant.md](plans/m4-assistant.md), "What remains"): a `connect_` test
   that reaches `review_ready` (then tick AC21 and archive the plan); start a closed release Engram
   from Franziska.
3. Owner: the open risks in [security.md](security.md) are neither accepted nor closed.
4. M2 stays paused (real chapters, real EPUB and PDF files, the keyboard walk).

## Blockers and open questions
- None blocking.
- SPEC R11 says concept notes are created when missing; since `88105a1` a new concept gets a note
  only when two saved ideas share it (record `2026-12-22-concept-note-needs-two-ideas`). The
  requirement has not been changed with the owner.
- `AGENTS.md` still names `src-tauri/src/commands.rs`; the commands are now `src-tauri/src/commands/*.rs`.

## Relevant files and records
- Plans: [PLAN.md](PLAN.md), [plans/m5-second-brain.md](plans/m5-second-brain.md),
  [plans/m4-assistant.md](plans/m4-assistant.md). Specification: [SPEC.md](SPEC.md). Architecture:
  [ARCHITECTURE.md](ARCHITECTURE.md). Security: [security.md](security.md). Design:
  [DESIGN.md](DESIGN.md). History: [history/INDEX.md](history/INDEX.md).
- Shared library contract: `C:\Dev\Agentic\Libraries\agent-kit\docs\INTERFACES.md`.

## Run and verify
Commands are listed under Commands in [../AGENTS.md](../AGENTS.md); they are not repeated here.
Scoped Rust checks follow the criteria: `cargo test --manifest-path src-tauri/Cargo.toml <prefix>`
with `models_`, `assistant_`, `requests_`, `source_`, `history_` or `connect_`.
Runtime walk steps, the dev profile's folders and the walk with Franziska: "This project" in
[DEVELOPMENT.md](DEVELOPMENT.md).
Last verification run: 2026-12-22, `pnpm verify` exit 0 and `pnpm app:build` succeeded (reported).

## Gotchas
- A dev executable started by Franziska with `--background` shows an empty window unless `pnpm dev`
  (Vite on port 1430) is running; everything except the window works without it.
- The dev profile registers as `engram.dev` and keeps its shared files in `%APPDATA%\Agentic.dev`,
  but provider keys are shared with the release profile.
- Closing the window quits the app. The registration file stays (with pid, port and token cleared)
  so Franziska can start it again; switching "Franziska can use Engram" off deletes the file.
- WebView2 returns a promise from `scrollIntoView`; returning it from a `useEffect` callback crashes
  the view on unmount ("destroy is not a function").
- `tsc` and eslint do not catch a command name or argument that differs between `src/core/api.ts`
  and `src-tauri/src/commands/*.rs`; only a runtime walk does.
