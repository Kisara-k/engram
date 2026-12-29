//! The writing style test (docs/WRITING.md): the real extraction, an Assistant answer and a
//! briefing on fixed inputs with the guidelines off and on, written side by side with a count of
//! the catalogued marks of machine writing. The live part is ignored; the counter is not.

use crate::ai::model::{Library, Model};
use crate::ai::readers::Section;
use crate::ai::source::{Doc, Entry, Note, Notes, Review, Run};
use crate::changes::{ChangeCtx, JournalLog};
use crate::engine::{Engine, EventSink, SettingsPatch};
use crate::lines::EvidenceKind;
use crate::requests::{NewRequest, State};
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

// ---------------------------------------------------------------------------------------------
// The counter

/// Words and phrases that catalogues of machine writing name (sources in docs/WRITING.md).
const INFLATED: &str = r"(?i)\b(delv\w*|tapestry|testament|crucial\w*|pivotal|leverag\w*|seamless\w*|underscor\w*|showcas\w*|intricat\w*|foster\w*|garner\w*|robust\w*|holistic\w*|realm|landscape|paramount|nuanced|multifaceted|empower\w*|unlock\w*|harness\w*|elevat\w*|transformative|game.chang\w*|cornerstone|vital\w*|profound\w*|vibrant|meticulous\w*|notably|moreover|furthermore|additionally|boasts?|serves as|stands as|unleash\w*|supercharg\w*|compounds?|compounding)\b";
const CONTRAST: &str = r"(?i)(\bnot\b[^.;:?!]{1,60}\bbut\b|\b(?:is|are|was|it)(?:n't|'s not| not)\b[^.;:?!]{1,60}[,;.]\s+(?:it|they|that)(?:'s| is| are)\b|,\s+not\s+\w+|\brather than\b|\bnot (?:just|only|merely|simply)\b)";
const TRIAD: &str =
    r"(?i)(?:\b[\w'-]+(?: [\w'-]+){0,3}), (?:[\w'-]+(?: [\w'-]+){0,3}),? (?:and|or) [\w'-]+";
const SIGNPOST: &str = r"(?i)(\bhere(?:'s| is| are)\b|\bthe (?:key|takeaway|lesson|point|bottom line|upshot|catch) (?:is|here)\b|\bin (?:short|summary|essence|other words)\b|\bit(?:'s| is) worth\b|\bimportantly\b|\bultimately\b|\bat its core\b|\bthat said\b|\bsimply put\b|\bin conclusion\b|\boverall,|\bwhat this means\b|\bthe result\?)";
const REVEAL: &str = r"(?:[A-Za-z\)\]]: [a-z]|\? [A-Z][^.?!]{0,40}\.)";

/// Counts over the prose of one side. A count is of matches, not of sentences.
#[derive(Debug, Default, Clone)]
pub struct Tells {
    pub words: usize,
    pub sentences: usize,
    pub mean: f64,
    pub spread: f64,
    pub long: usize,
    pub inflated: usize,
    pub dashes: usize,
    pub contrast: usize,
    pub triads: usize,
    pub reveals: usize,
    pub signposts: usize,
    pub labels: usize,
}

impl Tells {
    fn all(&self) -> usize {
        self.inflated
            + self.dashes
            + self.contrast
            + self.triads
            + self.reveals
            + self.signposts
            + self.labels
    }

    fn per_thousand(&self, n: usize) -> f64 {
        n as f64 * 1000.0 / self.words.max(1) as f64
    }

    fn row(&self, name: &str) -> String {
        let p = |n| self.per_thousand(n);
        format!(
            "| {name} | {} | {} | {:.1} | {:.1} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} |\n",
            self.words,
            self.sentences,
            self.mean,
            self.spread,
            self.long,
            p(self.inflated),
            p(self.dashes),
            p(self.contrast),
            p(self.triads),
            p(self.reveals),
            p(self.signposts),
            p(self.labels),
            p(self.all()),
        )
    }
}

const HEAD: &str = "| side | words | sentences | mean | spread | over 25 | inflated | em dash | contrast | triad | reveal | signpost | title label | all /1000 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n";

