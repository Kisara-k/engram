---
id: 2026-12-29-pasted-chat-answers
title: A pasted chat answer gets its headings and tables back, and a short source is read whole
date: 2026-12-29
kind: finding
summary: The first real ingestion archived a ChatGPT answer without headings and tables; the reader restores them, and short sources go to the model in one request.
tags: [ingest, sources, library, extraction]
related: [2026-12-23-extraction-on-real-chapters, 2026-12-23-m6-first-part-choices]
---

# A pasted chat answer gets its headings and tables back, and a short source is read whole

## Context
The owner had a ChatGPT answer of about 1,400 words, saved as a text file, added with Claude Opus 5.6
and asked for the original to be kept properly formatted. Copying a rendered answer drops its marks:
headings arrive as `3. Words`, tables as lines with tabs. The reading copy kept them so, as one
section.

## Finding
- With the headings restored, each of the 8 short sections went to the model alone and gave 12 ideas
  that partly said the same. Read as one passage, the same text had given 6 distinct ones.

## Decision
The agent's, not confirmed by the owner:
- `ai::plain` adds heading marks, table marks and blank lines to plain text and Markdown files and to
  pasted text; it changes no word. It is rules, not a model request, so it is free, repeatable and
  cannot rewrite the source. A text with Markdown headings of its own only gets its tables.
- A source of up to 12,000 characters is read in one request, whatever its headings.

## Consequences
- What the copy lost for good stays lost: words glued together, link addresses, code blocks. Lines
  that were headings without a number are found only between lists or tables.
- A short source has one summary in its source note instead of one per section.
