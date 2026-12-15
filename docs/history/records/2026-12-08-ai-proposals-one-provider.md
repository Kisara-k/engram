---
id: 2026-12-08-ai-proposals-one-provider
title: AI ingestion as reviewed proposals behind one provider
date: 2026-12-08
kind: decision
summary: AI ingestion yields reviewable proposals applied in a separate step; one OpenAI-compatible provider; lexical relatedness, no embeddings.
tags: [ai, ingest]
decided-by: agent
---

# AI ingestion as reviewed proposals behind one provider

## Context
The app should turn a book chapter, article or transcript into linked idea notes automatically, and
answer questions from the vault. Model output is unreliable and source text is untrusted input.
The owner asked for "an AI system that can automatically ingest and create such ideas as well" and
left the design open.

## Decision
- Ingestion follows the LLM-wiki pattern: the source text is kept as its own note, and per section
  the model returns JSON (summary, atomic ideas with a supporting quote, tags, concepts, links to
  existing notes). The result is a proposal the user reviews and edits; a separate apply step writes
  the notes and rolls back to `.trash/` if a write fails.
- One provider boundary (`ChatProvider`) with one implementation: OpenAI-compatible chat completions
  with streaming, which covers hosted providers, local servers and proxies. The key is stored in
  Windows Credential Manager.
- Relatedness and retrieval are lexical (BM25 over key terms) plus shared tags and link targets.

## Alternatives considered
- Writing notes straight from model output: rejected, no review and no clean undo.
- An agent with file tools editing the vault: rejected, too much trust in the model and in source
  text that may carry instructions.
- Provider-specific SDKs: rejected, one wire format reaches every provider the owner uses.
- Embeddings for related notes and retrieval: deferred; needs a second endpoint, storage for vectors
  and re-embedding on change. Trigger: related notes or answers visibly miss relevant notes.

## Evidence
- verified: ingest and ask tests run against a scripted stub provider in `cargo test`.
- unknown: quality with a live model; see `docs/HANDOFF.md` for what was run.

## Consequences
AI features are off until a provider is configured. Paraphrased ideas with no shared vocabulary are
not found as related.
