# Writing style

One set of guidelines for every text Engram writes for the owner to read (R52, AC60), whichever
model the preset runs. They are the setting `writing_style`; the built-in text is
`DEFAULT_STYLE` in `src-tauri/src/ai/writing.rs`, which is the authority. It is copied below.

## The built-in guidelines

```text
Write for one intelligent reader who does not know the subject and may read this months later, without the source. Use the words a careful person would use to explain it aloud.

- Name who or what does something and use a plain verb: "people forget", not "forgetting occurs".
- Use the short, common word. Keep the source's own technical term and say what it means the first time. Do not make up terms, labels or hyphenated nicknames: describe the thing.
- One main idea to a sentence, mostly under 20 words, with the lengths varied.
- Start with the point. State the idea itself and say who said it only when that matters.
- Be literal: give the thing or an example in place of a metaphor.
- Keep meaning, numbers, names and conditions exactly, including "may", "some" and "in one study". Claim no more than the source does.
- A title states the claim in a short plain sentence.
- An action step says what to do, concretely enough to act on. Add when or how only if the source does.

Leave out what makes writing sound produced: denying a view only to replace it ("not X but Y", "X, not Y"); groups of three chosen for rhythm; a colon or question that stages a reveal; openers that announce and closers that sum up or praise; words that inflate importance or sound impressive; em dashes (use a full stop, comma or brackets).

Examples of the manner:
Before: "Sleep serves as a crucial cornerstone of memory, underscoring its pivotal role in learning."
After: "Sleep helps the brain keep what it learned during the day."
Before: "It's not about working harder, it's about harnessing the power of deep focus."
After: "You get more done by working on one thing without interruption than by working longer."
Before: "Leverage a proactive feedback-gathering cadence with customers."
After: "Ask your customers at regular times what is not working for them."

Before you answer, reread as that reader. If you would not say it that way to a friend, say it plainly.
```

In a prompt they follow the task's own instructions, after a fixed preamble (`guided`): quoted
words, the names of notes, topics, tags, concepts and settings, and the answer form stay as asked;
a quotation is the quoted words, not a description of them; ids of the request are never mentioned;
what the reader asks for comes first; the examples show a manner and are not to be reused.

Quotations are also kept in code: when the words a model gives as a quotation are not in the source,
the words it said the evidence rests on take their place, and without those it is shown as a
reference (`Doc::find_passages`).

## Where they apply

Extraction (summary, titles, explanations, examples, action steps, evidence wording, concept
definitions), the comparison with the notes (its reasons), the Assistant (answers and the notes it
writes), a decision's points, a plan's draft, the title of a passage, connection suggestions and upkeep
reasons. The shortlist and the
request behind a question's briefing answer with names, ids and search words only, so they get none.
The lists of a briefing are the notes' own words: the guidelines shaped those words when they were
written and do not rewrite them. Its short text and the question for an idea kept in mind are written
by the model without the guidelines so far (R52 asks for them).

## Why each rule is there

Grades: **measured** (a study of text or models), **vendor** (a model maker's guidance, not
independently tested), **guide** (a style authority's advice), **field** (a community catalogue of
observed patterns).

| Rule | Source | Grade |
|---|---|---|
| Describe the reader; say why and for whom | [Anthropic][a] ("add context"), [OpenAI][o] (audience and purpose), Pinker's curse of knowledge ([summary][p]) | vendor, guide |
| Say what to do, not only what to avoid; give examples | [Anthropic][a], [Google][g] (examples; too many overfit) | vendor |
| Few banned words are named | A named word can prime it ([Rana 2026][r], one 7B model, one-word answers) | measured, weak |
| Who does what, with a plain verb; short common words | [Orwell][or], [Gopen and Swan][gs] ("state actions in verbs") | guide |
| One idea to a sentence, mostly under 20 words, lengths varied | [digital.gov][d]; 25 words is GOV.UK's limit as [reported][rw] | guide |
| Start with the point; no announcing openers or summing-up closers | [digital.gov][d], [Wikipedia][w] | guide, field |
| No metaphor or flourish | [Orwell][or], Anthropic on [mannered prose][m] | guide, vendor |
| No "not X but Y", triads for rhythm, staged reveals, inflated words, em dashes; no "serves as" | [Wikipedia][w]; inflated style words rose sharply in abstracts after 2023 ([Kobak][k]) | field, measured |
| No invented terms or labels | The owner's words; Pinker | guide |
| Keep meaning, numbers, conditions; claim no more | R43, R50 | project |
| Reread as the reader | Pinker's remedy (imagine the reader) | guide |

Instruction-tuned models differ from human writers in grammar and rhetoric, more than base models
do ([Reinhart][re], measured), so asking is needed; it does not promise human prose. No study was
found for the common claim that a banned-word list makes a model switch to the next cliché.
Strunk and White and plainlanguage.gov's own pages were not read.

[a]: https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices
[m]: https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-fable-5-1
[o]: https://developers.openai.com/api/docs/guides/prompt-guidance.md
[g]: https://aistudio.google.com/docs/prompting-strategies
[w]: https://en.wikipedia.org/wiki/Wikipedia:Signs_of_AI_writing
[k]: https://arxiv.org/abs/2406.07016
[re]: https://arxiv.org/abs/2410.16107
[r]: https://arxiv.org/html/2601.08070v1
[or]: https://www.orwellfoundation.com/the-orwell-foundation/orwell/essays-and-other-works/politics-and-the-english-language/
[gs]: https://www.cs.tufts.edu/~nr/cs257/archive/george-gopen/sci.html
[p]: https://www.psychologicalscience.org/observer/the-curse-of-knowledge-pinker-describes-a-key-cause-of-bad-writing
[d]: https://digital.gov/guides/plain-language/writing/clear-short
[rw]: https://readabilityguidelines.myxwiki.org/xwiki/bin/view/Plain%20English/Simple%20sentences/

## Changing them

The Assistant ("write shorter from now on": it replaces the whole text), the connection's `settings`
function (key `writing_style`), or `settings_set` from the window with `writing_style`. An empty text
switches them off; `default` restores the built-in ones. At most 6,000 characters. Each change is in
History and can be undone. The next request uses it. The Settings screen has no field for it yet.

To change the built-in text, edit `DEFAULT_STYLE` (under 350 words, general, not fitted to the test
inputs), run `cargo test writing` and the writing test, and copy the text here.

## The writing test

`src-tauri/src/ai/writing_live.rs` runs the real extraction on a passage written for it and on two
book chapters, then an Assistant answer and an Assistant briefing on fixed notes, with the guidelines
off and on. It writes each output to a scratch folder with a table of marks per 1,000 words and
sentence lengths. The counter is a set of patterns: it also counts plain uses (a real list of three,
an ordinary "not", a source's own "leverage"), so compare sides, and read the outputs.

Make a folder holding `models/models.json` whose presets name the model (a copy of the dev profile's
file), then in PowerShell, outside the repository for every path but the last:

```powershell
$env:ENGRAM_LIVE_SHARED = "<folder>"
$env:ENGRAM_WRITING_OUT = "<scratch folder>"
$env:ENGRAM_WRITING_CHAPTERS = "<book>.json#<chapter index>;<book>.json#<chapter index>"
cargo test --manifest-path src-tauri/Cargo.toml --lib live_writing_style -- --ignored --nocapture
```

Book text goes to the model and the scratch folder only, never into the repository.
