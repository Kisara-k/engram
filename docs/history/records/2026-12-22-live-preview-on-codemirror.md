---
id: 2026-12-22-live-preview-on-codemirror
title: One note surface with live preview built on the existing CodeMirror editor
date: 2026-12-22
kind: decision
summary: Live preview (default), source and reading are modes of one surface; live preview is CodeMirror 6 decorations; Lezer code colouring and KaTeX.
tags: [editor, markdown, dependencies]
decided-by: agent
related: [2026-12-22-canvas-tags-and-markdown-in-scope, 2026-12-22-presentation-led-by-need]
commits: [fbdaa60]
---

# One note surface with live preview built on the existing CodeMirror editor

## Context
At `fbdaa60` a note is either a CodeMirror 6 source editor or a separate `react-markdown` reading
view; the reading view lacks callouts, highlight, comments, math, code colouring, embeds, images and
working footnote and heading links. The owner asked for Markdown shown properly "and every nice
detail".

## Decision
The agent chose:
- One surface with three modes: live preview as the default (formatted in place, syntax shown where
  the cursor is), source, and reading.
- Live preview is built here from CodeMirror decorations over the Lezer Markdown tree, with
  `@lezer/markdown` 1.8.3 extensions for the syntax CommonMark lacks. The file's text is never
  rewritten by the editor.
- Reading mode keeps `react-markdown`. Both modes share one pure parser module and one set of CSS
  classes.
- Code is coloured by the Lezer grammars of `@codemirror/language-data` 6.5.2 in both modes; math by
  `katex` 0.19.1 called directly (`remark-math` 6.0.0 finds it in reading mode).
- Images from the web are fetched only after a click; raw HTML is not rendered.

Reason: the editor, its completion and its save path exist and work; decorations add formatting
without changing what is stored.

## Alternatives considered
- A ProseMirror editor (Milkdown, Tiptap): rejected, it owns the document and writes Markdown back
  in its own form, which risks changing files Obsidian also edits.
- HyperMD: rejected, CodeMirror 5 and unmaintained.
- Shiki 4.8.2 for code: rejected, a second tokenizer and theme beside the editor's.
- MathJax: rejected, larger and slower than KaTeX. `rehype-katex` 7.0.1: rejected, it brings its own
  KaTeX line for what one small component does.
- Mermaid 13.0.0: left for later, 16.7 MB unpacked for one element; shown as code.
- One renderer for both modes: rejected, embeds, tables and footnotes are simpler and more
  accessible as plain DOM in reading mode.

## Evidence
Verified: versions and MIT licences from the npm registry on 2026-12-22. Reported, from memory of the
CodeMirror documentation: block widgets and decorations that replace line breaks must come from a
state field; the first editor task checks this.

## Consequences
SPEC R4, R28, AC29, AC32. Two renderers can drift apart; one fixture tests both. Tables in a note
are shown formatted but edited as source.
