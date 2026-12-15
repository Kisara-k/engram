---
id: 2026-12-08-in-memory-index
title: In-memory index rebuilt on open
date: 2026-12-08
kind: decision
summary: Index is an in-memory Rust model plus FTS5 for text search, rebuilt on vault open; nothing derived is persisted.
tags: [index, search]
decided-by: agent
---

# In-memory index rebuilt on open

## Context
Backlinks, link resolution, search, related notes, the graph and the health report all need an index
over the vault. Files can change outside the app, so any persisted index can be stale at start.

## Decision
The index is rebuilt in memory each time a vault opens and updated per file on saves and watcher
events. Notes, links, tags and aliases are plain Rust maps; an in-memory SQLite FTS5 table is used
only for full-text search and excerpts. Link targets are kept as written and resolved at query time
by one `resolve(target, from)` function, so creating a note resolves waiting links with no rewrite.

## Alternatives considered
- All index data in SQLite tables (the first proposal): rejected after the architecture review; the
  queries are simple map lookups and two sources of structure invited drift.
- A persisted index or cache in the vault or app data: rejected until rebuild time is a problem; it
  adds invalidation and a second source of truth.
- Tantivy for search: rejected, FTS5 ships with the bundled SQLite and is enough at this scale.

## Evidence
- verified: index tests in `cargo test` (resolution, search, backlinks, related, health) pass.
- See the benchmark line in `docs/HANDOFF.md` for the measured rebuild time at 2,000 notes.

## Consequences
Opening a vault costs a full read of its Markdown. For tens of thousands of notes, persist the index
keyed by path and modified time; that would supersede this record.
