---
updated: 2027-01-02
branch: main
history: [2027-01-02-undo-in-notifications, 2027-01-01-kit-parts-replace-own, 2026-12-29-improved-version-into-main, 2026-12-29-exploratory-improved-version, 2026-12-29-any-source-one-form, 2026-12-29-pasted-chat-answers, 2026-12-29-kinds-and-types-are-the-owners, 2026-12-27-density-text-size-and-zoom, 2026-12-25-saved-answer-in-history, 2026-12-24-library-values, 2026-12-24-shared-look, 2026-12-23-extraction-on-real-chapters, 2026-12-23-m6-second-part-choices, 2026-12-23-m6-first-part-choices, 2026-12-23-knowledge-from-sources-direction, 2026-12-23-four-scenarios-against-the-code, 2026-12-23-what-makes-a-second-brain-useful, 2026-12-22-visual-review-fixes, 2026-12-22-m5-built, 2026-12-22-debug-builds-are-dev-profiles, 2026-12-22-second-brain-not-vault-management, 2026-12-22-one-tracked-location, 2026-12-22-knowledge-kinds-and-navigation]
plan: docs/plans/m8-improved.md
---

# Handoff

Current development state, written so a different person or coding agent can continue without the
previous conversation. Overwrite it at each handoff (git keeps earlier versions). Durable decisions
go to `docs/history/`, not here.

## Goal
Deliver what [SPEC.md](SPEC.md) specifies. M5 (the second brain by kind: one location, pages,
collections, topics, boards, live preview, Home, Find or ask) is built, and the findings of the
independent visual review are fixed. Left: release build, criteria not yet observed.

## The improved version: in `main` without its extraction rules
The owner took the writing guidelines and every feature that does no harm
([record](history/records/2026-12-29-improved-version-into-main.md)). The extraction is
the one of `main` with the guidelines; the rules that lowered the notes are at commit 6012047 on
`feat/improved`. Weak points and what was never seen working:
[exploratory record](history/records/2026-12-29-exploratory-improved-version.md).

Next:
1. Watch how topics grow: almost every idea gets one of its own.
2. What is left of AC74; a notification, the notification area icon, capture over another program,
   "Send to" and a long book in the reading view.

## M6, knowledge from sources: built
Stages 1 to 7 of [plans/m6-knowledge-from-sources.md](plans/m6-knowledge-from-sources.md). AC50 to
AC53 and AC55 to AC57 are ticked; AC54 and AC58 wait for the notes to be opened in Obsidian. Tried
on six book chapters, a conversation and a journal entry:
[history/records/2026-12-23-extraction-on-real-chapters.md](history/records/2026-12-23-extraction-on-real-chapters.md),
which lists what is still weak.

Not observed: a quote marked as not found, in the review; editing steps and evidence in the review;
adding a step on an idea page; a
conversation's stances in the review; accepting an upkeep item by clicking; the connection's new
functions with a real Franziska; reading a note through the Assistant by instruction.

## Any source, one form
Any file becomes formatted text with its pictures; input files are not kept; long sources by chapter;
several files in one review; sources in parallel
([record](history/records/2026-12-29-any-source-one-form.md),
[plan](plans/m7-any-source.md)).

## Kinds and types of source are the owner's
Settings, Kinds (R51): own kinds are extracted, reviewed, filed and shown like ideas
([record](history/records/2026-12-29-kinds-and-types-are-the-owners.md)).

## Constraints
- Requirements in [SPEC.md](SPEC.md); design in [ARCHITECTURE.md](ARCHITECTURE.md); look in
  [DESIGN.md](DESIGN.md). The owner's product words: a second brain, not vault management; one
  tracked location; no grey fills; test together after major changes, without heavy parallel work.
- Never type or read a real provider key ([security.md](security.md)). Walks use the Claude provider.
- The `agent-kit` and `theme-kit` copies are changed only in `C:\Dev\Agentic\Libraries` and copied in.

## State
The look comes from theme-kit since 2026-12-24
([record](history/records/2026-12-24-shared-look.md)), on `main`. One finished branch is not merged into `main`:
`design/look-and-feel` (its style sheets are superseded; its graph motion, review editing and Home
layout are not). The owner decides on it.

Density, font, text size and zoom came with theme-kit 5.2.2 on 2026-12-27
([record](history/records/2026-12-27-density-text-size-and-zoom.md)).

theme-kit 5.17.0; since 5.16.0 (2027-01-02) notifications and Undo are the kit's, and more actions offer Undo
([record](history/records/2027-01-02-undo-in-notifications.md)). Since 2027-01-01 window buttons, notices, search fields, keys, dots and one-line text are the kit's
([record](history/records/2027-01-01-kit-parts-replace-own.md)).

