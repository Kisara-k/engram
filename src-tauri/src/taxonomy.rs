//! The lists the owner keeps (R51): the kinds of notes beside the built-in ones, and the types of
//! source. Pure; saved in the settings.

use crate::error::{AppError, Result};
use crate::vault;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Kinds that are always there: adding a source writes the first three, a file without a known
/// `type` is a note, and a board is a file format.
pub const FIXED: [&str; 5] = ["source", "idea", "concept", "note", "board"];
/// Built-in kinds with a page of their own that can be taken off the list and put back.
pub const REMOVABLE: [&str; 2] = ["question", "journal"];
/// Words the app uses for something else.
const TAKEN: [&str; 3] = ["source-text", "missing", "topic"];
/// The type of a source that fits no other.
pub const FALLBACK_TYPE: &str = "article";

/// A kind of note the owner keeps: one of `REMOVABLE`, or their own.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KindDef {
    /// What `type` holds, in lower case.
    pub name: String,
    /// The name of its folder and of its list.
    #[serde(default)]
    pub plural: String,
    /// What the model looks for, in the owner's words. May be empty.
    #[serde(default)]
    pub about: String,
}

impl KindDef {
    /// Whether it is the owner's own, not one Engram knows.
    pub fn is_own(&self) -> bool {
        !REMOVABLE.contains(&self.name.as_str())
    }
}

/// A type of source and how it is to be read.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SourceType {
    pub name: String,
    #[serde(default)]
    pub about: String,
}

/// Both lists, as adding a source reads them.
#[derive(Debug, Clone, Default)]
pub struct Lists {
    pub kinds: Vec<KindDef>,
    pub source_types: Vec<SourceType>,
}

impl Lists {
    pub fn own_kinds(&self) -> impl Iterator<Item = &KindDef> {
        self.kinds.iter().filter(|k| k.is_own())
    }

    pub fn keeps_kind(&self, name: &str) -> bool {
        self.kinds.iter().any(|k| k.name == name)
    }

    pub fn source_type(&self, name: &str) -> Option<&SourceType> {
        let name = name.trim();
        self.source_types
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
    }
}

/// One line per entry for a model: the name and, when there are any, the owner's words.
pub fn listed<'a>(entries: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    entries
        .map(|(name, about)| match about {
            "" => format!("- {name}\n"),
            about => format!("- {name}: {}\n", about.replace('\n', " ")),
        })
        .collect()
}

pub fn default_kinds() -> Vec<KindDef> {
    [("question", "Questions"), ("journal", "Journal")]
        .map(|(name, plural)| KindDef {
            name: name.into(),
            plural: plural.into(),
            about: String::new(),
        })
        .into()
}

pub fn default_source_types() -> Vec<SourceType> {
    [
        (
            "book",
            "This is a chapter of a book. Keep what the author claims that the reader can use: \
             principles, mechanisms, rules for deciding and the cases that show them.",
        ),
        (FALLBACK_TYPE, "This is an article."),
        (
            "transcript",
            "This is a transcript of speech. Ignore filler, repetition, greetings and promotion.",
        ),
        ("conversation", ""),
        ("journal", ""),
        ("note", ""),
    ]
    .map(|(name, about)| SourceType {
        name: name.into(),
        about: about.into(),
    })
    .into()
}

/// A name as it is kept: lower case, single spaces.
fn clean_name(name: &str) -> Result<String> {
    let name = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let fits = name.chars().next().is_some_and(char::is_alphabetic)
        && name.chars().count() <= 40
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || c == '-');
    if !fits {
        return Err(AppError::invalid(
            "A name starts with a letter and holds only letters, digits, spaces and \"-\", at most 40.",
        ));
    }
    Ok(name)
}

/// With its first letter in upper case, as the other folders have it.
fn capital(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn once(seen: &mut HashSet<String>, name: &str) -> Result<()> {
    if seen.insert(name.to_string()) {
        return Ok(());
    }
    Err(AppError::exists(format!("There is already \"{name}\".")))
}

/// The kinds as they are saved, or why they cannot be.
pub fn checked_kinds(kinds: Vec<KindDef>) -> Result<Vec<KindDef>> {
    let mut seen: HashSet<String> = FIXED.map(String::from).into();
    kinds
        .into_iter()
        .map(|kind| {
            let name = clean_name(&kind.name)?;
            if TAKEN.contains(&name.as_str()) {
                return Err(AppError::invalid(format!(
                    "Engram uses \"{name}\" itself. Choose another name."
                )));
            }
            once(&mut seen, &name)?;
            let plural = match kind.plural.trim() {
                "" => format!("{name}s"),
                plural => plural.to_string(),
            };
            Ok(KindDef {
                name,
                plural: capital(&vault::sanitize_name(&plural)),
                about: kind.about.trim().to_string(),
            })
        })
        .collect()
}

/// The types of source as they are saved. The one that fits everything stays.
pub fn checked_source_types(types: Vec<SourceType>) -> Result<Vec<SourceType>> {
    let mut seen = HashSet::new();
    let types: Vec<SourceType> = types
        .into_iter()
        .map(|t| {
            let name = clean_name(&t.name)?;
            once(&mut seen, &name)?;
            Ok(SourceType {
                name,
                about: t.about.trim().to_string(),
            })
        })
        .collect::<Result<_>>()?;
    if !seen.contains(FALLBACK_TYPE) {
        return Err(AppError::invalid(
            "\"article\" stays: a source that fits no other type is one.",
        ));
    }
    Ok(types)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(name: &str) -> KindDef {
        KindDef {
            name: name.into(),
            plural: String::new(),
            about: " x ".into(),
        }
    }

    #[test]
    fn taxonomy_names_are_cleaned_and_built_in_ones_refused() {
        let kept = checked_kinds(vec![kind("  Case   Study "), kind("question")]).unwrap();
        assert_eq!(kept[0].name, "case study");
        assert_eq!(kept[0].plural, "Case studys");
        assert_eq!(kept[0].about, "x");
        assert!(kept[0].is_own() && !kept[1].is_own());
        for name in FIXED
            .iter()
            .chain(&TAKEN)
            .chain(&["", "1st", "a/b", "a: b"])
        {
            assert!(checked_kinds(vec![kind(name)]).is_err(), "{name}");
        }
        assert!(checked_kinds(vec![kind("recipe"), kind("Recipe")]).is_err());
        assert_eq!(checked_kinds(default_kinds()).unwrap(), default_kinds());
    }

    #[test]
    fn taxonomy_a_source_type_can_go_but_the_fallback_stays() {
        let mut types = default_source_types();
        assert_eq!(checked_source_types(types.clone()).unwrap(), types);
        types.retain(|t| t.name != "book");
        assert!(checked_source_types(types.clone()).is_ok());
        types.retain(|t| t.name != FALLBACK_TYPE);
        assert!(checked_source_types(types).is_err());
    }
}
