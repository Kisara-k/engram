---
id: 2026-12-22-canvas-and-views-as-obsidian-files
title: Canvases are JSON Canvas files and table views are Bases files; properties stay flat frontmatter
date: 2026-12-22
kind: decision
summary: A canvas is a JSON Canvas 1.0 file, a table view a .base file in a subset of Obsidian Bases; rows are notes; nothing of its own is stored in the vault.
tags: [vault, canvas, views, properties, obsidian]
decided-by: agent
related: [2026-12-22-canvas-tags-and-markdown-in-scope, 2026-12-22-table-views-in-scope, 2026-12-08-tauri-markdown-vault, 2026-12-08-in-memory-index, 2026-12-22-track-and-undo]
commits: [fbdaa60]
---

# Canvases are JSON Canvas files and table views are Bases files; properties stay flat frontmatter

## Context
The canvas came into scope by the owner's decision and table views by the agent's (two records in `related`). The vault must stay plain files that Obsidian reads (R2,
N6), with no file of Engram's own, and every change must be in the history (R23).

## Decision
The agent chose, to keep the first decision of the project (files are the only truth) intact:
- A canvas is a `.canvas` file in JSON Canvas 1.0 with no added field. Fields and card types the app
  does not know are kept on save. Undo merges a canvas by the ids of its cards and connections (a
  merge kind added to the shared `agent-kit` library for this), since a line merge clashes on the
  commas between items; each gesture on a canvas is one history entry.
- A table view is a `.base` file in a documented subset of Obsidian Bases: filters, sorts, one
  grouping, chosen properties as columns, table and cards layouts. A view is a saved query; rows are
  notes; a cell edit changes the note's frontmatter. Formulas, summaries and other layouts are kept
  in the file and not evaluated. A filter outside the subset stops the view with a message.
- Properties are flat YAML frontmatter with types inferred from the values (text, list, number,
  checkbox, date, date and time, tags). A property edit replaces only that key's own lines and is refused when the result would change another key.
- Both file kinds go through the one recorded write path and appear in the history like notes.
- Things that are not content (column wrapping, open tabs, panel switches) live in the webview's
  `localStorage`, per vault, outside the history. Graph colour groups are a setting and recorded.

## Alternatives considered
- A database of rows (as Notion): rejected, the data would leave the notes and the vault would need
  Engram to be read.
- Own formats, or own keys inside `.canvas` and `.base`: rejected, other tools may drop or refuse them.
- Storing property types in `.obsidian/types.json` as Obsidian does: rejected for now, the app would
  write into another program's settings folder; reading it is an open question in the plan.
- Re-serialising the frontmatter on each edit: rejected, it loses comments, key order and quoting.

## Evidence
Reported: research file sections 1 (Bases, Canvas, JSON Canvas 1.0, properties) and 5. Not
verified: the Bases keys `sort` and `columnSize` (from memory; the first view task checks them),
and that Obsidian keeps what Engram writes (SPEC AC39, a human check).

## Consequences
SPEC R2, R3, R29, R31, R32, N6. `vault` admits three file kinds; the index keeps all properties. A
view file saved by Engram loses its YAML comments. Types can differ from Obsidian's where its
`types.json` says otherwise.
