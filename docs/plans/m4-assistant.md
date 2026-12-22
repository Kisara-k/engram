---
status: active
milestone: M4
updated: 2026-12-22
---

# M4: instructions, undo and Franziska

Covers R18, R21-R27 and AC16-AC23 of [../SPEC.md](../SPEC.md). Cross-application design:
`C:\Dev\Agentic\Reports\agent-backbone.md`. Shared code: the `agent-kit` library
(`C:\Dev\Agentic\Libraries\agent-kit`, contract in its `docs/INTERFACES.md`).

## Context
- Command logic lives inside `#[tauri::command]` functions in `commands.rs` with private state, so
  nothing but the UI can call it (verified in code, 2026-12-22).
- There is no single write path: `ingest::apply` and folder commands call `ws.vault` directly, and
  the watcher drops events for the app's own writes, so a write not made by the open editor does
  not refresh the UI.
- `Settings::save` is not atomic and `load` falls back to defaults on a parse error.
- Ingest already proposes, reviews and applies; jobs live in memory and are lost on exit.
- History: [2026-12-08-ai-proposals-one-provider](../history/records/2026-12-08-ai-proposals-one-provider.md)
  is superseded in part by the three records of 2026-12-22.

## Settled decisions
- One engine below the commands: `engine` owns the open vault, settings, journal, models and
  requests. Tauri commands, the Assistant's tools and Franziska's functions all call it. Rejected:
  letting the connection call Tauri commands, which would keep logic in the UI layer.
- Every write goes through `notes::Workspace` with a `ChangeCtx` (request, origin, label,
  depends_on) and is recorded before it is written. The journal is `agent-kit` history, in the app
  config folder per vault (`vaults/<id>/history.db`), never in the vault (R2).
- Requests, questions and reviews are saved in `vaults/<id>/state.db`.
- The model boundary is `agent-kit` models; `ai::provider` is removed. Tests inject a scripted model
  behind one small trait in `ai::model` that wraps `Models::answer` and `Models::run`.
- Tasks registered: `engram.assistant` (Standard; tools), `engram.add_source` (Standard; fixed form).
  Ask and connection suggestions use `engram.assistant`.
- Destructive guard in the engine, not the prompt: erase for good, or more than five notes deleted
  or overwritten in one request when the user's words did not name them, waits for approval.

## Design
| Component | Responsibility | Location |
|---|---|---|
| `engine` | State and every operation; emits `vault-changed`, `settings-changed`, `requests-changed`, `history-changed` | `src-tauri/src/engine/` |
| `changes` | `ChangeCtx`, the journal adapter and the `Applier` for notes and settings | `src-tauri/src/changes.rs` |
| `requests` | Saved queue, one at a time, states, questions, follow-ups, resume | `src-tauri/src/requests/` |
| `ai::model` | The seam to `agent-kit` models; scripted model for tests | `src-tauri/src/ai/model.rs` |
| `ai::assistant` | Prompt, tools over `engine`, the run loop for one request | `src-tauri/src/ai/assistant.rs` |
| `ai::source` | Add a source: read, extract by instruction, compare, judge, saved review, apply | `src-tauri/src/ai/source.rs` (from `ingest.rs`) |
| `link` | The nine functions for Franziska over `engine`; registration; `--background` | `src-tauri/src/link.rs` |
| `commands` | Thin Tauri commands, one file per area | `src-tauri/src/commands/*.rs` |
| UI | Instruction box and requests, review, history, Models page | `src/features/{assistant,review,history,models}` ; `src/core/api/*.ts` |

Dependencies: `commands`, `link`, `ai::assistant` -> `engine` -> `requests`, `changes`, `ai::model`,
`notes` -> `index` -> `vault`, `markdown`. Only `commands`, `lib.rs` and the event callback touch Tauri.