/// Sentences, taken line by line: a title or a step without a full stop is one.
fn sentences(text: &str) -> Vec<&str> {
    let end = Regex::new(r#"[.?!]["')\]]*(\s+|$)"#).unwrap();
    let mut out = Vec::new();
    for line in text.lines() {
        let mut from = 0;
        for found in end.find_iter(line) {
            out.push(&line[from..found.end()]);
            from = found.end();
        }
        out.push(&line[from..]);
    }
    out.into_iter()
        .map(str::trim)
        .filter(|s| s.chars().any(char::is_alphanumeric))
        .collect()
}

/// `prose` is every line the model wrote for the reader, `titles` those of them that are titles.
pub fn count(prose: &[String], titles: &[String]) -> Tells {
    let text = prose.join("\n");
    let found = |pattern: &str| Regex::new(pattern).unwrap().find_iter(&text).count();
    let sentences = sentences(&text);
    let lengths: Vec<f64> = sentences
        .iter()
        .map(|s| s.split_whitespace().count() as f64)
        .collect();
    let n = lengths.len().max(1) as f64;
    let mean = lengths.iter().sum::<f64>() / n;
    let spread = (lengths.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / n).sqrt();
    let label = Regex::new(r"\b[A-Za-z]+(?:-[A-Za-z]+)+\b").unwrap();
    Tells {
        words: text.split_whitespace().count(),
        sentences: sentences.len(),
        mean,
        spread,
        long: lengths.iter().filter(|l| **l > 25.0).count(),
        inflated: found(INFLATED),
        dashes: text.matches(['\u{2014}', '\u{2013}']).count() + text.matches(" -- ").count(),
        contrast: found(CONTRAST),
        triads: found(TRIAD),
        reveals: found(REVEAL),
        signposts: found(SIGNPOST),
        labels: titles.iter().map(|t| label.find_iter(t).count()).sum(),
    }
}

#[test]
fn writing_counter_finds_the_catalogued_marks() {
    let title = "A self-reinforcing loop".to_string();
    let prose = vec![
        title.clone(),
        "It's not luck, it's practice. We must delve into habits, cues, and rewards \u{2014} here's how."
            .to_string(),
    ];
    let tells = count(&prose, &[title]);
    assert_eq!((tells.sentences, tells.inflated, tells.dashes), (3, 1, 1));
    assert_eq!((tells.contrast, tells.triads, tells.signposts), (1, 1, 1));
    assert_eq!(tells.labels, 1);
    let plain = count(
        &["People forget most of a lecture within a week.".into()],
        &[],
    );
    assert_eq!(plain.all(), 0);
}

// ---------------------------------------------------------------------------------------------
// The inputs

/// Written for this test.
const PASSAGE: &str = "I run a small allotment society with 48 plots. Until 2023 we watered by habit: \
most members came every evening in July and soaked their beds. In the summer of 2023 the water bill \
reached 1,900 pounds, and the committee asked me to do something about it.\n\n\
We tried one change on 12 plots. Their holders watered twice a week instead of daily, early in the \
morning, and poured about 10 litres slowly on each square metre. The other plots carried on as before. \
By September the 12 plots had used roughly 40 percent less water. Their holders reported that \
tomatoes split less often, though lettuce in the sandiest bed did badly and had to be resown.\n\n\
My explanation is that a long soak reaches the deeper soil, so roots follow it down and the plant \
copes better with a dry day. A light daily sprinkle wets only the top two or three centimetres, much \
of which evaporates before evening. I have not measured root depth, so treat that part as a guess. \
The county adviser, Ruth Okafor, put it this way when she visited: \"Water the roots, not the air.\"\n\n\
We also spread a 5 centimetre layer of straw around the larger plants. It keeps the soil damp for \
longer, but it can shelter slugs, so check under it each week in wet weather.\n\n\
If you want to try this, pick three beds and keep three as they are. Write down what you pour and \
what you pick for one season before you change the whole plot.";

/// Ideas the second brain already holds, written for this test.
const HELD: [(&str, &str); 6] = [
    (
        "Deep watering twice a week saves water",
        "---\ntype: idea\nimportance: high\ntags: [garden/water]\n---\nA long soak twice a week uses less water than a daily sprinkle. On 12 test plots the saving was about 40 percent.\n\n## Action steps\n\n- Water early in the morning, about 10 litres per square metre. (from the source)\n\n## Evidence\n\n- Figure: about 40 percent less water over one summer.\n",
    ),
    (
        "Straw around plants keeps soil damp",
        "---\ntype: idea\ntags: [garden/water]\n---\nA 5 centimetre layer of straw slows drying. It can also shelter slugs.\n\n## Action steps\n\n- Check under the straw each week in wet weather. (planned)\n",
    ),
    (
        "Charge for what the result is worth",
        "---\ntype: idea\nimportance: high\ntags: [business/pricing]\n---\nA price can follow what the result is worth to the buyer. The hours spent matter less to them.\n\n## Action steps\n\n- Name the outcome before naming the price. (planned)\n- Ask two past clients what the work saved them.\n\n## Evidence\n\n- Study: in one survey of 200 freelancers, those who priced by project earned more per hour than those who billed by the hour.\n",
    ),
    (
        "Hourly billing caps income",
        "---\ntype: idea\ntags: [business/pricing]\n---\nThere are only so many hours in a week, so billing by the hour puts a ceiling on earnings.\n\n## Connections\n\n- Supports: [[Charge for what the result is worth]] (medium)\n",
    ),
    (
        "A raise in price loses fewer clients than expected",
        "---\ntype: idea\ntags: [business/pricing]\n---\nMany who raise prices by 10 percent keep nearly all of their clients. This may not hold where buyers compare prices closely.\n\n## Action steps\n\n- Raise the price for new clients first. (done)\n",
    ),
    (
        "Testing yourself teaches more than rereading",
        "---\ntype: idea\ntags: [learning]\n---\nRecalling something from memory strengthens it more than reading it again.\n",
    ),
];

/// One input of the extraction.
struct Input {
    name: String,
    doc: Doc,
    instruction: String,
}

fn section(title: &str, text: &str) -> Section {
    Section {
        title: title.into(),
        text: text.into(),
    }
}

/// `ENGRAM_WRITING_CHAPTERS` names them as `file.json#index;file.json#index`. Their text goes to
/// the model and to the output folder, never into the repository.
fn inputs(out: &Path) -> Vec<Input> {
    let mut all = vec![(
        "passage".to_string(),
        "Watering an allotment".to_string(),
        PASSAGE.to_string(),
    )];
    let chapters = std::env::var("ENGRAM_WRITING_CHAPTERS").unwrap_or_default();
    for (i, given) in chapters.split(';').filter(|c| !c.is_empty()).enumerate() {
        let (file, at) = given.rsplit_once('#').expect("file.json#index");
        let book: Vec<Value> =
            serde_json::from_str(&std::fs::read_to_string(file).expect("the book file")).unwrap();
        let chapter = &book[at.parse::<usize>().expect("an index")];
        all.push((
            format!("chapter{}", i + 1),
            chapter["title"].as_str().unwrap().to_string(),
            chapter["content"].as_str().unwrap().to_string(),
        ));
    }
    all.into_iter()
        .map(|(name, title, text)| {
            std::fs::write(out.join(format!("source-{name}.txt")), &text).unwrap();
            Input {
                doc: Doc::new(
                    title.clone(),
                    None,
                    "text".into(),
                    vec![section(&title, &text)],
                ),
                name,
                instruction: "Extract the key ideas with examples, action steps and evidence."
                    .into(),
            }
        })
        .collect()
}

/// The notes the extraction is compared with: the held ideas.
struct Held;

impl Held {
    fn at(path: &str) -> Option<Note> {
        let name = path.strip_prefix("Ideas/")?.strip_suffix(".md")?;
        let (name, text) = HELD.iter().find(|(n, _)| *n == name)?;
        Some(Note {
            path: path.to_string(),
            name: name.to_string(),
            excerpt: crate::ai::source::first_sentence(crate::markdown::body(text)),
        })
    }
}

impl Notes for Held {
    fn concepts(&self) -> Vec<String> {
        Vec::new()
    }
    fn similar(&self, _text: &str, _limit: usize) -> Vec<Note> {
        Vec::new()
    }
    fn resolve(&self, name: &str) -> Option<String> {
        let name = name.trim_start_matches("Ideas/").trim_end_matches(".md");
        HELD.iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(n, _)| format!("Ideas/{n}.md"))
    }
    fn catalogue(&self, _terms_of: &str) -> Vec<Entry> {
        HELD.iter()
            .map(|(name, text)| Entry {
                name: name.to_string(),
                line: crate::ai::source::first_sentence(crate::markdown::body(text)),
            })
            .collect()
    }
    fn note(&self, path: &str) -> Option<Note> {
        Held::at(path)
    }
}

