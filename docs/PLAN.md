---
status: active
updated: 2026-12-29
---

# Plan

The current implementation plan: milestones and the tasks of the current milestone. Requirements are
in [SPEC.md](SPEC.md) and design in [ARCHITECTURE.md](ARCHITECTURE.md). Detailed plans for a milestone
go in [plans/](plans/README.md); finished ones move to `plans/archive/`. Completed work is recorded in
[HANDOFF.md](HANDOFF.md) and `history/`, not kept here.

## Milestones
| Id | Goal | Covers | Status | Detailed plan |
|---|---|---|---|---|
| M1 | First usable version: vault, notes, connections, graph, ingest, ask, health, settings | R1-R20, AC1-AC15 | done | none |
| M2 | Proven on the owner's real material: live-model quality, real EPUB and PDF files, first fixes from use | R9-R13, AC13, AC15 | paused for M4 | none (tasks below) |
| M4 | Instructions, undo and Franziska: Assistant, add a source by instruction with ranked review, change history, model presets, the connection for Franziska | R18, R21-R27, AC16-AC23 | active (built and walked; AC21 open) | [plans/m4-assistant.md](plans/m4-assistant.md) |
| M5 | The second brain: one location, kinds with a page each, navigation by knowledge (Home, Sources, Ideas, Topics, Notes, Boards), built-in collections, the board (`.canvas`), one note surface with live preview and the full Markdown set (also where messages are typed), typed properties, topics, the presentation system, Assistant and Franziska reach | R28-R30, R32-R35, R37-R41, refined R1-R8, R16, R17, R20, R23, N3, N6; AC24-AC27, AC29-AC33, AC35-AC39, AC42-AC49 (R31, R36, AC28, AC34, AC40, AC41 withdrawn) | active (built; review and release build open) | [plans/m5-second-brain.md](plans/m5-second-brain.md) |
| M3 | Better recall: embeddings for related notes and Ask retrieval, if M2 shows lexical matching misses | R7, R13 | planned | none |
| M6 | Knowledge from sources: a library of raw sources, ideas that point to their passage, a known idea gaining a source, topics reused, action steps as items, reading by kind of source, briefings | S16-S19, R42-R50, AC50-AC58 | active: built and tried on book chapters; release build, unobserved criteria and the owner's judgement left | [plans/m6-knowledge-from-sources.md](plans/m6-knowledge-from-sources.md) |
| M7 | The owner's own kinds of notes and types of source | R51, AC59 | done | none |
| M8 | An improved version on a branch of its own: talking with Engram, extraction, review, Home, reading, finding, connections, changing many, capture, deciding, remembering, briefings | R53-R60 and the refinements dated 2026-12-29, AC61-AC74 | built on `feat/improved`, not merged; waiting for the owner's comparison | [plans/m8-improved.md](plans/m8-improved.md) |

Status: `planned`, `active`, `done`. Each milestone leaves the repository working and demonstrable.

## Milestone M4: built, one criterion open
All tasks (E0 to E6) are done and the live walk with Franziska passed on 2026-12-22; AC16 to AC20,
AC22 and AC23 are ticked. What remains, in [plans/m4-assistant.md](plans/m4-assistant.md): a test
that follows a request to `review_ready` over the connection (AC21), the start of a closed Engram
with the release executable (AC23 was seen with the dev executable), and the open risks listed in
[security.md](security.md), none accepted by the owner. The plan is archived when AC21 is ticked.

## Current milestone: M5
Beside M4. Replanned on 2026-12-22 after the owner's correction: Engram is a second brain with one
tracked location, not a manager of vaults (history records of that day). Tasks, owned paths and
shared-file rules are in [plans/m5-second-brain.md](plans/m5-second-brain.md); in short:

| Wave | Tasks | State |
|---|---|---|
| 0 to 3, shell, 4 build tasks | K0 to C3, G1, S2, I1, A1, A2, P1 to P4 | merged |
| Walk and review | Q1, Q2 | walked in part, evidence pack captured; independent review not run |
| Close | Q3 | documents updated; release build, shortcut and plan archive open |

Dropped: D1 (daily note by date, templates folder), V1 to V3 (table views as `.base` files), S3
(tabs). M2's T5 (narrow-window pass) is absorbed by M5's walks at 860x560; T4 (keyboard walk, AC15)
stays with the owner.

## Paused milestone: M2
`needs` lists task ids that must finish first. Mark independent tasks `[P]`; they need `owns` (paths
only that task may edit) and a frozen shared interface. Tick a task only after its check has passed.
- [ ] T1 Live-model ingest of a real chapter - needs: owner sets a provider in Settings; done when: AC13 observed (progress, proposals, notes written, links resolve); verify: runtime walk in the release build
- [ ] T2 [P] Real EPUB and PDF sources - needs: -; owns: `src-tauri/src/ai/readers.rs`; done when: three real books of each format give sensible sections, or the failure is reported clearly; verify: Ingest preview plus new `reader_` fixtures for any fix
- [ ] T3 Tune the extraction prompt from T1's results - needs: T1; done when: the owner accepts most proposed ideas without editing; verify: owner review of two ingests
- [ ] T4 [P] Keyboard walk - needs: -; owns: `src/`; done when: AC15 checked by the owner; verify: human
- [ ] T5 [P] Narrow-window pass - needs: -; owns: `src/design/app.css`; done when: no clipping or overlap at 860x560; verify: screenshots at the minimum window size

## Checkpoints
- C1 after T1 and T2: ingestion works on real material. Commit and refresh [HANDOFF.md](HANDOFF.md).
- C2 after T3 to T5: tick AC13 and AC15 in the specification, archive the handoff, start M3 only if
  its trigger (recorded in the AI decision record) has occurred.

## Parallel work and ownership
Sequential. T2, T4 and T5 touch disjoint paths and could run in parallel, but each is small.

## Open questions
- M5: the list in its plan. Foremost: the kinds, the rail and Home are the agent's reading of the
  owner's correction and are not confirmed; so are collections, the word "second brain" and how the
  location is moved.
- Which provider and model the owner will use for ingestion; chunk size (20,000 characters per call)
  may need to change for small local models.
