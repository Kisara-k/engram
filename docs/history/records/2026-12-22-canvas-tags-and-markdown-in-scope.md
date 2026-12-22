---
id: 2026-12-22-canvas-tags-and-markdown-in-scope
title: Canvas features and full tag and Markdown presentation come into scope
date: 2026-12-22
kind: decision
summary: The owner asked for Obsidian's canvas features and a proper presentation of tags and Markdown in every detail; SPEC's out-of-scope list is refined.
tags: [scope, canvas, markdown, tags, second-brain]
decided-by: owner
owner-words: "It should also properly support visualizing tags and markdown and every nice detail, and also have Obsidian canvas features if it doesn't already." (2026-12-22)
related: [2026-12-22-presentation-led-by-need, 2026-12-22-table-views-in-scope, 2026-12-08-tauri-markdown-vault]
commits: [fbdaa60]
---

# Canvas features and full tag and Markdown presentation come into scope

## Context
`docs/SPEC.md` listed "Obsidian plugins, canvas, Dataview queries, block references (`^id`) and
embeds beyond showing them as links" as out of scope.

## Decision
By the owner's words quoted above: Obsidian's canvas features, and a proper presentation of tags
and of Markdown in every detail, are in scope.

The agent's reading, not the owner's words: block references and embeds come in as part of
"markdown and every nice detail". Obsidian plugins and Dataview queries stay out.

Table views are not part of this decision; see
[2026-12-22-table-views-in-scope](2026-12-22-table-views-in-scope.md).

## Alternatives considered
- Keep the canvas out and only improve notes: not open, the owner asked for it.

## Evidence
Verified: the out-of-scope line in SPEC at `fbdaa60`; `index.rs` treats `canvas` as an attachment
extension.

## Consequences
SPEC gains S10, S11, S13, R28 to R30, R32 and their criteria, and its out-of-scope list now names
what of the canvas stays out. Milestone M5 (`docs/plans/m5-second-brain.md`).
