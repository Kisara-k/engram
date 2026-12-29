---
id: 2026-12-29-any-source-one-form
title: Any source ends in one form, and sources are read side by side
date: 2026-12-29
kind: decision
summary: Input files are no longer kept; every format becomes formatted text with pictures, whole when short and by chapter when long; several files are added together; sources run in parallel.
tags: [ingest, sources, library, readers, requests]
related: [2026-12-29-pasted-chat-answers, 2026-12-23-m6-first-part-choices]
---

# Any source ends in one form, and sources are read side by side

## Context
Engram kept the input file beside its reading copy, accepted seven file types, took only the first of
several dropped files without saying so, and read one source at a time, chapter by chapter. The owner
objected to storing by input type, to the list of formats and to the waiting.

## Decision
The owner's:
- One form whatever is given: formatted text and what was extracted from it, linked back to the text.
  Raw input is not kept, a PDF neither; its text and diagrams are.
- The whole text for what is cheap; a book by chapter or as one, as fits.
- Any file with useful data is accepted, and all of its data is in the text.
- What can run in parallel does.

The agent's, not confirmed by the owner:
- Over 60,000 characters a source is one text per section, and only sections that were read are kept.
  One of them added later joins the same source note.
- Pictures lie in `Library/pictures/` and are embedded where they stood.
- Several files are a source each unless "parts of one source" is switched on. They are compared once,
  together. A text pasted beside a file is a source of its own; before, the file was its original.
- Add a source goes straight to the reader, without the Assistant's model.
- At once: three sources, six Claude requests, eight OpenRouter, two Ollama. Comparing and saving stay
  one after the other, so two sources do not add one idea twice.
- About 60 ideas at most from one request, so that a book's review can be read.
- Windows itself reads text in pictures and draws PDF pages; nothing is installed for it. The release
  build unwinds on a panic, because the PDF library panics on some files and one bad file must not
  end the app.
- A drawing in a PDF is kept from 16 strokes, or from 3 on a page that names a figure.

## Options considered
- Keeping PDF, EPUB and HTML files because a reader can lose something: refused by the owner; the
  readers have to be complete instead.
- One file for a whole book: slow to open, and a search hit would name only the book.

## Consequences
- What a reader misses is gone once the owner deletes the file. The source note names the file.
- Known losses: columns and tables of a PDF come out as plain lines, letters without a code in a PDF
  show as a replacement sign, a page-size picture behind 120 words or more is dropped, spreadsheet
  formulas (their values stay), EMF and WMF pictures, branches of a ChatGPT chat off the shown path.
  Sound and video are refused. None accepted by the owner.
- Kept originals of earlier versions in `Library/files/` are no longer known to Engram.
- The limits per provider are estimates, not measured.
