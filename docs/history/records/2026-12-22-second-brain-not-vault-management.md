---
id: 2026-12-22-second-brain-not-vault-management
title: Engram is a second brain, not a manager of vaults
date: 2026-12-22
kind: decision
summary: The owner corrected M5's scope: Engram holds and presents what they know; it is not a tool to manage or explore a folder of files.
tags: [scope, second-brain, navigation]
decided-by: owner
owner-words: "Ngram is a second brain, not a vault exploration." (2026-12-22)
related: [2026-12-22-one-tracked-location, 2026-12-22-references-are-a-quarry, 2026-12-22-knowledge-kinds-and-navigation, 2026-12-22-presentation-led-by-need, 2026-12-22-canvas-tags-and-markdown-in-scope, 2026-12-08-tauri-markdown-vault]
commits: [db34404]
---

# Engram is a second brain, not a manager of vaults

## Context
The M5 plan written earlier this day (SPEC S10 to S14, R28 to R36, AC24 to AC41 at `db34404`) took
Obsidian's shell as its model: a file tree as the main navigation, a screen to create, open and
switch vaults, table views saved as `.base` files, tabs, a quick switcher over files and a templates
folder. Wave 1 of that plan was running when the owner wrote, in the same message as the words
quoted above: "This ngram scope is somewhat incorrect. It should not be a vault management."
("Ngram" is how the dictation writes Engram.)

## Decision
The owner's: Engram is the second brain itself. It is not a manager or an explorer of a vault.

What follows from it is the agent's reading and is recorded on its own, so that it can be changed
without touching this record: how knowledge is organised and navigated
([2026-12-22-knowledge-kinds-and-navigation](2026-12-22-knowledge-kinds-and-navigation.md)), what
replaces table view files
([2026-12-22-collections-replace-view-files](2026-12-22-collections-replace-view-files.md)) and what
leaves the milestone
([2026-12-22-second-brain-scope-after-correction](2026-12-22-second-brain-scope-after-correction.md)).

Still in force, unchanged: presentation led by what each screen is for, the full presentation of
tags and Markdown, and Obsidian's canvas features (the two owner records in `related`). Plain
Markdown files stay the storage (`2026-12-08-tauri-markdown-vault`); that is how the second brain is
kept, not what the product is.

## Alternatives considered
- Keep the Obsidian-like shell and add knowledge pages beside it: not open, the owner rejected the
  vault-management scope in words.

## Evidence
Verified in the code at `db34404`: `src/app/Welcome.tsx` (create, open and recent vaults),
`src/features/notes/Sidebar.tsx` (folder tree as the navigation of Notes), "Switch vault" in
`src/features/settings/SettingsDialog.tsx`, `recent_vaults` and `vault_parent` in `settings.rs`.

## Consequences
SPEC S1, S12, S14, R1, R6, R17, R20, R31, R33, R35 and R36 are refined or withdrawn; S15 and R37 to
R40 are added. `docs/plans/m5-second-brain.md` is rewritten after wave 1. The parts of this day's
agent records that describe the vault-management shell no longer hold; the records that replace
them name them.
