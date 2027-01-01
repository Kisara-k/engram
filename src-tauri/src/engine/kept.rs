//! A briefing kept as a note: written once from what the notes said, marked as Engram's, and never
//! evidence (`NoteRec::by_engram`). It lists the ideas it rests on, each with a mark of what the
//! idea claimed then, so that later its page can say what is new. Updating only adds: the text,
//! with whatever the owner made of it, stays.

use super::Engine;
use super::athand::{by_words, superseded};
use super::briefing::{About, Standing, build, first_line, source_ideas, topic_ideas};
use crate::ai::ask::question_name;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::index::{Index, NoteRec};
use crate::knowledge::{self, ItemRef};
use crate::library;
use crate::markdown::{self, PropValue, Relation, yaml_scalar};
use crate::notes::{self, Workspace};
use crate::props;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const FOLDER: &str = "Notes";
const RESTS: &str = "Ideas it rests on";
/// What a question may find new by its words.
const BY_WORDS: usize = 40;

/// A sentence of the joined text as the window hands it back, with the paths of its ideas.
#[derive(Debug, Clone, Deserialize)]
pub struct KeptSentence {
    pub text: String,
    pub ideas: Vec<String>,
}

/// What happened to the ideas of a kept briefing since it was written or last updated.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Since {
    pub new: Vec<ItemRef>,
    /// Those that claim something else now, or that a newer idea took the place of.
    pub changed: Vec<ItemRef>,
    /// The names of those that no longer exist.
    pub gone: Vec<String>,
}

impl Since {
    fn is_empty(&self) -> bool {
        self.new.is_empty() && self.changed.is_empty() && self.gone.is_empty()
    }
}

