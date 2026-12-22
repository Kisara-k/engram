---
id: 2026-12-22-models-are-settings
title: Models are user presets over three providers
date: 2026-12-22
kind: decision
summary: No model is built in; the user defines presets (provider, model, reasoning) shared across applications and assigns one per task.
tags: [ai, models, settings]
decided-by: owner
owner-words: "Models must not be hard-coded parts of the application, but user settings." (2026-12-22)
supersedes: [2026-12-08-ai-proposals-one-provider]
related: [2026-12-22-assistant-does-the-work]
---

# Models are user presets over three providers

## Context
Engram had one OpenAI-compatible endpoint. The owner asked for Claude through the subscription,
OpenRouter and local Ollama, with model and reasoning level configurable, and confirmed named
settings that tasks can use: "there are three default settings and there's the potential to add more
settings by the user" (2026-12-22, as a question the agent answered by adding it to the plan).

## Decision
Presets Quick, Standard and Deep plus the user's own, stored in the shared folder and edited on a
Models page that lists every task. The agent chose: the shared `agent-kit` library, Claude through
the Claude Code program instead of the Agent SDK package, and the file format.

## Alternatives considered
- Keep one endpoint and point it at a proxy for Claude: a subscription proxy is against the terms.
- A gateway service such as LiteLLM: one more program to keep running.

## Evidence
Verified 2026-12-22 on Claude Code 2.1.330: `claude -p` with the isolation flags keeps the
subscription sign-in and returns fixed-form output.

## Consequences
SPEC R18 replaced in place. "No shell-outs" in ARCHITECTURE gets one exception: the Claude Code
program, started by the library with no shell.
