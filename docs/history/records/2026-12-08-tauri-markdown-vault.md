---
id: 2026-12-08-tauri-markdown-vault
title: Tauri desktop app over a plain Markdown vault
date: 2026-12-08
kind: decision
summary: Tauri 2 + React + Rust app over a plain Obsidian-compatible Markdown vault; files are the only source of truth.
tags: [stack, vault]
decided-by: owner
owner-words: "having like a React Tauri front end like the Franziska Studio in Apps/" (2026-12-08)
---

# Tauri desktop app over a plain Markdown vault

## Context
The owner wants a "second brain" for ideas taken from books, chapters and transcripts, in a subfolder
of `C:\Knowledge`, browsable in Obsidian but not dependent on it, with a React/Tauri front end like
franziska-studio. Prior art surveyed on 2026-12-08: Karpathy's "LLM wiki" note (immutable raw sources,
model-maintained wiki pages, ingest/query/lint operations, an append-only log), Zettelkasten atomic
notes, Tolaria (plain Markdown plus frontmatter, types as navigation aids), Lokus (Tauri/React,
Obsidian-compatible), Reor (local related-notes and question answering).

## Decision
Tauri 2 with a Rust core and a React 19/TypeScript front end. The vault is a plain folder of Markdown
files using Obsidian conventions (`[[wikilinks]]` with shortest-path resolution, `#tags`, YAML
frontmatter, `.trash/`). The files are the only source of truth: Engram stores nothing of its own in
the vault, and its settings live in the app config directory. Note types (`idea`, `source`,
`concept`, `journal`) are a `type` frontmatter key used for navigation, never enforced.
Who chose what: the owner chose a React and Tauri app with an Obsidian-compatible vault; the Rust core,
files as the only source of truth and the note types were the agent's choices.

## Alternatives considered
- An Obsidian plugin: rejected, Obsidian must not be required.
- A database as the store with Markdown export: rejected, breaks editing in other tools and makes the
  app a lock-in.
- Electron: rejected, the owner's other desktop apps are Tauri and the Rust core suits file and index
  work.
- Engram metadata inside the vault (`.engram/`): rejected for now, nothing needs it while the index
  is rebuilt on open.

## Evidence
- verified: `cargo test` covers vault creation, link resolution, rename with link rewriting and trash
  (36 tests passed on 2026-12-08).
- reported: the Obsidian conventions followed are those in Obsidian's help pages for internal links,
  tags and properties.

## Consequences
Other editors can change files at any time, so the app watches the vault and saves with a content
hash check. Features that need durable derived data (embeddings, review schedules) will need a home
outside the vault or a new decision.