fn text_of<'a>(rec: &'a NoteRec, key: &str) -> Option<&'a str> {
    match rec.prop(key) {
        Some(PropValue::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// What a kept briefing is about; `None` for any other note.
fn about_of(index: &Index, rec: &NoteRec) -> Option<About> {
    if !rec.by_engram() {
        return None;
    }
    let about = text_of(rec, "about")?.trim().to_string();
    match text_of(rec, "briefing")? {
        "topic" => {
            // A renamed topic is renamed in the note's topics.
            let renamed = index.notes_with_tag(&about).is_empty();
            let now = rec.tags.first().filter(|_| renamed);
            Some(About::Topic(now.cloned().unwrap_or(about)))
        }
        "question" => Some(About::Question(about)),
        "source" => {
            let source = index.linked_by(rec, "about")?;
            Some(About::Source(source.path.clone()))
        }
        _ => None,
    }
}

/// The note a briefing was kept as, the first by path.
pub(super) fn kept_as(index: &Index, about: &About) -> Option<ItemRef> {
    let same = |other: About| match (&other, about) {
        (About::Topic(a), About::Topic(b)) | (About::Question(a), About::Question(b)) => {
            a.trim().eq_ignore_ascii_case(b.trim())
        }
        (a, b) => a == b,
    };
    index
        .records()
        .find(|rec| about_of(index, rec).is_some_and(same))
        .map(knowledge::item_ref)
}

/// Stands for what an idea claims: its text before the first heading, and what replaced it.
fn mark(index: &Index, rec: &NoteRec) -> String {
    let body = index.body_of(&rec.path);
    let claim: Vec<&str> = body
        .lines()
        .take_while(|l| !l.trim_start().starts_with('#'))
        .flat_map(str::split_whitespace)
        .collect();
    let newer = rec.link_prop("superseded_by").unwrap_or_default();
    library::hash(&format!("{}\n{newer}", claim.join(" ")))[..8].to_string()
}

fn rests_line(index: &Index, rec: &NoteRec, from: &str) -> String {
    let link = index.link_text_for(&rec.path, from);
    format!("- [[{link}]] %%{}%%", mark(index, rec))
}

/// One line of the list of ideas a kept briefing rests on.
struct Rests {
    /// From 1, in the whole file.
    line: usize,
    name: String,
    path: Option<String>,
    mark: Option<String>,
}

fn rests_of(index: &Index, path: &str, content: &str) -> Vec<Rests> {
    markdown::list_lines_under(content, RESTS)
        .into_iter()
        .filter_map(|(line, text)| {
            let name = markdown::scan_links(text, 0).into_iter().next()?.target;
            let mark = text.split("%%").nth(1).map(|m| m.trim().to_string());
            Some(Rests {
                line,
                path: index.resolve(&name, path),
                name,
                mark,
            })
        })
        .collect()
}

/// Written after `as_of`, a local time. The day an idea was created is in its note; the file's own
/// time, which a later change can move, only decides within that day.
fn newer(rec: &NoteRec, as_of: &str) -> bool {
    let day = as_of.get(..10).unwrap_or(as_of);
    let at = chrono::NaiveDateTime::parse_from_str(as_of, "%Y-%m-%dT%H:%M:%S")
        .ok()
        .and_then(|t| t.and_local_timezone(chrono::Local).earliest())
        .map_or(0, |t| t.timestamp_millis());
    match rec.prop("created") {
        Some(PropValue::Date(created)) if created.as_str() != day => created.as_str() > day,
        // The time is kept to the second.
        _ => rec.ctime >= at + 1000,
    }
}

/// The kept briefing at `path` with its content.
fn kept(ws: &Workspace, path: &str) -> Result<(About, String)> {
    let about = ws.index.get(path).and_then(|r| about_of(&ws.index, r));
    let about = about.ok_or_else(|| AppError::invalid("This note is not a kept briefing."))?;
    Ok((about, ws.vault.read(path)?))
}

fn since(ws: &Workspace, path: &str, about: &About, content: &str) -> Since {
    let index = &ws.index;
    let rests = rests_of(index, path, content);
    // Without its list nothing can be told, and nothing is claimed.
    if rests.is_empty() {
        return Since::default();
    }
    let mut out = Since::default();
    for r in &rests {
        match r.path.as_deref().and_then(|p| index.get(p)) {
            None => out.gone.push(r.name.clone()),
            Some(rec) if r.mark.as_ref().is_some_and(|m| *m != mark(index, rec)) => {
                out.changed.push(knowledge::item_ref(rec));
            }
            Some(_) => {}
        }
    }
    let held: HashSet<&str> = rests.iter().filter_map(|r| r.path.as_deref()).collect();
    let found = match about {
        About::Topic(topic) => topic_ideas(index, topic),
        About::Source(source) => source_ideas(index, source),
        About::Question(question) => {
            let as_of = index.get(path).and_then(|r| match r.prop("as_of") {
                Some(PropValue::DateTime(at) | PropValue::Date(at) | PropValue::Text(at)) => {
                    Some(at.clone())
                }
                _ => None,
            });
            let as_of = as_of.unwrap_or_default();
            let near: HashSet<String> = by_words(index, question, BY_WORDS).into_iter().collect();
            let mut found = index.idea_paths();
            // Which of the older ideas bear on it was judged when it was written.
            found.retain(|p| {
                index.get(p).is_some_and(|r| newer(r, &as_of))
                    && (near.contains(p)
                        || index
                            .ties_of(p)
                            .iter()
                            .any(|t| t.strength.is_some() && held.contains(t.other.path.as_str())))
            });
            found
        }
    };
    out.new = found
        .iter()
        .filter(|p| !held.contains(p.as_str()))
        .filter_map(|p| index.get(p))
        .filter(|r| !superseded(r))
        .map(knowledge::item_ref)
        .collect();
    out
}

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// The whole note.
fn written(
    ws: &Workspace,
    about: &About,
    path: &str,
    paths: &[String],
    text: &[KeptSentence],
) -> Result<String> {
    let index = &ws.index;
    let title = match about {
        About::Topic(t) | About::Question(t) => t.clone(),
        About::Source(p) => crate::vault::stem_of(p).to_string(),
    };
    let brief = build(ws, &title, paths)?;
    let link = |p: &str| format!("[[{}]]", index.link_text_for(p, path));
    let links = |items: &[ItemRef]| -> String {
        let all: Vec<String> = items.iter().map(|i| link(&i.path)).collect();
        all.join(", ")
    };
    let (kind, value) = match about {
        About::Topic(t) => ("topic", yaml_scalar(t)),
        About::Question(q) => ("question", yaml_scalar(q)),
        About::Source(p) => ("source", yaml_scalar(&link(p))),
    };
    let tags = match about {
        About::Topic(t) => yaml_scalar(t),
        _ => String::new(),
    };
    let today = notes::today();
    let mut out = format!(
        "---\ntype: note\nwritten_by: engram\nbriefing: {kind}\nabout: {value}\nas_of: {}\n\
         created: {today}\ntags: [{tags}]\n---\n\
         > Written by Engram on {today} from the ideas listed below. It is not counted as evidence.\n",
        now()
    );
    let mut section = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            out.push_str(&format!("\n## {title}\n\n{}\n", lines.join("\n")));
        }
    };
    let short: Vec<String> = text
        .iter()
        .filter_map(|s| {
            let ideas: Vec<String> = s
                .ideas
                .iter()
                .filter(|p| index.get(p).is_some())
                .map(|p| link(p))
                .collect();
            let said = s.text.split_whitespace().collect::<Vec<_>>().join(" ");
            let (said, end) = match said.strip_suffix(['.', '!', '?']) {
                Some(cut) => (cut.to_string(), said[cut.len()..].to_string()),
                None => (said, String::new()),
            };
            (!ideas.is_empty() && !said.is_empty())
                .then(|| format!("{said} ({}){end}", ideas.join(", ")))
        })
        .collect();
    if !short.is_empty() {
        section("In short", vec![short.join(" ")]);
    }
    let of = |standing: Standing| brief.ideas.iter().filter(move |i| i.standing == standing);
    section(
        "Sources agree",
        of(Standing::Agreed)
            .map(|i| {
                let mut line = format!("- {}: {}", link(&i.idea.path), i.line);
                if !i.with.is_empty() {
                    line.push_str(&format!(" Also: {}.", links(&i.with)));
                }
                format!("{line} Sources: {}.", links(&i.sources))
            })
            .collect(),
    );
    section(
        "Sources disagree",
        brief
            .contradictions
            .iter()
            .map(|c| format!("- {} contradicts {}.", link(&c.from.path), link(&c.to.path)))
            .collect(),
    );
    section(
        "Only one source says",
        of(Standing::Single)
            .map(|i| {
                let line = format!("- {}: {}", link(&i.idea.path), i.line);
                format!("{line} Source: {}.", links(&i.sources))
            })
            .collect(),
    );
    section(
        "Missing or weakly supported",
        of(Standing::Weak)
            .map(|i| {
                let lacks = i.lacks.as_deref().unwrap_or_default();
                format!("- {}: {lacks}", link(&i.idea.path))
            })
            .chain(
                brief
                    .questions
                    .iter()
                    .map(|q| format!("- Open: {}", link(&q.path))),
            )
            .collect(),
    );
    section(
        "What to do",
        brief
            .planned
            .iter()
            .chain(&brief.steps)
            .map(|s| format!("- {} ({})", s.text, link(&s.path)))
            .collect(),
    );
    let mut rests: Vec<&NoteRec> = paths.iter().filter_map(|p| index.get(p)).collect();
    rests.sort_by_cached_key(|r| r.stem.to_lowercase());
    rests.dedup_by(|a, b| a.path == b.path);
    section(
        RESTS,
        rests
            .into_iter()
            .map(|r| rests_line(index, r, path))
            .collect(),
    );
    Ok(out)
}