## Next steps
1. Decide what of `design/look-and-feel` to take over, and rebase `feat/writing-style`.
2. Archive the M5 plan.
3. Walk what is listed under "Not observed" and tick AC32, AC33, AC35, AC36, AC46 to AC49 only then.
   AC38 also needs the focus mark checked on every control.
4. M4 leftovers: a `connect_` test that reaches `review_ready` (AC21); start a closed release Engram
   from Franziska. M2 stays paused.
5. AC39 (open the sample folder in Obsidian) is the owner's check.

The second evidence pack (`engram-evidence-2`, with `index.md`) is in the session scratchpad, not in
Git; a cleanup can remove it.

## Not observed
- The look changed by a real Franziska or by the Assistant (covered by tests only); the release build
  with the look taken over from the owner's settings.
- AC32: ticking a task by pointer and Space, the cursor kept across Ctrl+E, a web image's button,
  Escape on a link preview, creating a note from a missing link.
- AC33: adding number, date and checkbox properties of each type by keyboard, removing a property,
  changing a tag pill, a colour group after a restart and its undo.
- AC35: connect, label and style lines, group, resize, align, distribute, arrange, snapping, zoom to
  selection, text card to note, narrowing a note card, reopen and validate.
- AC36: peek from a link's menu, typed text kept in the peek across rename and undo, panel toggles by
  keyboard.
- AC46: "Show in folder" was not clicked; the folder picker was answered by the walk script, not used;
  the move was watched with filler files on one drive.
- AC47 to AC49: the follow-up and question-answer fields of a request, filter by topic, reorder,
  resize and wrap of columns, date and checkbox cells.
- Review follow-ups: loading skeletons; error states other than a damaged board and broken
  properties; "Ideas that share it" with ideas (no sample idea names a concept); Undo revealed on an
  older History row; more than one "Reading section" step.
- The release build; OpenRouter and Ollama; a real key in Credential Manager.

## Open risks
None is accepted by the owner. Security and data risks: [security.md](security.md). Product and
quality risks of M5 (details in the plan, "Open questions and risks"):
- The kinds, the rail, Home's sections, collections and the word "second brain" are the agent's
  reading of the owner's words.
- Connections depend on the shape of a list line; a reworded line silently becomes a plain link.
- Notes brought in from elsewhere lose their folder tree in the interface.
- Live preview, the compact input and reading mode are two renderers that can drift; IME input is
  not tested.
- Board links (`[[X.canvas]]`) are resolved by the UI only, so the index, Health and Franziska may
  treat them as unresolved.
- Ctrl+A: bars, headings and buttons are no longer selectable and a board takes the key for its
  cards; elsewhere with no field focused it still selects the page's text, as in a web page.
- An ingested source note repeats its title as its first heading under the page title.
- Collection arrangements and recent items live in webview storage, outside History.
- Folder renames rewrite no links (reachable only by the Assistant and Franziska).
- Franziska Studio may still expect the word "vault" or the vault parent setting; not changed here.

## Relevant files and records
[PLAN.md](PLAN.md), [plans/m5-second-brain.md](plans/m5-second-brain.md),
[history/INDEX.md](history/INDEX.md), shared library contract
`C:\Dev\Agentic\Libraries\agent-kit\docs\INTERFACES.md`.

## Run and verify
Commands: [../AGENTS.md](../AGENTS.md). Walk steps: "Runtime and UI verification" in
[DEVELOPMENT.md](DEVELOPMENT.md).
Last verification of `main`, 2026-12-27: `pnpm verify` exit 0 (267 UI tests; 216 Rust tests; 2 benchmarks and 1
live model test ignored). Ticks AC24 to AC31, AC37 and AC42 to AC45 rest on
their named checks passing, without a clause-by-clause audit of the tests. Benchmarks
(`cargo test bench_ -- --ignored --nocapture`): 2,000 notes indexed in 1.34 s, search 4.5 ms, a
collection of 1,900 rows 19.6 ms. Typing in a 3,000-line note: median 10.6 ms from keystroke to
frame, 95th percentile 12.5 ms (dev build).

## Gotchas
- A dev executable started by Franziska with `--background` shows an empty window unless `pnpm dev`
  (port 1430) runs.
- Editing Rust while `pnpm app:dev` runs restarts the app; a walk script loses its connection.
- WebView2 returns a promise from `scrollIntoView`; never return it from a `useEffect` callback.
- `tsc` and eslint do not catch a command name that differs between `src/core/api/` and
  `src-tauri/src/commands/`; only a runtime walk does.
