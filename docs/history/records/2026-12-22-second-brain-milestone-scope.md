---
id: 2026-12-22-second-brain-milestone-scope
title: What the second-brain milestone leaves for later
date: 2026-12-22
kind: decision
summary: M5 defers light theme, split panes, live web, PDF and media cards, Bases formulas and other layouts, Mermaid, and editing canvases by instruction.
tags: [scope, second-brain, canvas, views]
decided-by: agent
related: [2026-12-22-canvas-tags-and-markdown-in-scope, 2026-12-22-table-views-in-scope, 2026-12-22-canvas-and-views-as-obsidian-files, 2026-12-22-live-preview-on-codemirror]
commits: [fbdaa60]
---

# What the second-brain milestone leaves for later

## Context
The owner asked for Obsidian's canvas features and Markdown "and every nice detail", and asked for
Notion's tables to be studied; the agent put table views in scope as well. The owner did not say which parts may wait.

## Decision
The agent chose to leave these out of M5, each kept harmless (the file content is preserved):
- Light theme: the colour roles are made ready, the theme is not written.
- Split panes: a side peek is in; tabs are the last task and may be dropped.
- Canvas: live web pages in cards (a link card opens the browser), PDF, audio and video cards (a
  file card), table-view cards, group background images, changing a canvas by instruction.
- Table views: formulas, summaries other than the row count, list, map and board layouts, relations
  and rollups, views embedded in a note.
- Notes: Mermaid, cell-by-cell table editing, PDF and audio embeds, canvas embeds.
- Shell: dragging tabs into a new order, renaming a property in one step, exporting a canvas as an
  image (the last two cut by the coordinator after the design review of the plan).
- Droppable inside the milestone without effect on the rest: tabs, daily previous and next, the
  `Templates` folder.

Also the agent's: tabs, the side peek, typed property editing, tag rename and merge, daily previous
and next and a `Templates` folder are in the milestone although the owner did not name them, because
the canvas the owner asked for and the table views the agent added need them (a table row needs somewhere to open; a column needs a
typed property).

Reason for the cuts: each is either a second pass over every screen (light theme), a dependency or
security surface of its own (web pages, PDF, Mermaid), or a language of its own (formulas).

## Alternatives considered
- Everything at once: rejected, the canvas and live preview are already the two largest pieces.
- Leaving tabs and the peek out: rejected, a table view without a place to open a row beside it is
  the "dump" the owner objected to.

## Evidence
Reported: research file, sections 1 and 2, for what the reference apps offer.

## Consequences
SPEC's out-of-scope list names the cuts. Any of them can be brought in by the owner; none blocks the
others.