/// The lines that say what is new, each marked with what it is.
fn added(ws: &Workspace, path: &str, found: &Since, held: &HashSet<&str>) -> Vec<String> {
    let index = &ws.index;
    let link = |p: &str| format!("[[{}]]", index.link_text_for(p, path));
    let mut out = Vec::new();
    for item in &found.new {
        let mut line = format!(
            "- New: {}. {}",
            link(&item.path),
            first_line(ws, &item.path)
        );
        let mut told = HashSet::new();
        for tie in index.ties_of(&item.path) {
            let word = match tie.relation {
                Relation::Supports => "Agrees with",
                Relation::Contradicts => "Contradicts",
                _ => continue,
            };
            let other = tie.other.path.as_str();
            if held.contains(other) && told.insert((word, other)) {
                line.push_str(&format!(" {word} {}.", link(other)));
            }
        }
        out.push(line);
    }
    for item in &found.changed {
        let newer = index
            .get(&item.path)
            .and_then(|r| r.link_prop("superseded_by"));
        out.push(match newer {
            Some(newer) => format!("- Replaced: {}, now [[{newer}]].", link(&item.path)),
            None => format!(
                "- Changed: {}. {}",
                link(&item.path),
                first_line(ws, &item.path)
            ),
        });
    }
    for name in &found.gone {
        out.push(format!("- No longer there: {name}."));
    }
    out
}