// ---------------------------------------------------------------------------------------------
// The run

/// Every line of a review the model wrote for the reader, quoted words left out; and the titles.
fn written(review: &Review) -> (Vec<String>, Vec<String>) {
    let (mut prose, mut titles) = (Vec::new(), Vec::new());
    prose.extend(review.sections.iter().map(|s| s.summary.clone()));
    for idea in &review.ideas {
        titles.push(idea.title.clone());
        prose.push(idea.title.clone());
        prose.push(idea.body.clone());
        prose.extend(idea.examples.clone());
        prose.extend(idea.actions.iter().map(|a| a.text.clone()));
        prose.extend(
            idea.evidence
                .iter()
                .filter(|e| e.kind != EvidenceKind::Quote)
                .map(|e| e.text.clone()),
        );
        prose.push(idea.reason.clone());
    }
    prose.extend(review.concepts.iter().map(|c| c.definition.clone()));
    prose.retain(|p| !p.trim().is_empty());
    (prose, titles)
}

/// Numbers in the written text that the source does not hold as written.
fn strange_numbers(prose: &[String], source: &str) -> Vec<String> {
    let number = Regex::new(r"\d+(?:[.,]\d+)*").unwrap();
    let held: Vec<&str> = number.find_iter(source).map(|m| m.as_str()).collect();
    let mut strange: Vec<String> = prose
        .iter()
        .flat_map(|p| number.find_iter(p))
        .map(|m| m.as_str().to_string())
        .filter(|n| !held.contains(&n.as_str()))
        .collect();
    strange.dedup();
    strange
}

