//! Tag changes across every note.

use super::Engine;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::knowledge::{self, ItemRef};
use crate::markdown::{self, PropValue};
use crate::notes::Workspace;
use crate::props;
use serde::Serialize;
use std::collections::HashSet;

/// What a tag rename did.
#[derive(Debug, Serialize)]
pub struct TagRename {
    /// Notes changed.
    pub notes: usize,
    /// The history request holding the changes.
    pub request: i64,
}

/// What a tag rename would do.
#[derive(Debug, Serialize)]
pub struct TagPreview {
    /// The items that would change.
    pub items: Vec<ItemRef>,
    /// The new name is a tag already, so the two become one.
    pub joins: bool,
}

/// The new name as it will be written, without `#`.
pub(super) fn new_name(to: &str) -> Result<&str> {
    let to = to.trim().trim_start_matches('#');
    let level = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    };
    let fits = to.split('/').all(level)
        && !to.starts_with('-')
        && !to.ends_with('-')
        && to.chars().any(|c| c.is_alphabetic() || c == '_');
    if !fits {
        return Err(AppError::invalid(
            "A tag holds letters, digits, \"-\", \"_\" and \"/\" between its levels, and is not \
             only digits.",
        ));
    }
    Ok(to)
}

/// The note with the tag and those below it renamed, in the frontmatter and in the text. A tag the
/// list already has is not listed twice.
pub(super) fn renamed(content: &str, from: &str, to: &str) -> Result<String> {
    let parsed = markdown::parse(content);
    let hit = |tag: &String| markdown::renamed_tag(tag, from, to).is_some();
    let mut out = content.to_string();
    for prop in &parsed.props {
        let PropValue::Tags(items) = &prop.value else {
            continue;
        };
        if !items.iter().any(hit) {
            continue;
        }
        if parsed.broken {
            return Err(AppError::invalid(
                "Its frontmatter is not valid YAML and carries this tag. Correct it in source \
                 mode first.",
            ));
        }
        let mut seen: HashSet<String> = items
            .iter()
            .filter(|t| !hit(t))
            .map(|t| markdown::clean_tag(t))
            .collect();
        let mut new = Vec::new();
        for item in items {
            match markdown::renamed_tag(item, from, to) {
                Some(tag) if seen.insert(markdown::clean_tag(&tag)) => new.push(tag),
                Some(_) => {}
                None => new.push(item.clone()),
            }
        }
        out = props::set(&out, &prop.key, Some(PropValue::Tags(new)))?;
    }
    Ok(markdown::rewrite_body_tags(&out, from, to).unwrap_or(out))
}

/// The new text of every note that has the tag. A note that cannot be changed stops the rename
/// before anything is written.
fn plan(ws: &Workspace, from: &str, to: &str) -> Result<Vec<(String, String)>> {
    let mut planned = Vec::new();
    for path in ws.index.notes_with_tag(from) {
        let content = ws.vault.read(&path)?;
        let new = renamed(&content, from, to).map_err(|e| {
            AppError::invalid(format!("No note was changed. {path}: {}", e.message))
        })?;
        if new != content {
            planned.push((path, new));
        }
    }
    Ok(planned)
}

/// The tag to rename as the index writes it, and its new name.
fn names<'a>(from: &str, to: &'a str) -> Result<(String, &'a str)> {
    let from = markdown::clean_tag(from);
    if from.is_empty() {
        return Err(AppError::invalid("Choose a tag to rename."));
    }
    Ok((from, new_name(to)?))
}

