---
id: 2026-12-22-track-and-undo
title: Every change is recorded outside the vault and can be undone
date: 2026-12-22
kind: decision
summary: A journal in the app config folder records each change to notes and settings with before and after; undo by change, selection or request.
tags: [history, undo]
decided-by: owner
owner-words: "changes in memory and state for the user should also be tracked. So state as in document is also part of the state. And undo should be easily possible as well." (2026-12-22)
related: [2026-12-22-assistant-does-the-work, 2026-12-08-in-memory-index]
---

# Every change is recorded outside the vault and can be undone

## Context
An agent that edits notes without a review needs a way back. The vault must hold no Engram file
(R2), and the earlier decision persisted nothing derived.

## Decision
The agent chose how: the shared `agent-kit` journal (SQLite) per vault in the app config folder,
full before and after text per change, a line merge that keeps later edits, dependants undone with
what they depend on, and erase for good.

## Alternatives considered
- Git inside the vault: rejected, it adds files to the vault and per-idea undo is awkward.
- `.trash` plus editor undo only: does not cover edits by the AI or by Franziska.

## Evidence
Reported: the library's interface document, section 3.

## Consequences
SPEC R23. Undo of a change made in Obsidian is not possible: only changes made through Engram are
recorded, with the content found on disk as "before".
