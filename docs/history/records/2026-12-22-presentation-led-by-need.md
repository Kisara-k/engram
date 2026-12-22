---
id: 2026-12-22-presentation-led-by-need
title: Presentation is led by what each screen is for
date: 2026-12-22
kind: decision
summary: Every view is laid out for its purpose with one focal element; emphasis everywhere is dropped. Scale, weights and roles are in DESIGN.md.
tags: [design, ui, second-brain]
decided-by: owner
owner-words: "You should always prioritize UI UX and base and visibility based on the needs of the application, not just a dump of bold text." (2026-12-22)
related: [2026-12-22-canvas-tags-and-markdown-in-scope]
commits: [fbdaa60]
---

# Presentation is led by what each screen is for

## Context
In the same message the owner wrote: "Make sure that Ngram follows a meaningful architecture and
presentation for its uh, second brain, which is the core of the application." ("Ngram" is how the
dictation wrote Engram.) They asked for Obsidian and Notion to be studied first.

At commit `fbdaa60` (verified): one style sheet of 1,968 lines, twelve font sizes, six weights
between 600 and 690 used on almost every row, title, button and tab, colours written outside the
tokens, left edges at 14, 18 and 22px.

## Decision
The owner's: the UI is designed from what each screen needs, and bold text everywhere goes.

The agent chose how, and the owner has not confirmed these: a written system in `docs/DESIGN.md`
(one type scale, three weights with stated uses, spacing steps, colour roles, one accent, hover
reveal, focus mark, four states per view, a table naming each view's one focal element); labels,
rows, buttons and tabs are never bold; a mechanical check (`pnpm test presentation`) and an
independent review of screenshots (SPEC R34, AC31, AC38). Reason: a rule that can be checked keeps
the result from drifting back, and the two reference apps get their calm from exactly these limits.

## Alternatives considered
- Restyle view by view without a written system: rejected, nothing would stop the next change from
  adding a thirteenth size.
- Adopt a component library with its own look: rejected, it would replace the glass direction the
  owner chose and add a dependency for what a token file does.

## Evidence
Reported: `C:\Dev\Agentic\Reports\second-brain-apps-research.md`, section 3 (Obsidian's default
values read from its published CSS; Notion's typography numbers are not verified there).
Verified: the counts above, by `grep` on `src/design/app.css`.

## Consequences
`docs/DESIGN.md` is rewritten around the system. `app.css` is split by area and every value becomes a
token (plan M5, task P1). The values themselves are design detail and may change in DESIGN.md
without a new record; dropping the rule "one focal element, UI labels never bold" needs the owner.
