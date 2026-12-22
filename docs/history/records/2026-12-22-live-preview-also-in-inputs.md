---
id: 2026-12-22-live-preview-also-in-inputs
title: Live preview Markdown in notes and in the boxes where messages are typed
date: 2026-12-22
kind: decision
summary: The owner asked for live preview Markdown like Notion or Obsidian, also in chat input boxes where appropriate; the Obsidian kind on CodeMirror is the agent's pick.
tags: [editor, markdown, assistant, second-brain]
decided-by: owner
owner-words: "Ngram should have a live preview markdown like Notion or Obsidian, whichever is most appropriate to implement here, and the same should be present in any chat input boxes as well if appropriate." (2026-12-22)
related: [2026-12-22-live-preview-on-codemirror, 2026-12-22-canvas-tags-and-markdown-in-scope, 2026-12-22-references-are-a-quarry]
commits: [db34404, f589744]
---

# Live preview Markdown in notes and in the boxes where messages are typed

## Context
Live preview for notes was already planned as the agent's choice
([2026-12-22-live-preview-on-codemirror](2026-12-22-live-preview-on-codemirror.md)); task N2 was
building it when the owner wrote the words quoted above ("Ngram" is how the dictation writes
Engram). The boxes where a message is typed (the Assistant's instruction box, follow-ups, answers
to its questions, the instruction of Add a source) are plain text areas at `db34404`.

## Decision
The owner's: Engram has live preview Markdown, and the boxes where messages are typed have it too
where that is appropriate. The owner left open which of the two kinds, and which boxes.

The agent chose, not confirmed by the owner:
- **The Obsidian kind, on CodeMirror 6**, as in the existing record: the text stays the Markdown as
  typed and is formatted in place by decorations, with the syntax showing at the cursor. Reason: it
  never rewrites the Markdown file, while a block editor of the Notion kind owns the document and
  writes its own Markdown back.
- **One editor, two forms.** The compact input is the same editor with the inline decorations only:
  it grows with the text to a maximum height, completes wikilinks and tags, keeps pasted text
  exactly, and sends on Enter with Shift+Enter for a new line unless set the other way.
- **Where it is appropriate**: the Assistant's instruction box, follow-ups, answers to questions,
  the instruction of Add a source (Enter stays a new line there) and the capture line on Home.
  **Where it is not**: single-line fields such as search, names and settings, which stay plain
  inputs. Reason: those hold a word or a name, never prose, and a formatted field there would only
  surprise.

## Alternatives considered
- A block editor of the Notion kind (ProseMirror: Milkdown, Tiptap): rejected in the existing
  record, it rewrites the Markdown on save.
- A second, lighter editor for the inputs: rejected, two renderings of the same Markdown would
  drift and the completion would be written twice.
- Block elements (tables, callouts, images) in the inputs: left out, a message is a few lines.

## Evidence
Verified: the plain text areas in `src/features/assistant/AssistantView.tsx`, `RequestCard.tsx` and
`src/features/ingest/AddSourceView.tsx` at `db34404`. Reported by the coordinator: N2 in progress.

## Consequences
SPEC R41 and AC49, a sentence in R4; plan task N2 also exports the compact input, new task E1
mounts it. Open risks, not accepted by the owner: a CodeMirror instance per input costs start-up
time where many request cards are open (mounted only in the card being answered); Enter to send
may surprise in a box that formats lists.
