---
id: 2026-12-22-second-brain-scope-after-correction
title: What the second-brain milestone keeps, drops and leaves for later after the owner's correction
date: 2026-12-22
kind: decision
summary: M5 keeps Markdown, topics, typed properties, connections, the board, collections and the peek; drops vault screens, file tree, tabs, templates and view files.
tags: [scope, second-brain, canvas, views]
decided-by: agent
supersedes: [2026-12-22-second-brain-milestone-scope]
related: [2026-12-22-references-are-a-quarry, 2026-12-22-second-brain-not-vault-management, 2026-12-22-collections-replace-view-files, 2026-12-22-knowledge-kinds-and-navigation, 2026-12-22-canvas-tags-and-markdown-in-scope]
commits: [db34404]
---

# What the second-brain milestone keeps, drops and leaves for later after the owner's correction

## Context
`2026-12-22-second-brain-milestone-scope` listed what M5 deferred and brought tabs, a templates
folder and steps between daily notes into the milestone as the agent's additions. The owner then
set the test for anything taken from the reference apps
([2026-12-22-references-are-a-quarry](2026-12-22-references-are-a-quarry.md)).

## Decision
The agent applied that test. Each line says what the feature gives the second brain.

Kept:
- Full Markdown presentation, live preview with a source toggle, callouts, math, code, embeds and
  images: reading and writing knowledge well (the owner asked).
- Tags as nested topics with counts, rename and merge: the owner's way to gather knowledge (the
  owner asked for tags to be presented properly; rename and merge are the agent's).
- Backlinks and connections with context, relation and strength; hover preview: following
  knowledge from one item to the next.
- Typed properties, shown quietly where they mean something (a source's author, an idea's
  importance and source) and changed in place: what collections sort and filter by.
- The canvas as a thinking board over ideas and sources, with Obsidian's canvas feature set and the
  open JSON Canvas format (the owner asked).
- Collections per kind and per topic
  ([2026-12-22-collections-replace-view-files](2026-12-22-collections-replace-view-files.md)).
- The side peek: looking at an item without losing the place in a collection or on a board.
- The graph, filtered by topic and kind, with connection strength.
- The journal as the place to jot something down.

Dropped from the milestone and from the product as planned:
- The create, open and recent vault screen and switching vaults.
- The file tree as navigation; the Files and Tags switch of the old pane.
- Tabs (SPEC R36, AC40).
- The quick switcher as a file opener; "Find or ask" over knowledge takes its key.
- The `Templates` folder and steps to the previous and next daily note (the 2026-12-22 addition to
  SPEC R17, AC41, task D1).
- Table views as `.base` files and everything about the Bases format.
- Creating, renaming and moving folders from the interface (the engine keeps the operations for
  the Assistant and for Franziska).

Still left for later, as before, each kept harmless: a light theme; split panes; on a board live
web pages in cards, PDF, audio and video cards, group background images and changing a board by
instruction; in notes Mermaid, cell-by-cell table editing, PDF and audio embeds and board embeds;
renaming a property in one step; exporting a board as an image. New on this list: named, saved
collections; formulas and relations in collections; user-defined kinds; spaced repetition (already
out of scope in SPEC).

## Alternatives considered
- Keep tabs as a droppable last task: rejected, their use was to hold several files open; the peek
  and the back step cover moving between pages, and nothing in the owner's words asks for them.
- Keep the templates folder: rejected, a kind's page already gives a new item its shape.

## Evidence
Reported: research file, sections 1, 2 and 4. Verified: none of the dropped tasks had started at
`db34404` except D1, which the coordinator had already dropped.

## Consequences
SPEC out-of-scope list, R17, R31, R36, AC28, AC34, AC40, AC41. Any dropped item can be brought back
by the owner. Open risk, not accepted by the owner: a folder of notes brought in from Obsidian
loses its tree in the interface and is reachable by search, topics and the Notes collection grouped
by folder only.
