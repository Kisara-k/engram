---
id: 2026-12-22-one-engine-one-write-path
title: One engine below the commands and one recorded write path
date: 2026-12-22
kind: decision
summary: All operations are methods of one engine that the UI commands, the Assistant and the connection call; every write is recorded before it is written.
tags: [architecture, engine, history]
decided-by: agent
related: [2026-12-22-assistant-does-the-work, 2026-12-22-track-and-undo]
commits: [0080cc2, e4f422f]
---

# One engine below the commands and one recorded write path

## Context
Command logic lived inside the `#[tauri::command]` functions with private state, so only the UI
could call it. Ingestion and the folder commands wrote through the vault directly, and the watcher
dropped events for the app's own writes, so a write not made by the open editor did not refresh the
UI. The Assistant and the connection for Franziska needed the same operations as the UI, and undo
needed every write to pass one place.

This record was written after the fact, on 2026-12-22, from the code, the commit messages and the
report of the live walk. The alternatives below are those the writer can name; except where a
source is given, they are not a record of what was weighed when the choice was made.

## Decision
The agent chose: an `engine` module that holds the open vault, the settings, the model seam, the
change log and the queue, with every operation as a plain method and no knowledge of Tauri. The
Tauri commands, the Assistant's tools and the functions for Franziska are thin callers of it. Every
write takes a `ChangeCtx` (request, origin, label, what it depends on) and is recorded through the
`ChangeLog` trait before it is written, and retracted if the write fails. The engine tells listeners
what it wrote. Reason: one place for behaviour, so a request from Franziska is carried out exactly as
one typed in, and nothing can write without a record.

## Alternatives considered
- The connection calling the Tauri commands: rejected in the M4 plan (Settled decisions), it would
  keep the logic in the UI layer.
- Recording changes by watching the files: rejected, a watcher does not know who asked or for which
  request, and sees the text only after the write.

## Evidence
Verified in the code at `3e6674f`: `src-tauri/src/engine/mod.rs`, `changes.rs`, `commands/`,
`link/functions.rs`, `ai/assistant.rs`. Reported: `pnpm verify` passed after the change (commit
message of `0080cc2`).

## Consequences
ARCHITECTURE D8. A new operation is added to the engine first and then to whichever callers need
it. `src/core/api.ts` mirrors `src-tauri/src/commands/*.rs`, no longer one `commands.rs`.
