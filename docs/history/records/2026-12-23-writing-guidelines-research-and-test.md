---
id: 2026-12-23-writing-guidelines-research-and-test
title: What makes a model write plainly, and what the guidelines changed in a live test
date: 2026-12-23
kind: finding
summary: With guidelines on, Haiku improved in every run; Sonnet in three of four. Runs vary a lot. Sonnet described quotes instead of giving them.
tags: [writing, prompts, models, evaluation]
related: [2026-12-23-writing-guidelines-default]
commits: [d522932]
---

# What makes a model write plainly, and what the guidelines changed

## Research
Sources, grades and the rule each one supports are in [WRITING.md](../../WRITING.md). In short:
- Measured: instruction-tuned models differ from people in grammar and rhetoric
  (<https://arxiv.org/abs/2410.16107>); inflated style words rose sharply in research abstracts
  after 2023 (<https://arxiv.org/abs/2406.07016>).
- Measured, weak: naming a forbidden word can prime it (one 7B model,
  <https://arxiv.org/html/2601.08070v1>).
- Vendor guidance: say what to do, give the reason, use a few examples, describe the audience
  (Anthropic, Google, OpenAI; links in WRITING.md).
- Guides and field catalogues: Orwell, Gopen and Swan, digital.gov, Wikipedia "Signs of AI writing".
- No evidence found: that a banned-word list makes a model switch to the next cliché.
- Not read: Strunk and White, plainlanguage.gov, Pinker's book (summaries only).

## Test
`cargo test live_writing_style -- --ignored` (WRITING.md). Inputs: a passage written for the test,
one chapter each of two books, an Assistant answer and an Assistant briefing on fixed notes. Claude
through Claude Code, presets set to `sonnet` and to `haiku` in a scratch copy of the dev profile's
model file. No other provider was available. One run per side per round.

Marks per 1,000 words (all catalogued patterns), mean sentence length, sentences over 25 words:

| Round (guidelines) | Sonnet off | Sonnet on | Haiku off | Haiku on |
|---|---|---|---|---|
| 1 (first text) | 18.6, 13.6, 6 | 17.0, 14.5, 13 | 16.5, 18.3, 25 | 10.5, 16.5, 11 |
| 2 (revised) | 23.0, 13.4, 6 | 12.6, 13.9, 9 | 14.6, 17.6, 26 | 10.9, 15.7, 14 |
| 3 (same, quote rule in extraction) | 17.0, 14.2, 11 | 20.4, 15.2, 11 | 17.4, 18.3, 25 | 14.1, 16.1, 11 |
| 4 (same, quotes kept in code) | 21.1, 14.1, 9 | 15.3, 14.3, 7 | 17.3, 19.0, 28 | 11.6, 15.8, 11 |

Round 4, the committed code, by pattern (per 1,000 words):

| Side | words | inflated | em dash | "not X" | triad | colon or question reveal | signpost | hyphen label in titles |
|---|---|---|---|---|---|---|---|---|
| Sonnet off | 2702 | 4.4 | 0.0 | 5.9 | 7.8 | 2.6 | 0.0 | 0.4 |
| Sonnet on | 3007 | 2.0 | 0.0 | 4.0 | 7.3 | 1.3 | 0.0 | 0.7 |
| Haiku off | 2483 | 1.2 | 0.0 | 6.0 | 8.1 | 2.0 | 0.0 | 0.0 |
| Haiku on | 2331 | 0.9 | 0.0 | 4.3 | 5.1 | 0.9 | 0.0 | 0.4 |

The counter also counts plain uses (real lists of three, ordinary negations, the sources' own word
"leverage"), so only the difference between sides means anything.

## Read by the agent (one reader, not blind)
In samples of 20 sentences from each side of round 4, the agent judged about 3 poor for Sonnet off
and 1 or 2 on; 3 or 4 for Haiku off and 2 on. Poor meant jargon ("decouples income from time"-like
phrasing in an earlier round), a very long reason, or a stiff phrase. The gain is larger for Haiku:
shorter sentences and fewer "rather than" turns. Numbers of five sampled ideas matched their sources.

## Quotations
In rounds 1 to 3 Sonnet often put a description where a quotation's words belong ("Evan Spiegel on
his own success"): 4 of 7, 4 of 5 and 5 of 7 quotations with the guidelines on; off, 4 of 5, 4 of 8
and 0 of 4. A sentence in the guidelines' preamble and then in the extraction prompt did not stop
it, so `find_passages` now keeps only the source's words as a quotation. Round 4: all quotations
verbatim on every side (Sonnet on 8 of 8).

## Still seen with the guidelines on
- A title as a "not X, Y is" contrast, and judge reasons that name "idea 1" or a note by its path
  (also seen off).
- "The reader's notes" in a few Haiku reasons.
- In one Haiku run the advice to try the change on a few beds first was not extracted; extraction
  varies between runs.
- One Sonnet extraction with the guidelines off returned an empty answer once and passed on retry.
