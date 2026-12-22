---
id: 2026-12-22-knowledge-kinds-and-navigation
title: Knowledge is organised by kind and reached by Home, Sources, Ideas, Topics, Notes and Boards
date: 2026-12-22
kind: decision
summary: Seven kinds (source, idea, concept, question, note, journal entry, board), a page per kind, a rail by kind, tags as topics; no folder tree.
tags: [second-brain, navigation, design, kinds]
decided-by: agent
related: [2026-12-22-second-brain-not-vault-management, 2026-12-22-references-are-a-quarry, 2026-12-22-presentation-led-by-need, 2026-12-08-tauri-markdown-vault, 2026-12-22-concept-note-needs-two-ideas]
commits: [db34404]
---

# Knowledge is organised by kind and reached by Home, Sources, Ideas, Topics, Notes and Boards

## Context
The owner said Engram is a second brain, not a vault exploration, and did not say how knowledge is
to be organised. What Engram's knowledge is today (verified at `db34404`, `ai/source.rs`): adding a
source writes a source note (`type: source`, `kind`, `author`, `created`), idea notes (`type: idea`,
`source`, `created`, `tags`, with Examples, Action steps and a `## Connections` list whose lines
read `- Supports: [[Note]] (strong)`), and concept notes shared by two or more ideas. Importance is
in the review only and is not written into the note. The owner's own notes and daily notes carry no
type or `journal`. Earlier words of the owner on what Engram is for: sources yield key insights
with examples and action steps, ranked by importance against what is known, with connections and
their strength (SPEC S7, R22).

## Decision
The agent chose:
- **Kinds**, read from the `type` property and never from a folder: source, idea, concept,
  question (a question with its answer, or still open), note (the owner's own, no type), journal
  entry, and board (a `.canvas` file). Tags are **topics**; a topic is not a file. Connections
  carry a relation and a strength.
- **Each kind has a page made for it**: a source page shows its ideas ranked and what the source
  changed in the second brain; an idea page shows its source, examples, action steps and its
  connections with strength; a concept page the ideas that share it; a topic page everything under
  the tag and its nested topics; a question page the answer and the notes used.
- **Navigation is by knowledge**: a rail with Home, Assistant, Sources, Ideas, Topics, Notes,
  Boards and Graph (History, Health and Settings below), and one "Find or ask" box. Home shows what
  is waiting for the owner, what was learned lately, what is worth revisiting and open questions.
  There is no folder tree. A folder is a quiet detail: one line in a page's details, and a way to
  group the Notes collection.
- **Importance and connections are stored in the note** as Markdown Obsidian still reads:
  `importance` as a frontmatter property (`high`, `low`), connections as the list lines already
  written. Reason: files stay the only truth, and the index can then rank and weigh without a store
  of its own.
- **The word** in the interface is "second brain" (the owner's own); the folder is its "location".
  The interface never says "vault". Code may keep the module name `vault` for the folder on disk.
- **The journal stays as the place to jot something down** (one action from anywhere, a capture
  line on Home); stepping between daily files and a templates folder go.

Reason for the shape: it follows what the Assistant already produces, and the apps of the research
file's section 4 organise by typed objects for the same reason (Capacities, Anytype, Tana), with
Heptabase's source card that yields one-idea cards as the closest model.

## Alternatives considered
- Folder tree kept as a second navigation pane: rejected, it is the vault explorer the owner
  rejected; grouping Notes by folder covers a folder someone relies on.
- User-defined types with their own fields (Tana, Capacities): rejected, schema work up front for
  one user; the kinds are the ones the Assistant writes.
- Topics and concepts merged into one: rejected for now, a concept has text of its own and a topic
  is only a grouping; that they may feel like the same thing is an open risk.
- Importance and strength kept in a database of Engram's own: rejected, the notes would no longer
  say what they mean without Engram.
- Home as the instruction box only: rejected, the Assistant keeps its own page; Home is for seeing
  what the second brain holds and what needs the owner.
- "Brain", "library" or "knowledge base" as the word: rejected, the owner says "second brain".

## Evidence
Verified: the frontmatter and the Connections lines in `ai/source.rs` at `db34404` (`apply`).
Reported: research file, section 4.

## Consequences
SPEC S15, R37 (kinds, importance, connections), R38 (navigation and pages), R39 (Home and "what
changed"), the refined R6, R17 and R20; DESIGN.md "Information architecture" and "Pages". None of
this is confirmed by the owner. Open risks, not accepted by the owner: "worth revisiting" is a
plain rule (important ideas not touched for longest), not spaced repetition; a note brought in from
elsewhere without a `type` is a plain note until the owner or the Assistant gives it one.
