---
id: 2026-12-23-writing-guidelines-default
title: The built-in writing guidelines and the prompts they join
date: 2026-12-23
kind: decision
summary: One editable text appended to the system prompt of each request the owner reads; null means built in; selection requests get none.
tags: [writing, prompts, settings]
decided-by: agent
related: [2026-12-23-writing-guidelines-research-and-test]
commits: [d522932]
---

# The built-in writing guidelines and the prompts they join

## Context
The owner asked for writing guidelines, configurable in settings, followed by whichever model is
chosen (2026-12-23). The wording and the choices below are the agent's.

## Decision
- A short positive text with a short list of patterns to leave out and three before-and-after pairs.
- Appended to the system text, not the prompt with the source, after a preamble that exempts quoted
  words, names and the answer form.
- Setting `writing_style`: null is the built-in text, so a better default reaches existing settings
  files; empty is none; "default" restores. Limit 6,000 characters.
- Not added to the shortlist or to a question's briefing request: both answer with names and search
  words only. The task named them; nothing the owner reads comes from them.
- A quotation that is not in the source is replaced by the words it rests on, or becomes a reference.

## Alternatives considered
- A long banned-word list: naming words may prime them.
- A second model pass that rewrites each output: doubles requests and can change meaning.
- Copying the default into the settings file: a later default would never arrive.

## Consequences
About 450 more words of system text per writing request. Franziska can change the text through the
connection, and it then carries the weight of an instruction (security.md). A custom text replaces
the built-in one whole.
