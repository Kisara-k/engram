//! The proposal-and-apply writer that "Add a source" (`ai::source`) replaced. Compiled for tests
//! only, because two `engine_ingest_*` tests in `engine/tests.rs` still drive it. Delete this file,
//! `engine/ingest.rs` and those tests together.

use crate::ai::readers::Section;
use crate::ai::source::append_under_heading;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::markdown::{self, FmValue};
use crate::notes::{Workspace, Written};
use crate::vault;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Idea {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub quote: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub concepts: Vec<String>,
    #[serde(default)]
    pub related: Vec<String>,
    #[serde(default = "yes")]
    pub accepted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConceptDef {
    pub name: String,
    #[serde(default)]
    pub definition: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SectionResult {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub ideas: Vec<Idea>,
    #[serde(default)]
    pub concepts: Vec<ConceptDef>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proposal {
    pub title: String,
    #[serde(default)]
    pub author: Option<String>,
    pub kind: String,
    pub sections: Vec<SectionResult>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ApplyReport {
    pub source: String,
    pub ideas: Vec<String>,
    pub concepts_created: Vec<String>,
    pub concepts_updated: Vec<String>,
}

fn wikilinks(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("[[{n}]]"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Writes the accepted part of a proposal. Every path is allocated before any link is rendered, so
/// links always use final names. A run that fails moves the files it created to the trash and puts
/// back the text of the notes it appended to.
pub fn apply(
    ws: &mut Workspace,
    ctx: &ChangeCtx,
    sections_text: &[Section],
    proposal: &Proposal,
    date: &str,
) -> Result<ApplyReport> {
    let source_stem = vault::sanitize_name(&proposal.title);
    let source_path = format!("Sources/{source_stem}.md");
    let text_stem = format!("{source_stem} (text)");
    let text_path = format!("Sources/text/{text_stem}.md");
    let source_exists = ws.vault.exists(&source_path);
    // A bare name is used unless another note already answers to it.
    let source_link = match ws.index.resolve(&source_stem, "Ideas/x.md") {
        Some(p) if p != source_path => format!("Sources/{source_stem}"),
        _ => source_stem.clone(),
    };

    let sections: Vec<&SectionResult> = proposal
        .sections
        .iter()
        .filter(|s| s.error.is_none())
        .collect();
    let accepted: Vec<(&SectionResult, &Idea)> = sections
        .iter()
        .flat_map(|s| {
            s.ideas
                .iter()
                .filter(|i| i.accepted && !i.title.trim().is_empty())
                .map(move |i| (*s, i))
        })
        .collect();
    if accepted.is_empty() && sections.iter().all(|s| s.summary.trim().is_empty()) {
        return Err(AppError::invalid("There is nothing accepted to write."));
    }

    // 1. Allocate idea paths: a name no note in the vault answers to.
    let mut taken: HashSet<String> = HashSet::new();
    let mut idea_names: Vec<String> = Vec::new();
    for (_, idea) in &accepted {
        let base = vault::sanitize_name(&idea.title);
        let mut name = base.clone();
        let mut n = 2;
        while taken.contains(&name.to_lowercase())
            || ws.index.resolve(&name, "Ideas/x.md").is_some()
            || ws.vault.exists(&format!("Ideas/{name}.md"))
        {
            name = format!("{base} {n}");
            n += 1;
        }
        taken.insert(name.to_lowercase());
        idea_names.push(name);
    }
    let new_idea_by_title: HashMap<String, String> = accepted
        .iter()
        .zip(&idea_names)
        .map(|((_, idea), name)| (idea.title.to_lowercase(), name.clone()))
        .collect();

    // 2. Decide each concept: an existing note, one of the new ideas, or a new concept note.
    let definitions: HashMap<String, String> = sections
        .iter()
        .flat_map(|s| s.concepts.iter())
        .map(|c| {
            (
                vault::sanitize_name(&c.name).to_lowercase(),
                c.definition.clone(),
            )
        })
        .collect();
    let mut concept_link: HashMap<String, String> = HashMap::new();
    let mut new_concepts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut existing_concepts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut idea_concepts: Vec<Vec<String>> = Vec::new();
    for ((_, idea), idea_name) in accepted.iter().zip(&idea_names) {
        let mut links = Vec::new();
        for raw in &idea.concepts {
            let name = vault::sanitize_name(raw);
            let key = name.to_lowercase();
            if key == idea_name.to_lowercase() || name == "Untitled" {
                continue;
            }
            let link = match concept_link.get(&key) {
                Some(link) => link.clone(),
                None => {
                    let link = if let Some(path) = ws.index.resolve(&name, "Concepts/x.md") {
                        ws.index.link_text_for(&path, "Ideas/x.md")
                    } else if let Some(idea) = taken
                        .get(&key)
                        .and(new_idea_by_title.values().find(|n| n.to_lowercase() == key))
                    {
                        idea.clone()
                    } else {
                        new_concepts.insert(name.clone(), Vec::new());
                        name.clone()
                    };
                    concept_link.insert(key.clone(), link.clone());
                    link
                }
            };
            if let Some(ideas) = new_concepts.get_mut(&name) {
                ideas.push(idea_name.clone());
            } else if let Some(path) = ws.index.resolve(&link, "Ideas/x.md")
                && ws.index.get(&path).is_some_and(|r| r.kind == "concept")
            {
                existing_concepts
                    .entry(path)
                    .or_default()
                    .push(idea_name.clone());
            }
            if !links.contains(&link) {
                links.push(link);
            }
        }
        idea_concepts.push(links);
    }

    // 3. Render everything.
    let mut creates: Vec<(String, String)> = Vec::new();
    for (((section, idea), name), concepts) in accepted.iter().zip(&idea_names).zip(&idea_concepts)
    {
        let related: Vec<String> = idea
            .related
            .iter()
            .filter_map(|r| {
                new_idea_by_title
                    .get(&r.to_lowercase())
                    .cloned()
                    .or_else(|| {
                        ws.index
                            .resolve(r, "Ideas/x.md")
                            .map(|p| ws.index.link_text_for(&p, "Ideas/x.md"))
                    })
            })
            .filter(|r| r != name)
            .collect();
        let mut text = markdown::frontmatter(&[
            ("type", FmValue::Scalar("idea".into())),
            ("source", FmValue::Scalar(format!("[[{source_link}]]"))),
            ("created", FmValue::Scalar(date.into())),
            (
                "tags",
                FmValue::List(
                    idea.tags
                        .iter()
                        .map(|t| markdown::clean_tag(t))
                        .filter(|t| !t.is_empty())
                        .collect(),
                ),
            ),
        ]);
        text.push_str(idea.body.trim());
        text.push('\n');
        if let Some(quote) = idea
            .quote
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
        {
            text.push_str(&format!("\n> {}\n", quote.replace('\n', " ")));
        }
        text.push_str("\n## Connections\n");
        let place = if section.title.is_empty() || section.title == proposal.title {
            String::new()
        } else {
            format!(" ({})", section.title)
        };
        text.push_str(&format!("- Source: [[{source_link}]]{place}\n"));
        if !concepts.is_empty() {
            text.push_str(&format!("- Concepts: {}\n", wikilinks(concepts)));
        }
        if !related.is_empty() {
            text.push_str(&format!("- Related: {}\n", wikilinks(&related)));
        }
        creates.push((format!("Ideas/{name}.md"), text));
    }
    for (name, ideas) in &new_concepts {
        let mut text = markdown::frontmatter(&[
            ("type", FmValue::Scalar("concept".into())),
            ("created", FmValue::Scalar(date.into())),
        ]);
        if let Some(definition) = definitions
            .get(&name.to_lowercase())
            .filter(|d| !d.is_empty())
        {
            text.push_str(definition);
            text.push('\n');
        }
        text.push_str("\n## Ideas\n");
        for idea in ideas {
            text.push_str(&format!("- [[{idea}]]\n"));
        }
        creates.push((format!("Concepts/{name}.md"), text));
    }

    let mut source_block = String::new();
    let mut text_block = String::new();
    for section in &sections {
        let ideas: Vec<&String> = accepted
            .iter()
            .zip(&idea_names)
            .filter(|((s, _), _)| std::ptr::eq(*s, *section))
            .map(|(_, n)| n)
            .collect();
        if section.summary.trim().is_empty() && ideas.is_empty() {
            continue;
        }
        source_block.push_str(&format!("\n## {}\n", section.title));
        if !section.summary.trim().is_empty() {
            source_block.push_str(&format!("{}\n", section.summary.trim()));
        }
        if !ideas.is_empty() {
            source_block.push('\n');
            for idea in ideas {
                source_block.push_str(&format!("- [[{idea}]]\n"));
            }
        }
        if let Some(original) = sections_text.iter().find(|s| s.title == section.title) {
            text_block.push_str(&format!(
                "\n## {}\n\n{}\n",
                original.title,
                original.text.trim()
            ));
        }
    }

    // 4. Write: new files first (refusing to clobber), then appends to existing notes, then the log.
    let mut written: Vec<Written> = Vec::new();
    let mut created: Vec<String> = Vec::new();
    let mut report = ApplyReport {
        source: source_path.clone(),
        ..Default::default()
    };
    let outcome = (|| -> Result<()> {
        for (path, content) in &creates {
            written.push(ws.new_file(ctx, path, content)?);
            created.push(path.clone());
        }
        if !text_block.is_empty() {
            if ws.vault.exists(&text_path) {
                written.push(ws.append(ctx, &text_path, &text_block)?);
            } else {
                let head = markdown::frontmatter(&[
                    ("type", FmValue::Scalar("source-text".into())),
                    ("source", FmValue::Scalar(format!("[[{source_link}]]"))),
                ]);
                written.push(ws.new_file(ctx, &text_path, &format!("{head}Extracted text of [[{source_link}]]. Kept for reference and search.\n{text_block}"))?);
                created.push(text_path.clone());
            }
        }
        if source_exists {
            written.push(ws.append(ctx, &source_path, &source_block)?);
        } else {
            let mut head = markdown::frontmatter(&[
                ("type", FmValue::Scalar("source".into())),
                ("kind", FmValue::Scalar(proposal.kind.clone())),
                (
                    "author",
                    FmValue::Scalar(proposal.author.clone().unwrap_or_default()),
                ),
                ("created", FmValue::Scalar(date.into())),
                ("tags", FmValue::List(vec!["source".into()])),
            ]);
            if !text_block.is_empty() {
                head.push_str(&format!("Full text: [[{text_stem}]]\n"));
            }
            written.push(ws.new_file(ctx, &source_path, &format!("{head}{source_block}"))?);
            created.push(source_path.clone());
        }
        for (path, ideas) in &existing_concepts {
            let content = ws.vault.read(path)?;
            let lines: Vec<String> = ideas.iter().map(|i| format!("- [[{i}]]")).collect();
            let text = append_under_heading(&content, "Ideas", &lines);
            written.push(ws.replace_file(ctx, path, &text)?);
        }
        Ok(())
    })();
    if let Err(e) = outcome {
        ws.revert(written);
        return Err(AppError::new(
            e.kind,
            format!(
                "Nothing was added: {} Files already written were moved to the trash.",
                e.message
            ),
        ));
    }

    for path in created.iter().chain(existing_concepts.keys()) {
        ws.index.update_file(&ws.vault, path)?;
    }
    report.ideas = creates
        .iter()
        .filter(|(p, _)| p.starts_with("Ideas/"))
        .map(|(p, _)| p.clone())
        .collect();
    report.concepts_created = creates
        .iter()
        .filter(|(p, _)| p.starts_with("Concepts/"))
        .map(|(p, _)| p.clone())
        .collect();
    report.concepts_updated = existing_concepts.keys().cloned().collect();

    let titles: Vec<&str> = sections
        .iter()
        .map(|s| s.title.as_str())
        .filter(|t| !t.is_empty())
        .collect();
    let mut entry = format!(
        "\n## [{date}] ingest | {}\n- Source note: [[{source_link}]]\n",
        proposal.title
    );
    if !titles.is_empty() {
        entry.push_str(&format!("- Sections: {}\n", titles.join("; ")));
    }
    entry.push_str(&format!(
        "- Added {} ideas and {} concepts\n",
        report.ideas.len(),
        report.concepts_created.len()
    ));
    ws.append(ctx, "log.md", &entry)?;
    Ok(report)
}
