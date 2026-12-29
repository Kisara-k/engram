---
id: 2026-12-29-kinds-and-types-are-the-owners
title: Kinds of notes and types of source are the owner's lists
date: 2026-12-29
kind: decision
summary: Kinds and source types are lists in the settings with the owner's words; own kinds act like ideas and are extracted; five kinds and the type article stay.
tags: [kinds, ingest, settings]
decided-by: owner
owner-words: "keep the source idea and concept like not deletable ... consider the other ones to not be fixed ... if we manually add new ones, then whatever intelligence it uses will know to like look at those two and extract those when needed"
related: [2026-12-22-knowledge-kinds-and-navigation, 2026-12-23-extraction-on-real-chapters]
---

# Kinds of notes and types of source are the owner's lists

## Context
Both lists were enums in the code. The owner asked to add and remove entries, with source, idea and
concept kept, and asked not to over-engineer it: the model is trusted to understand a short text.

## Decision
The owner's: source, idea and concept cannot be removed; the rest is not fixed; what is added is
extracted.

The agent's, not confirmed one by one:
- Note and board stay too: a note is what a file without a known type is, a board is a file format.
- The type article stays, as the one every other source falls back to.
- Question and journal can be removed and added again by name.
- An own kind behaves like an idea (source, connections, topics, comparison) and comes out of the
  same model request; only the prompt and the schema grow, and only when there are own entries.
- A note of an own kind is picked in the review whatever its importance: importance asks what changes
  the reader's beliefs, and a real run left a wanted recipe out for that reason.
- Removing a kind keeps its files; they are shown as plain notes until it is added again.
- Own kinds share one colour. The graph's colour groups can tell them apart.
- Connected agents and the Assistant cannot edit the lists; they are told what is on them.

## Consequences
- Renaming a kind is removing and adding: the notes keep the old `type`.
- How well a model tells an own kind from an idea depends on the owner's words for it.
- The history joins the owner's changes of one setting made within ten minutes (agent-kit), so
  undoing a removal also takes back what was edited on the list just before.
