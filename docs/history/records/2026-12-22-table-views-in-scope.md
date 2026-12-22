---
id: 2026-12-22-table-views-in-scope
title: Table views over notes come into scope
date: 2026-12-22
kind: decision
summary: The agent put Notion-style table views over notes into M5; the owner asked to study Notion's tables, not in words to build them. Droppable on its own.
tags: [scope, views, second-brain]
decided-by: agent
related: [2026-12-22-canvas-tags-and-markdown-in-scope, 2026-12-22-canvas-and-views-as-obsidian-files]
commits: [fbdaa60]
---

# Table views over notes come into scope

## Context
The owner's message of 2026-12-22 asked to look up second-brain applications, "particularly Notion
and its Notion tables and Obsidian", and ended: "Implement these as well in parallel or otherwise."
No words of the owner ask for table views to be built. `docs/SPEC.md` had "Dataview queries" out of
scope and no table view.

## Decision
The agent chose to put table views over notes into milestone M5 (SPEC S12, R31, AC28, AC34).
Reason: the owner asked for Notion's tables to be studied and for the outcome of the study to be
implemented, and the study's outcome is that a saved view over the notes' properties is what makes
typed properties useful.

Open risk, not accepted by the owner and not yet put to them: the owner may not have wanted table
views. They can be dropped without touching the rest: tasks V1 to V3, the view parts of M1, M3, I1,
A1 and A2, and R31 with its criteria; typed properties, tags, the canvas and the note surface do
not depend on them.

## Alternatives considered
- Leave table views out until the owner asks in words: rejected for now, the owner asked not to be
  waited on; the cost is that the work may be unwanted.
- Notion-style databases with their own storage: rejected in
  [2026-12-22-canvas-and-views-as-obsidian-files](2026-12-22-canvas-and-views-as-obsidian-files.md).

## Evidence
Reported: research file, sections 1 (Bases) and 2 (Notion databases and views). Verified:
`index.rs` treats `base` as an attachment extension at `fbdaa60`.

## Consequences
SPEC S12, R31, AC28, AC34 and the view parts of R2, R3, R16, R23, R35, N3 and N6. The owner's
confirmation or rejection gets a new record that supersedes this one.
