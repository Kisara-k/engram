---
id: 2026-12-22-references-are-a-quarry
title: Reference apps are mined for design ideas and useful features, not copied
date: 2026-12-22
kind: decision
summary: Obsidian, Notion and the other apps studied give design ideas and features that serve the second brain; none is a template for Engram's shell.
tags: [scope, second-brain, design]
decided-by: owner
owner-words: "Only look at the references like Obsidian and Notion I told you for like design ideas and like what actually useful things to implement under the vision." (2026-12-22)
related: [2026-12-22-second-brain-not-vault-management, 2026-12-22-second-brain-scope-after-correction, 2026-12-22-collections-replace-view-files]
commits: [db34404]
---

# Reference apps are mined for design ideas and useful features, not copied

## Context
The owner had asked for second-brain applications to be studied, "particularly Notion and its
Notion tables and Obsidian" (2026-12-22). The first M5 plan turned the study into a list of
Obsidian's and Notion's features to rebuild. In the correction the owner also wrote: "That is, I
told you to look at these applications for actually useful features."

## Decision
The owner's: the references are looked at only for design ideas and for what is useful to build
under Engram's own vision.

The test the agent applies from now on, per candidate feature: say what it gives the second brain;
keep it only if that is something. The result of applying it is the agent's and is in
[2026-12-22-second-brain-scope-after-correction](2026-12-22-second-brain-scope-after-correction.md).

## Alternatives considered
- Feature parity with Obsidian as the goal: not open, rejected by the owner's words.

## Evidence
Reported: `C:\Dev\Agentic\Reports\second-brain-apps-research.md`; its section 4 (Tana, Capacities,
Anytype, Heptabase, Logseq, Bear) now counts as much as sections 1 and 2.

## Consequences
The plan carries a table "what each kept feature gives the second brain". A feature whose only use
is to manage files is out.
