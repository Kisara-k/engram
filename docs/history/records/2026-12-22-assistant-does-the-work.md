---
id: 2026-12-22-assistant-does-the-work
title: Engram's own AI carries out instructions, also for Franziska
date: 2026-12-22
kind: decision
summary: Engram gets an instruction box and an agent that edits the vault; Franziska delegates to it instead of doing the work herself.
tags: [ai, assistant, franziska]
decided-by: owner
owner-words: "The applications handle it, Francisca simply delegates it to the application, launching the application as well if needed." (2026-12-22)
supersedes: [2026-12-08-ai-proposals-one-provider]
related: [2026-12-22-track-and-undo, 2026-12-22-models-are-settings]
---

# Engram's own AI carries out instructions, also for Franziska

## Context
The earlier design allowed model output only as proposals and rejected an agent editing the vault.
The owner then asked for applications that each do their own work when told what to do, and for
Franziska to have full access: "anything I can read on the three applications, Francisca should be
able to read" (2026-12-22).

## Decision
Engram has an Assistant that works out the steps and changes notes directly. Review remains only
where the result is a set of suggestions, as the owner said: "don't just make everything as an
approval unless it is actually necessary" (2026-12-22). Franziska reaches Engram through nine
functions served on this computer and hands requests to this Assistant.
The agent chose: the nine functions and their shapes, MCP as the transport, the token in a
registration file, and the rule of more than five unnamed deletions as "destructive".

## Alternatives considered
- Franziska's own model doing the work in Engram's data: rejected by the owner's words above.
- Proposals only (the 2026-12-08 decision): superseded for everything but real selections.

## Evidence
Reported: plan in `C:\Dev\Agentic\Reports\agent-backbone.md`, reviewed three times by an
independent reviewer; nothing was built when this was written.

## Consequences
SPEC R21, R22, R24-R27. The proposals-only security note no longer holds; a wrong edit is
recoverable through the history instead.