## Tasks
- [ ] E0 Engine and one write path - needs: -; owns: `src-tauri/src/**` except `ai/ingest.rs` prompts, `src/core/api*`; done when: commands are thin, every write carries a `ChangeCtx` into a `ChangeLog` trait (no-op until E2), app writes emit events, settings save atomically and a broken file is an error, `--background` starts hidden, `pnpm verify` passes with unchanged behaviour; verify: `pnpm verify`
- [ ] E1 [P] Models - needs: E0, agent-kit 0.1.0; owns: `src-tauri/src/ai/model.rs`, `src-tauri/src/commands/models.rs`, `src/features/models/**`, `src/features/settings/**`; done when: AC16; verify: `cargo test models_`, `pnpm verify`
- [ ] E2 [P] History - needs: E0, agent-kit 0.1.0; owns: `src-tauri/src/changes.rs`, `src-tauri/src/commands/history.rs`, `src/features/history/**`; done when: the undo parts of AC19 on plain edits, renames and settings; verify: `cargo test history_`, `pnpm verify`
- [ ] E3 Requests and Assistant - needs: E1, E2; owns: `src-tauri/src/requests/**`, `src-tauri/src/ai/assistant.rs`, `src-tauri/src/commands/requests.rs`, `src/features/assistant/**`; done when: AC17, AC20; verify: `cargo test assistant_ requests_`, `pnpm verify`
- [ ] E4 [P] Add a source by instruction - needs: E3; owns: `src-tauri/src/ai/source.rs`, `src-tauri/src/commands/source.rs`, `src/features/review/**`, `src/features/ingest/**`; done when: AC18 and the rest of AC19; verify: `cargo test source_ history_`, `pnpm verify`
- [ ] E5 [P] Connection for Franziska - needs: E3; owns: `src-tauri/src/link.rs`; done when: AC21; verify: `cargo test connect_`, `pnpm verify`
- [ ] E6 Live walk and release build - needs: E4, E5; done when: AC22 observed; AC23 with Franziska; verify: runtime walk, `pnpm app:build`

## Parallelism and ownership
E0 runs alone while the library is built. E1 with E2, then E3 alone, then E4 with E5. Shared files
(`lib.rs`, `Cargo.toml`, `package.json`, lockfiles, `src/app/**`, `docs/**`) belong to the
coordinator; a worker reports what it needs there. Dispatches are recorded below.

## Verification
AC16-AC21 by the named `cargo test` filters with a scripted model; AC22 and AC23 by runtime walks
with a live model on the Claude provider (subscription). OpenRouter and Ollama are covered by the
library's tests against stand-in servers only: no key is available to agents and Ollama is not
installed.

## Open questions and risks
- Open risk, not accepted by the owner (told 2026-12-22 in general terms: "a malicious email could
  occasionally cause a wrong edit"): a source text with hidden instructions can cause a wrong edit
  without a question; it shows in the history and can be undone.
- Open risk, not yet told to the owner: any program running as this Windows user can read the
  connection token from the registration file.

## Dispatches
- Dispatch 1 (2026-12-22): E0, base `a98a6db`, branch `worktree-agent-a8fc45348d6566612`, merged
  fast-forward as `0080cc2`; `pnpm verify` passed on main. `agent-kit` 0.1.0 copied in afterwards.
- [ARCHITECTURE.md](../ARCHITECTURE.md) is brought up to date in one pass at E6; until then the
  Design section above is the current design.
- Dispatch 2 (2026-12-22): base `bc59891`. E2 `worktree-agent-a56086df72ea2f836` merged fast-forward
  (`b78b811`); E1 `worktree-agent-a280c6a7869bceba6` merged with a merge commit. Afterwards the
  coordinator took `agent-kit` 0.1.1 (folder renames carry note history; a form with words around
  it is accepted), made an added source one request, and fixed one lint from the combination.
  `pnpm verify` passed on main (60 Rust tests, 23 UI tests). E1's live walk ran on Claude; E2's
  History walk is run with E3's.
- Dispatch 3 (2026-12-22): E3, base `25a98b6`, branch `worktree-agent-aca42244b9f00236d`, merged
  fast-forward as `1724a71`; `agent-kit` 0.1.3 taken afterwards; `pnpm verify` passed on main (79
  Rust tests, 27 UI tests). Live walk on Claude passed, including the History walk left from E2.
  The queue is in `<config>/requests.db`, not `vaults/<id>/state.db` as first planned.
- Open risks from E3, not accepted by the owner: erasing a change for good leaves copies of note
  text in saved request transcripts; up to five notes the user did not name can be deleted one at
  a time before the question appears; one approval for rewriting covers later rewrites in the same
  request; a request that changes notes and settings shows as two history entries.