/// The note with `lines` added under a heading of the day, before the list of ideas, and that list
/// brought up to date. Every other line stays as it is.
fn updated(
    index: &Index,
    path: &str,
    content: &str,
    found: &Since,
    lines: Vec<String>,
    day: &str,
) -> String {
    let end = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut out: Vec<String> = content.lines().map(str::to_string).collect();
    let rests = rests_of(index, path, content);
    let last = rests.last().map_or(out.len(), |r| r.line);
    // From the bottom up, so that the line numbers above stay right.
    let fresh: Vec<String> = found
        .new
        .iter()
        .filter_map(|i| index.get(&i.path))
        .map(|r| rests_line(index, r, path))
        .collect();
    out.splice(last..last, fresh);
    for r in rests.iter().rev() {
        match r.path.as_deref().and_then(|p| index.get(p)) {
            None => {
                out.remove(r.line - 1);
            }
            Some(rec) => {
                let old = r.mark.as_deref().unwrap_or_default();
                let line = &mut out[r.line - 1];
                if !old.is_empty() {
                    *line =
                        line.replace(&format!("%%{old}%%"), &format!("%%{}%%", mark(index, rec)));
                }
            }
        }
    }
    let is = |line: &str, name: &str| {
        line.starts_with('#')
            && line
                .trim_start_matches('#')
                .trim()
                .eq_ignore_ascii_case(name)
    };
    let list = out.iter().position(|l| is(l, RESTS)).unwrap_or(out.len());
    let heading = format!("Added {day}");
    // A second update on one day goes on under the same heading.
    let before = out[..list].iter().rposition(|l| l.starts_with('#'));
    let mut block = match before {
        Some(at) if is(&out[at], &heading) => {
            let from = out[..list].iter().rposition(|l| !l.trim().is_empty());
            out.drain(from.unwrap_or(at) + 1..list);
            lines
        }
        _ => {
            let mut block = vec![format!("## {heading}"), String::new()];
            block.extend(lines);
            block
        }
    };
    block.push(String::new());
    let list = out.iter().position(|l| is(l, RESTS)).unwrap_or(out.len());
    out.splice(list..list, block);
    out.join(end) + end
}

impl Engine {
    /// Keeps a briefing as a note in `Notes/`, as one request in the history. `text` are the
    /// sentences that join it, when a model wrote some. Returns the note's path.
    pub fn briefing_keep(
        &self,
        ctx: &ChangeCtx,
        about: &About,
        paths: &[String],
        text: &[KeptSentence],
    ) -> Result<String> {
        if paths.is_empty() {
            return Err(AppError::invalid("There is nothing to keep yet."));
        }
        let title = match about {
            About::Topic(t) => t.replace('/', " "),
            About::Question(q) => question_name(q),
            About::Source(p) => crate::vault::stem_of(p).to_string(),
        };
        let base = format!("Briefing on {title}");
        self.grouped(ctx, &format!("Kept \"{base}\""), |ctx| {
            self.write(|ws| {
                let mut name = base.clone();
                let mut n = 2;
                while ws.index.resolve(&name, "Notes/x.md").is_some()
                    || ws.vault.exists(&format!("{FOLDER}/{name}.md"))
                {
                    name = format!("{base} {n}");
                    n += 1;
                }
                let note = written(ws, about, &format!("{FOLDER}/x.md"), paths, text)?;
                ws.create(ctx, FOLDER, &name, &note)
            })
        })
    }

    /// What is new for the kept briefing at `path`.
    pub fn briefing_since(&self, path: &str) -> Result<Since> {
        self.with_ws(|ws| {
            let (about, content) = kept(ws, path)?;
            Ok(since(ws, path, &about, &content))
        })
    }

