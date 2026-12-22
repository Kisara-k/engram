---
id: 2026-12-22-canvas-and-table-views-in-scope
title: Canvas, table views and full Markdown and tag presentation come into scope
date: 2026-12-22
kind: decision
summary: Owner asked for Obsidian canvas and proper tag and Markdown presentation; table views by the coordinator reading. SPEC out-of-scope list refined.
tags: [scope, canvas, views, markdown, tags, second-brain]
decided-by: owner
owner-words: "It should also properly support visualizing tags and markdown and every nice detail, and also have Obsidian canvas features if it doesn't already." (2026-12-22)
related: [2026-12-22-presentation-led-by-need, 2026-12-08-tauri-markdown-vault]
commits: [fbdaa60]
---

# Canvas, table views and full Markdown and tag presentation come into scope

## Context
`docs/SPEC.md` listed "Obsidian plugins, canvas, Dataview queries, block references (`^id`) and
embeds beyond showing them as links" as out of scope. The owner's message of 2026-12-22 opened with
a request to look up second-brain applications, "particularly Notion and its Notion tables and
Obsidian", and ended: "Implement these as well in parallel or otherwise."

## Decision
By the owner's words quoted above: the canvas, and a proper presentation of tags and of Markdown in
every detail, are in scope.

Table views over notes: the owner named Notion's tables as what to study and closed with "Implement
these as well"; the coordinating agent reads this as putting table views in scope too. Those words
do not name table views as a thing to build, so if the owner meant otherwise, this part is the
agent's reading and can be dropped without reopening the rest.

Block references and embeds come in as part of "markdown and every nice detail" (agent's reading).
Obsidian plugins and Dataview queries stay out.

## Alternatives considered
- Keep the canvas out and only improve notes: not open, the owner asked for it.
- Notion-style databases with their own storage: rejected in
  [2026-12-22-canvas-and-views-as-obsidian-files](2026-12-22-canvas-and-views-as-obsidian-files.md).

## Evidence
Verified: the out-of-scope line in SPEC at `fbdaa60`; `index.rs` treats `canvas` and `base` as
attachment extensions.

## Consequences
SPEC gains S10 to S14, R28 to R35 and AC24 to AC39, and its out-of-scope list now names what of the
canvas and of table views stays out. Milestone M5 (`docs/plans/m5-second-brain.md`).