impl Engine {
    /// Renames a tag, and those nested under it, as one request. Renaming to a tag that exists
    /// merges the two.
    pub fn tag_rename(&self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<TagRename> {
        let (from, to) = names(from, to)?;
        let text = format!("Renamed topic #{from} to #{to}");
        self.grouped(ctx, &text, |ctx| {
            Ok(TagRename {
                notes: self.write(|ws| {
                    let planned = plan(ws, &from, to)?;
                    ws.replace_files(ctx, &planned)?;
                    Ok(planned.len())
                })?,
                request: ctx.request.unwrap_or_default(),
            })
        })
    }

    /// What `tag_rename` would do. Nothing is changed.
    pub fn tag_rename_preview(&self, from: &str, to: &str) -> Result<TagPreview> {
        let (from, to) = names(from, to)?;
        self.with_ws(|ws| {
            let new = markdown::clean_tag(to);
            let inside = new == from || new.starts_with(&format!("{from}/"));
            Ok(TagPreview {
                joins: !inside && !ws.index.notes_with_tag(&new).is_empty(),
                items: plan(ws, &from, to)?
                    .iter()
                    .filter_map(|(path, _)| ws.index.get(path))
                    .map(knowledge::item_ref)
                    .collect(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::properties::testing::{Fixture, ctx};

    const NOTES: [(&str, &str); 5] = [
        ("Inline.md", "#a and #a/b, not #ab or `#a`\n```\n#a\n```\n"),
        (
            "Front.md",
            "---\n# keep\ntags:\n  - a\n  - A/b\n  - ab\n---\ntext\n",
        ),
        ("Merge.md", "---\r\ntags: [a, c, x]\r\n---\r\n#c #a\r\n"),
        ("Scalar.md", "---\ntag: a\n---\n"),
        ("Other.md", "---\ntags: [ab]\n---\n`#a`\n"),
    ];

    #[tokio::test]
    async fn tags_rename_changes_every_note_as_one_request_that_undoes_whole() {
        let f = Fixture::new(&NOTES).await;
        let e = &f.engine;
        let done = e.tag_rename(&ctx(), "#a", "#c").unwrap();
        assert_eq!(done.notes, 4);
        assert_eq!(
            f.read("Inline.md"),
            "#c and #c/b, not #ab or `#a`\n```\n#a\n```\n"
        );
        assert_eq!(
            f.read("Front.md"),
            "---\n# keep\ntags:\n  - c\n  - c/b\n  - ab\n---\ntext\n"
        );
        assert_eq!(
            f.read("Merge.md"),
            "---\r\ntags: [c, x]\r\n---\r\n#c #c\r\n"
        );
        assert_eq!(f.read("Scalar.md"), "---\ntag: c\n---\n");
        assert_eq!(f.read("Other.md"), NOTES[4].1);
        assert_eq!(
            f.requests(),
            [(done.request, "Renamed topic #a to #c".to_string(), 4)]
        );
        let tags: Vec<String> = e.tags_tree().unwrap().into_iter().map(|t| t.tag).collect();
        assert_eq!(tags, ["ab", "c", "x"]);

        let outcome = e.history_undo_request(&ctx(), done.request).unwrap();
        assert!(outcome.conflicts.is_empty());
        for (path, content) in NOTES {
            assert_eq!(f.read(path), content, "{path}");
        }
    }

    #[tokio::test]
    async fn tags_a_preview_names_what_the_rename_changes_and_writes_nothing() {
        let f = Fixture::new(&NOTES).await;
        let e = &f.engine;
        let seen = |to: &str| {
            let found = e.tag_rename_preview("a", to).unwrap();
            let names: Vec<String> = found.items.into_iter().map(|i| i.name).collect();
            (
                names.len(),
                names.contains(&"Other".to_string()),
                found.joins,
            )
        };
        assert_eq!(seen("c"), (4, false, true));
        assert_eq!(seen("x/a"), (4, false, false));
        // Below itself nothing is joined, though "a/b" exists.
        assert_eq!(seen("a/b"), (4, false, false));
        assert!(e.tag_rename_preview("a", "two words").is_err());
        assert_eq!(f.changes(), 0);
        assert_eq!(e.tag_rename(&ctx(), "a", "x/a").unwrap().notes, 4);
        assert!(f.read("Inline.md").starts_with("#x/a and #x/a/b, not #ab"));
    }

    #[tokio::test]
    async fn tags_rename_writes_nothing_when_one_note_cannot_change() {
        let broken = "---\ntags: [a]\nt: \"\n---\n";
        let body_only = "---\nt: \"\n---\n#a\n";
        let commented = "---\ntags:\n  - a\n  # why\n  - b\n---\n";
        for stop in [broken, commented] {
            let f = Fixture::new(&[("1.md", "#a\n"), ("2.md", stop)]).await;
            let err = f.engine.tag_rename(&ctx(), "a", "c").unwrap_err();
            assert!(err.message.contains("2.md"), "{}", err.message);
            assert_eq!(f.read("1.md"), "#a\n");
            assert_eq!(f.changes(), 0);
        }
        // Broken frontmatter without the tag is left as it is while the text changes.
        let f = Fixture::new(&[("B.md", body_only)]).await;
        assert_eq!(f.engine.tag_rename(&ctx(), "a", "c").unwrap().notes, 1);
        assert_eq!(f.read("B.md"), "---\nt: \"\n---\n#c\n");
    }

    #[tokio::test]
    async fn tags_rename_refuses_what_is_not_a_tag() {
        let f = Fixture::new(&[("1.md", "#a\n")]).await;
        for to in ["", "#", "two words", "a//b", "/a", "a/", "12", "-a", "c++"] {
            let err = f.engine.tag_rename(&ctx(), "a", to).unwrap_err();
            assert_eq!(err.kind, "invalid", "{to}");
        }
        assert!(f.engine.tag_rename(&ctx(), "#", "c").is_err());
        assert_eq!(f.engine.tag_rename(&ctx(), "a", "a").unwrap().notes, 0);
        assert_eq!(f.engine.tag_rename(&ctx(), "none", "c").unwrap().notes, 0);
        assert_eq!(f.changes(), 0);
        // A new casing is a change of the text.
        assert_eq!(f.engine.tag_rename(&ctx(), "a", "A").unwrap().notes, 1);
        assert_eq!(f.read("1.md"), "#A\n");
    }
}
