---
id: 2026-12-23-what-makes-a-second-brain-useful
title: What the evidence says makes a second brain useful, and how others handle sources
date: 2026-12-23
kind: finding
summary: Graded web research: what second brains are used for, why they fail, and how raw sources, same ideas, retrieval, topics and action items are handled.
tags: [research, source, topics, actions, retrieval]
related: [2026-12-23-four-scenarios-against-the-code, 2026-12-23-knowledge-from-sources-direction]
---

# What the evidence says makes a second brain useful, and how others handle sources

## Context
The owner asked on 2026-12-23 to investigate, not assume, what would make Engram "significantly
more useful", weighing "what a second brain like this is actually used for" and "what people find
useful about second brains". Two research passes read the web that day (about 60 searches and page
reads). Grades: **S** study, **D** official documentation, **P** expert practitioner, **U** user
reports, **V** vendor claim. "(seen)" means the page was opened; otherwise the claim rests on a
search-result summary and is weaker.

## Evidence

### The base is thin
No controlled study of second-brain methods (Zettelkasten, PARA), of linking, of claim-titled notes
or of model-made note extraction was found. The strongest evidence is adjacent: re-finding of files
and mail, and learning science. Everything below is to be read with that limit.

### What people use one for
- Reference and re-finding for work and projects, and material for writing, are what users report
  as delivered; a personal log is valued too. U (seen):
  https://forum.obsidian.md/t/what-has-your-pkm-actually-help-you-achieve/30249 ,
  https://hn.svelte.dev/item/44402470 (one commenter: about 1 note in 100 proves very useful).
- "Better thinking" is mostly aspiration; feedback on whether a system works is weak. P (seen):
  https://notes.andymatuschak.org/zAf4oNSV9qB38ncSvYEZGAb
- Decisions as a job: nothing found.

### Why they fail
- Collecting feels like knowing. P: https://www.zettelkasten.de/posts/collectors-fallacy .
  Highlighting, rereading and summarising rate low for learning; practice testing and spaced
  practice rate high. S (Dunlosky et al. 2013):
  https://www.psychologicalscience.org/journals/pspi/1529100612453266/
- People recall less of what they expect to stay saved. S (Sparrow 2011):
  https://pubmed.ncbi.nlm.nih.gov/21764755/
- Notes are written and not read again. U: the Hacker News thread above; S (micro-notes, 420 users,
  two years, notes rarely revised): https://people.csail.mit.edu/emax/papers/chi2011-finders-keepers.pdf
- Upkeep displaces the work. S (345 users, 85,000 re-finding actions; people who filed mail were
  no better at finding it again than people who searched, about mail not notes):
  https://research.ibm.com/publications/am-i-wasting-my-time-organizing-email-a-study-of-email-refinding
- Forced classification at capture pushes information out of the tool. S (Bernstein et al. 2008,
  abstract): https://hci.stanford.edu/publications/paper.php?id=236
- Learning from model summaries gives shallower knowledge than working through the source. S
  (Melumad and Yun 2025, seven experiments): https://www.eurekalert.org/news-releases/1103235

### Organisation
- People prefer one place per item and search; several tags per item are rarely used for finding,
  though people say they like tags. S (Bergman et al. 2013):
  https://ideas.repec.org/a/bla/jamist/v64y2013i10p1995-2012.html
- In a case study of seven Obsidian users, folders were the main organiser, tags second, finding
  was search plus folders, and the graph was not mentioned. S, tiny (abstract seen):
  https://arxiv.org/abs/2509.20187
- Free tags do not resolve synonyms; a controlled vocabulary does. S (shared tagging, not personal):
  https://ejournals.bc.edu/ojs/index.php/ital/article/view/3272/0
- Tools that tag with a model get sprawl ("AI" beside "Artificial Intelligence") and curb it by
  putting the existing tags in the prompt, tag rules and merge tools. D (seen):
  https://github.com/karakeep-app/karakeep/releases ; V/U:
  https://get.mem.ai/blog/ai-knowledge-base-refactoring
- A rule for when to split a topic into subtopics: nothing found.

