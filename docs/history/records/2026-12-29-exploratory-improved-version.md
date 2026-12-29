---
id: 2026-12-29-exploratory-improved-version
title: An exploratory improved version is built on a branch of its own
date: 2026-12-29
kind: decision
summary: Twelve streams on feat/improved, chosen by the agent from research; not merged to main, the owner compares and decides; weak and untested points listed.
tags: [improved-version, scope, home, reading, capture, search, review, risks]
decided-by: agent
related: [2026-12-23-what-makes-a-second-brain-useful, 2026-12-29-any-source-one-form, 2026-12-23-writing-guidelines-default]
---

# An exploratory improved version is built on a branch of its own

## Context
The owner asked for research into similar apps and what their users complain about, for everything highly useful
found to be built, and for the result on a separate branch and build, to compare with the existing
app and decide. The research and the split into streams are in
[plans/m8-improved.md](../../plans/m8-improved.md).

## Decision
What was built and how it works are the agent's choices. The owner has not confirmed them. The
branch is not merged into `main`; the owner decides on all, parts or none of it.

- It brings three things in that the specification had left out: questions at growing intervals (only
  for ideas the owner picks, without counts or streaks), web pages by address (only on the owner's
  click), and a window that can keep running in the notification area.
- Common to all: at most three things offered at once, each with its reason; the model's words show
  what they rest on and are checked by code where that is possible; text by Engram is never evidence; everything is
  plain Markdown, recorded and undone; most of it works without a model.
- Requirements R53 to R60 and the refinements dated 2026-12-29 in [SPEC.md](../../SPEC.md) describe it;
  the build is in [ARCHITECTURE.md](../../ARCHITECTURE.md).

## Alternatives considered
- Building into `main` step by step: the owner asked for a comparison instead.
- `fsrs` 7 for the intervals: it needs large numeric libraries; `rs-fsrs` 1.2.1 does the same small job.
- Transcripts of videos: each change of the site would break them.

## Evidence
On the merged branch, 2026-12-29: `cargo test --lib` 344 passed, 8 ignored; `pnpm test` 393 passed.
Not run for this record: type check, lint, format, clippy, the release build. Nothing was seen in the
running app by the author of this record.

## Consequences
Weak points, reported by the streams or found in the code:
- Asking: general knowledge that the model does not mark is not noticed; a citation is checked for existence,
  not for whether the note says it.
- At hand and the word search miss paraphrases, and their stop words are English.
- Connection suggestions: a small model wrote English reasons for German notes, and one false contradiction was
  seen.
- The short text of a briefing and the question for a kept idea do not get the writing guidelines (R52).
- Planned steps are worded "When ..., I will ..." in English whatever the language of the note.
- Renaming an idea makes Home forget what it asked about it.
- A decision being gathered cannot be cancelled and is lost when the app closes.
- Highlights cannot be made by keyboard, nor in code, formulas or pictures.
- Changing 500 items took 7 to 25 seconds and undoing it 17 to 27.
- Dragging column headers in a collection probably does not work in the app's window.
- The list of shortcuts always names Ctrl+Alt+E for the capture window, also after it was changed. The same keys type the euro sign
  on many keyboards.
- Home can say that it is empty while it shows a decision to look back on or an idea to recall.
- Decisions, disagreements and kept ideas have no functions of their own for a connected agent (R26).
- Two UI tests failed once each and passed when repeated (`canvas/tools.test.tsx`, `NoteEditor.test.tsx`).

Not tested: the capture window over other programs and on several monitors, real notifications,
the "Send to" entry, the reading place in a long book, the speed of the review's preview on a large
library, OpenRouter and Ollama.

Security and privacy risks are listed as open in [security.md](../../security.md); none is accepted by the owner.