    /// Adds what is new to a kept briefing, marked with the day. What stands in it is not changed.
    /// Gives the number of the request, `None` when nothing was new.
    pub fn briefing_update(&self, ctx: &ChangeCtx, path: &str) -> Result<Option<i64>> {
        let name = crate::vault::stem_of(path).to_string();
        self.grouped(ctx, &format!("Updated \"{name}\""), |ctx| {
            self.write(|ws| {
                let (about, content) = kept(ws, path)?;
                let found = since(ws, path, &about, &content);
                if found.is_empty() {
                    return Ok(None);
                }
                let rests = rests_of(&ws.index, path, &content);
                let held: HashSet<&str> = rests.iter().filter_map(|r| r.path.as_deref()).collect();
                let lines = added(ws, path, &found, &held);
                let text = updated(&ws.index, path, &content, &found, lines, &notes::today());
                let text = props::set(&text, "as_of", Some(PropValue::DateTime(now())))?;
                ws.replace_file(ctx, path, &text)?;
                ws.index.update_file(&ws.vault, path)?;
                Ok(ctx.request)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::model::{Reply, Scripted};
    use crate::changes::JournalLog;
    use crate::engine::EventSink;
    use serde_json::{Value, json};
    use std::sync::Arc;
    use tempfile::TempDir;

    struct Silent;
    impl EventSink for Silent {
        fn emit(&self, _: &str, _: Value) {}
    }

    struct Brain {
        engine: Engine,
        model: Arc<Scripted>,
        vault: TempDir,
        _config: TempDir,
    }

    const SPACING: &str = "---\ntype: idea\nsource: \"[[Book]]\"\nimportance: high\ncreated: 2026-01-02\ntags: [learning]\n---\n\
        Spread sessions out. More.\n\n## Evidence\n\n- Figure: 40 percent more kept.\n\n## Action steps\n\n- Plan three short sessions.\n\n\
        ## Connections\n\n- Source: [[Book]]\n- Supports: [[Gaps should grow]] (strong)\n";
    const GAPS: &str = "---\ntype: idea\nsource: \"[[Talk]]\"\ncreated: 2026-01-02\ntags: [learning]\n---\nWait longer each time.\n";
    const CRAM: &str = "---\ntype: idea\nsource: \"[[Talk]]\"\ncreated: 2026-01-02\ntags: [learning]\n---\nOne long evening is enough.\n\n\
        ## Connections\n\n- Contradicts: [[Spacing beats cramming]] (strong)\n";
    const MINE: &str = "---\ntype: idea\nsource: \"[[2026-01-01]]\"\ncreated: 2026-01-02\ntags: [learning]\n---\nI learn best before noon.\n";

    impl Brain {
        async fn new(replies: Vec<Result<Reply>>) -> Brain {
            let (vault, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let model = Arc::new(Scripted::with(replies));
            let brain = Brain {
                engine: Engine::new(
                    config.path().into(),
                    "test",
                    Arc::new(Silent),
                    Arc::new(JournalLog::new(config.path().into())),
                )
                .with_model(model.clone()),
                model,
                vault,
                _config: config,
            };
            for (path, text) in [
                (
                    "Sources/Book.md",
                    "---\ntype: source\nauthor: A. Reed\n---\nA book.\n",
                ),
                (
                    "Sources/Talk.md",
                    "---\ntype: source\nauthor: B. Lind\n---\nA talk.\n",
                ),
                (
                    "Journal/2026-01-01.md",
                    "---\ntype: journal\n---\nEarly start.\n",
                ),
                ("Ideas/Spacing beats cramming.md", SPACING),
                ("Ideas/Gaps should grow.md", GAPS),
                ("Ideas/Cramming is enough.md", CRAM),
                ("Ideas/Mornings suit me.md", MINE),
            ] {
                let path = brain.vault.path().join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
            let root = brain.vault.path().to_str().unwrap().to_string();
            brain
                .engine
                .vault_open(&ChangeCtx::user("Open"), &root)
                .await
                .unwrap();
            brain
        }

        fn put(&self, path: &str, text: &str) {
            self.engine
                .write(|ws| {
                    ws.replace_file(&ChangeCtx::user("x"), path, text)?;
                    ws.index.update_file(&ws.vault, path)?;
                    Ok(())
                })
                .unwrap();
        }

        fn read(&self, path: &str) -> String {
            std::fs::read_to_string(self.vault.path().join(path)).unwrap()
        }
    }

    fn names(items: &[ItemRef]) -> Vec<&str> {
        items.iter().map(|i| i.name.as_str()).collect()
    }

    #[tokio::test]
    async fn briefing_tells_agreement_from_one_voice_and_from_none() {
        let b = Brain::new(vec![]).await;
        let brief = b.engine.briefing_topic("learning").unwrap();
        let shown: Vec<_> = brief
            .ideas
            .iter()
            .map(|i| (i.idea.name.as_str(), i.standing, i.independent))
            .collect();
        // The idea that agrees stands with the first and is not listed again.
        assert_eq!(
            shown,
            [
                ("Spacing beats cramming", Standing::Agreed, 2),
                ("Cramming is enough", Standing::Single, 1),
                ("Mornings suit me", Standing::Weak, 0),
            ]
        );
        assert_eq!(names(&brief.ideas[0].with), ["Gaps should grow"]);
        assert_eq!(
            brief.ideas[2].lacks.as_deref(),
            Some("Only your own notes say it.")
        );
        assert_eq!(names(&brief.contradictions[0].from_sources), ["Talk"]);
        assert_eq!(names(&brief.contradictions[0].to_sources), ["Book"]);

        // Two sources by one author are one voice.
        b.put(
            "Sources/Talk.md",
            "---\ntype: source\nauthor: a. reed\n---\nA talk.\n",
        );
        let brief = b.engine.briefing_topic("learning").unwrap();
        assert_eq!(brief.ideas[0].standing, Standing::Single);

        // A newer idea settles a disagreement and the old one is ranked last.
        let old = CRAM.replace(
            "type: idea",
            "type: idea\nimportance: high\nsuperseded_by: \"[[Spacing beats cramming]]\"",
        );
        b.put("Ideas/Cramming is enough.md", &old);
        let brief = b.engine.briefing_topic("learning").unwrap();
        assert!(brief.contradictions.is_empty());
        assert_eq!(brief.ideas.last().unwrap().idea.name, "Cramming is enough");

        let fits = b.engine.briefing_source("Sources/Book.md").unwrap();
        assert_eq!(fits.paths, ["Ideas/Spacing beats cramming.md"]);
    }

    #[tokio::test]
    async fn briefing_keeps_only_sentences_with_an_idea_and_no_made_up_figure() {
        let b = Brain::new(vec![Ok(Reply::Structured(json!({ "sentences": [
            { "text": "Spread sessions keep [[40]] percent more.", "ideas": [1, 99, 1] },
            { "text": "Everyone knows this.", "ideas": [] },
            { "text": "This one names nothing real.", "ideas": [42, 0] },
            { "text": "It takes 17 days.", "ideas": [1] },
        ]})))])
        .await;
        let brief = b.engine.briefing_topic("learning").unwrap();
        let text = b
            .engine
            .briefing_write("learning", &brief.paths)
            .await
            .unwrap();
        assert_eq!(text.len(), 1, "{text:?}");
        assert_eq!(text[0].text, "Spread sessions keep 40 percent more.");
        assert_eq!(names(&text[0].ideas), ["Spacing beats cramming"]);
        let asked = b.model.request_text(0);
        for line in [
            "2 independent sources",
            "contradicts",
            "40 percent more kept",
            "Plan three short sessions",
        ] {
            assert!(asked.contains(line), "{line} in {asked}");
        }
    }

    #[tokio::test]
    async fn briefing_kept_says_what_is_new_and_updating_leaves_the_owners_words() {
        let b = Brain::new(vec![]).await;
        let user = ChangeCtx::user("Keep a briefing");
        let about = About::Topic("learning".into());
        let brief = b.engine.briefing_topic("learning").unwrap();
        assert!(brief.kept.is_none());
        let text = [KeptSentence {
            text: "Spread sessions out.".into(),
            ideas: vec!["Ideas/Spacing beats cramming.md".into()],
        }];
        let path = b
            .engine
            .briefing_keep(&user, &about, &brief.paths, &text)
            .unwrap();
        assert_eq!(path, "Notes/Briefing on learning.md");
        let note = b.read(&path);
        for line in [
            "written_by: engram",
            "Spread sessions out ([[Spacing beats cramming]]).",
            "## Sources agree",
            "- [[Cramming is enough]] contradicts [[Spacing beats cramming]].",
            "- [[Mornings suit me]]: Only your own notes say it.",
            "- Plan three short sessions. ([[Spacing beats cramming]])",
        ] {
            assert!(note.contains(line), "{line} in {note}");
        }
        let kept = b.engine.briefing_topic("learning").unwrap().kept.unwrap();
        assert_eq!(kept.path, path);
        assert!(b.engine.briefing_since(&path).unwrap().is_empty());

        // Never evidence: an idea that names it as its source has none.
        b.put(
            "Ideas/From it.md",
            "---\ntype: idea\nsource: \"[[Briefing on learning]]\"\n---\nX.\n",
        );
        b.engine
            .with_ws(|ws| {
                let rec = ws.index.get("Ideas/From it.md").unwrap();
                assert!(ws.index.sources_of(rec).is_empty());
                Ok(())
            })
            .unwrap();

        // The owner writes in it; an idea gains a step, which is not another claim.
        let mine = b.read(&path).replace(
            "## Sources disagree",
            "I doubt this one.\n\n## Sources disagree",
        );
        b.put(&path, &mine);
        b.put(
            "Ideas/Gaps should grow.md",
            &format!("{GAPS}\n## Action steps\n\n- Keep the date.\n"),
        );
        assert!(b.engine.briefing_since(&path).unwrap().is_empty());

        b.put(
            "Ideas/Naps help.md",
            "---\ntype: idea\nsource: \"[[Book]]\"\ntags: [learning]\n---\nA nap settles it. Yes.\n\n## Connections\n\n- Contradicts: [[Cramming is enough]] (medium)\n",
        );
        b.put(
            "Ideas/Mornings suit me.md",
            &MINE.replace("before noon", "after ten"),
        );
        let since = b.engine.briefing_since(&path).unwrap();
        assert_eq!(names(&since.new), ["Naps help"]);
        assert_eq!(names(&since.changed), ["Mornings suit me"]);

        b.engine.briefing_update(&user, &path).unwrap();
        let note = b.read(&path);
        let day = notes::today();
        assert!(
            note.contains(&format!(
                "## Added {day}\n\n- New: [[Naps help]]. A nap settles it. Contradicts [[Cramming is enough]].\n\
                 - Changed: [[Mornings suit me]]. I learn best after ten.\n\n## Ideas it rests on\n"
            )),
            "{note}"
        );
        for line in mine
            .lines()
            .filter(|l| !l.contains("%%") && !l.starts_with("as_of"))
        {
            assert!(note.contains(line), "{line} in {note}");
        }
        assert!(b.engine.briefing_since(&path).unwrap().is_empty());

        // Again on the same day: under the same heading.
        std::fs::remove_file(b.vault.path().join("Ideas/Naps help.md")).unwrap();
        b.engine
            .with_ws(|ws| ws.index.update_file(&ws.vault, "Ideas/Naps help.md"))
            .unwrap();
        assert_eq!(b.engine.briefing_since(&path).unwrap().gone, ["Naps help"]);
        let added = b.engine.briefing_update(&user, &path).unwrap();
        let again = b.read(&path);
        assert_eq!(again.matches("## Added").count(), 1, "{again}");
        assert!(
            again.contains("after ten.\n- No longer there: Naps help.\n\n## Ideas"),
            "{again}"
        );

        // Each is one request that can be taken back.
        let last = b.engine.history_requests(1).unwrap().remove(0);
        assert_eq!(added, Some(last.id.0));
        assert_eq!(b.engine.briefing_update(&user, &path).unwrap(), None);
        assert_eq!(last.text, "Updated \"Briefing on learning\"");
        b.engine
            .history_undo_request(&ChangeCtx::user("Undo"), last.id.0)
            .unwrap();
        assert_eq!(b.read(&path), note);
    }

    #[tokio::test]
    async fn briefing_kept_on_a_question_offers_only_ideas_written_later() {
        let b = Brain::new(vec![]).await;
        let user = ChangeCtx::user("Keep a briefing");
        let question = "Is cramming enough before an exam?";
        // The model left out an idea that shares the question's words.
        let path = b
            .engine
            .briefing_keep(
                &user,
                &About::Question(question.into()),
                &["Ideas/Spacing beats cramming.md".into()],
                &[],
            )
            .unwrap();
        assert!(b.engine.briefing_since(&path).unwrap().is_empty());
        b.put(
            "Ideas/Cramming before an exam fades.md",
            "---\ntype: idea\ncreated: 2099-01-01\n---\nGone in a week.\n",
        );
        b.put(
            "Ideas/Bread needs time.md",
            "---\ntype: idea\ncreated: 2099-01-01\n---\nLet it rise.\n",
        );
        let since = b.engine.briefing_since(&path).unwrap();
        assert_eq!(names(&since.new), ["Cramming before an exam fades"]);
        let again = b
            .engine
            .briefing_ideas(question, &["Ideas/Spacing beats cramming.md".into()])
            .unwrap();
        assert_eq!(again.kept.unwrap().path, path);
        assert!(
            b.engine
                .briefing_since("Ideas/Bread needs time.md")
                .is_err()
        );
    }
}