### Raw sources apart from knowledge
- Convergent practice, no measurement: sources are kept apart and unchanged, and knowledge points
  back. P (seen): the "LLM wiki" pattern keeps immutable raw sources, model-written pages, an index
  of one line per page and a log, https://gist.github.com/karpathy/442a6bf555914893e9891c11519de94f .
  D: NotebookLM keeps sources and notes as different objects and cites the passage,
  https://support.google.com/notebooklm/answer/16179559 . P: Zettelkasten keeps literature notes out
  of the slip-box, https://zettelkasten.de/posts/concepts-sohnke-ahrens-explained/ . D: Readwise
  exports highlights with the document as a separate linked file,
  https://docs.readwise.io/readwise/docs/exporting-highlights/obsidian
- Reported failure without it: pages made by a model degrade, lack provenance, and errors compound
  when the model rereads its own pages instead of the sources. P, one author (seen):
  https://gist.github.com/Jwcjwc12/6bfb80a0bd274cb965deb5dbd2f5d63f
- Being able to switch to the original supports trust in model-made notes. S:
  https://arxiv.org/pdf/2409.16493
- Passage-level provenance exists as a provider feature (character ranges for text, pages for PDF,
  blocks for custom content), but not together with structured output. D (seen):
  https://platform.claude.com/docs/en/build-with-claude/citations . Engram's models come through
  three providers, so it cannot depend on one provider's feature.
- Similar but wrong passages in the context lower answer quality, which argues for keeping raw text
  out of the default search. S, vendor-authored: https://research.trychroma.com/context-rot
- Copyright of stored books: not investigated.

### Chat transcripts and journals
Tools exist to import and split chat exports; no write-up of extraction quality was found. Memory
tools disagree on whether to take facts from the assistant's turns or only the user's. No evidence
either way; speaker attribution is an open design choice.

### The same idea in two sources
- Memory systems shortlist candidates, then let a model choose add, update or nothing. S (seen):
  https://arxiv.org/html/2504.19413 , https://arxiv.org/html/2502.12110v9
- Matching by exact name merges too little and also conflates different things. S:
  https://arxiv.org/pdf/2404.16130
- Across six shipping memory systems none publishes how often it merges wrongly, and merges are
  mostly not reversible. S (abstract seen): https://arxiv.org/abs/2612.15556
- Counting independent sources as a sign of importance: only as optional index metadata in the
  "LLM wiki" pattern; no tool ranks by it.

### Retrieval without embeddings
- Below about 200,000 tokens the whole knowledge base can go into the prompt; above it, hybrid
  retrieval with reranking cuts failures from 5.7% to 1.9%. V with measurements (seen):
  https://www.anthropic.com/news/contextual-retrieval
- An index in the prompt "works surprisingly well" at some hundred pages; search is added as it
  grows. P (seen): the gist above.
- No benchmark on a personal corpus of notes, and no independent user reports on how useful
  "related notes by meaning" are, were found.

### Action steps
- If-then plans raise goal attainment (d = 0.65 over 94 tests). S (Gollwitzer and Sheeran 2006):
  https://cancercontrol.cancer.gov/brp/research/constructs/implementation-intentions
- GTD separates what is actionable from reference. P:
  https://gettingthingsdone.com/wp-content/uploads/2024/05/GTD_workflow_map.pdf
- A tool that keeps a source's recommendations as items of their own, linked to idea and passage,
  with a state: none found. Evidence that tracking "applied" changes behaviour: none found.

### Resurfacing
Active, spaced recall is supported for learning (Dunlosky); showing highlights again passively is
not, and the best-known product's retention claim is its own. V:
https://docs.readwise.io/readwise/docs/faqs/reviewing-highlights

## Consequences
What this supports for Engram, strongest first: search as the first way in; capture without forced
filing; the raw source kept and every idea pointing into it; one main topic per item with reuse
before invention; a review in which the owner works on the ideas; changes by the model offered as
proposals that can be undone; action steps as items of their own, with an optional if-then form; no
upkeep needed to stay usable. Not supported: graph view as a way to insight, dense multi-tagging,
passive resurfacing, filing by a model without review. The choices drawn from this are in
`2026-12-23-knowledge-from-sources-direction`.

Unknown after this research: whether extracted ideas are reused more than raw notes; whether owners
keep trusting a model's organisation over months; wrong-merge rates; the size at which a catalogue
in the prompt stops working for notes; whether tracking applied advice helps.
