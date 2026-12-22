---
id: 2026-12-22-collections-replace-view-files
title: Built-in collections per kind replace table views saved as Bases files
date: 2026-12-22
kind: decision
summary: Sources, Ideas, Notes, Boards and each topic are shown as a table or cards with sort, filter and group; no `.base` file or other saved-view format remains.
tags: [scope, views, collections, second-brain]
decided-by: agent
supersedes: [2026-12-22-table-views-in-scope]
related: [2026-12-22-canvas-and-views-as-obsidian-files, 2026-12-22-references-are-a-quarry, 2026-12-22-second-brain-not-vault-management, 2026-12-22-knowledge-kinds-and-navigation]
commits: [db34404]
---

# Built-in collections per kind replace table views saved as Bases files

## Context
Table views over notes, saved as `.base` files, were the agent's choice
(`2026-12-22-table-views-in-scope`), never the owner's. The owner then said the references are to
be used "for like design ideas and like what actually useful things to implement under the vision"
and that Engram is not vault management. A generic saved query stored as a file, created from a
folder and listed in a file tree, is a tool for managing files.

## Decision
The agent chose, revisiting its own earlier decision for that reason:
- What is useful under the vision is kept: seeing all items of a kind, or everything under a topic,
  as a **table or cards**, with sort, filter and one grouping, typed properties as columns, a
  property changed in a cell, and an item opened in the side peek.
- These **collections are built in**, one per kind (Sources, Ideas, Notes, Boards) and one per
  topic. The query is a structured value (kind, topic, conditions, sorts, grouping, columns), not
  an expression language.
- **No saved-view file format remains**: no `.base` file is read, written, listed or validated.
  How a collection was last arranged (layout, sort, grouping, columns, widths) is kept as a view
  preference in the webview's `localStorage`, like the panel switches. Reason: the kinds are few
  and fixed, so there is nothing to save that a name would have to distinguish; an arrangement is
  not knowledge and does not belong in the tracked second brain; and there is no reader for such a
  file once Engram does not list it.
- A `.base` file that already lies in the folder is left alone and not shown.

This replaces the table-view part of
[2026-12-22-canvas-and-views-as-obsidian-files](2026-12-22-canvas-and-views-as-obsidian-files.md)
(`.base` files, the Bases subset, own-save echo for views). Its other parts stand: canvases as JSON
Canvas files, flat frontmatter with inferred types, property edits as line surgery, one recorded
write path.

## Alternatives considered
- Keep `.base` files beside the built-in collections: rejected, two ways to do one thing, and the
  file one needs the file tree it was made for.
- Saved, named collections in the settings file, recorded in History: rejected for now, nobody
  asked to name one; it can be added without a format in the folder.
- No collections at all, only lists: rejected, comparing sources or ideas by date, importance or
  topic is what makes the typed properties worth keeping.

## Evidence
Verified: no code for `.base` evaluation exists at `db34404`; the first plan's V1 to V3 had not
started. In progress: task M1 registers stubs for four view commands and admits `.base` as an item
kind; both are taken out again by the coordinator's task K1.

## Consequences
SPEC R31, AC28 and AC34 are withdrawn; R40, AC44 and AC48 replace them; R2, R3, R16, R23, R35, N3
and N6 lose their view parts. Plan tasks V1 to V3 are dropped; X2, CL1 and CL2 are new. Open risk,
not accepted by the owner: an arrangement is lost with the webview's storage, and a second window
size or profile does not share it.