/// A review as a reader would see it.
fn laid_out(review: &Review) -> String {
    let mut out = String::new();
    for section in &review.sections {
        out.push_str(&format!("Summary: {}\n\n", section.summary));
        if let Some(error) = &section.error {
            out.push_str(&format!("ERROR: {error}\n\n"));
        }
    }
    for idea in &review.ideas {
        out.push_str(&format!("## {}\n\n{}\n\n", idea.title, idea.body));
        for example in &idea.examples {
            out.push_str(&format!("- Example: {example}\n"));
        }
        for step in &idea.actions {
            out.push_str(&format!("- Step: {}\n", step.text));
        }
        for cite in &idea.evidence {
            out.push_str(&format!("- Evidence ({:?}): {}\n", cite.kind, cite.text));
        }
        out.push_str(&format!("- Reason: {}\n\n", idea.reason));
    }
    for concept in &review.concepts {
        out.push_str(&format!("- {}: {}\n", concept.name, concept.definition));
    }
    out
}

struct Quiet;

impl EventSink for Quiet {
    fn emit(&self, _name: &str, _payload: Value) {}
}

/// An Assistant request over the held ideas, and its answer.
async fn assistant(model: Arc<dyn Model>, style: &str, text: &str) -> String {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let vault = dirs[1].path();
    std::fs::create_dir_all(vault.join("Ideas")).unwrap();
    for (name, note) in HELD {
        std::fs::write(vault.join(format!("Ideas/{name}.md")), note).unwrap();
    }
    let log = Arc::new(JournalLog::new(dirs[0].path().into()));
    let engine = Engine::new(dirs[0].path().into(), "test", Arc::new(Quiet), log).with_model(model);
    engine
        .vault_open(&ChangeCtx::user("Open"), vault.to_str().unwrap())
        .await
        .unwrap();
    let patch = SettingsPatch {
        writing_style: Some(style.into()),
        ..SettingsPatch::default()
    };
    engine
        .settings_set(&ChangeCtx::user("Change settings"), patch)
        .unwrap();
    engine.start_requests();
    let id = engine
        .request_submit(NewRequest {
            text: text.into(),
            ..NewRequest::default()
        })
        .unwrap()
        .id;
    let view = loop {
        let view = engine.request_get(id).unwrap();
        if !matches!(view.state, State::Waiting | State::Running) {
            break view;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    engine.stop_requests().await;
    let mut said: Vec<String> = view.answer.into_iter().chain(view.summary).collect();
    if said.is_empty() {
        said.push(format!("NO ANSWER: {:?} {:?}", view.state, view.error));
    }
    said.join("\n\n")
}

/// Live. `ENGRAM_LIVE_SHARED` is a folder whose `models/models.json` chooses the model,
/// `ENGRAM_WRITING_OUT` a scratch folder for the outputs, `ENGRAM_WRITING_CHAPTERS` the chapters.
/// `cargo test live_writing_style -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "live: needs a model; see the comment"]
async fn live_writing_style() {
    struct NoKeys;
    impl agent_kit::models::SecretStore for NoKeys {
        fn get(&self, _: &str) -> agent_kit::models::Result<Option<String>> {
            Ok(None)
        }
        fn set(&self, _: &str, _: &str) -> agent_kit::models::Result<()> {
            Ok(())
        }
        fn delete(&self, _: &str) -> agent_kit::models::Result<()> {
            Ok(())
        }
    }
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let out = PathBuf::from(var("ENGRAM_WRITING_OUT"));
    std::fs::create_dir_all(&out).unwrap();
    let model: Arc<dyn Model> = Arc::new(Library::with(
        var("ENGRAM_LIVE_SHARED").into(),
        Arc::new(NoKeys),
    ));
    let mut table = String::from(HEAD);
    for (side, style) in [("off", ""), ("on", crate::ai::writing::DEFAULT_STYLE)] {
        let (mut prose, mut titles) = (Vec::new(), Vec::new());
        for input in inputs(&out) {
            let cancel = CancellationToken::new();
            let run = Run {
                model: model.as_ref(),
                lists: &Default::default(),
                notes: &Held,
                preset: None,
                cancel: &cancel,
                progress: &|_| {},
                style,
                depth: Default::default(),
                parts: Default::default(),
                keep_part: &|_, _| {},
            };
            let review = run
                .review(std::slice::from_ref(&input.doc), &input.instruction)
                .await
                .unwrap();
            let (lines, heads) = written(&review);
            let source: String = input.doc.sections.iter().map(|s| s.1.as_str()).collect();
            let strange = strange_numbers(&lines, &source);
            std::fs::write(
                out.join(format!("{side}-{}.md", input.name)),
                format!(
                    "{}\n\nNumbers not in the source as written: {strange:?}\n",
                    laid_out(&review)
                ),
            )
            .unwrap();
            println!("{side} {}: {} ideas", input.name, review.ideas.len());
            prose.extend(lines);
            titles.extend(heads);
        }
        for (name, text) in [
            (
                "answer",
                "What do my notes say about how to set a price? Answer in a few paragraphs.",
            ),
            (
                "briefing",
                "Give me a briefing on watering the garden: what I know, what to do and what is uncertain.",
            ),
        ] {
            let said = assistant(model.clone(), style, text).await;
            std::fs::write(out.join(format!("{side}-{name}.md")), &said).unwrap();
            println!("{side} {name} done");
            prose.extend(said.lines().map(str::to_string));
        }
        std::fs::write(out.join(format!("{side}-prose.txt")), prose.join("\n")).unwrap();
        table.push_str(&count(&prose, &titles).row(side));
    }
    std::fs::write(out.join("table.md"), &table).unwrap();
    println!("{table}");
}
