//! The sources of a request: files read side by side into one form each, what they hold before
//! they are added, and their pictures kept aside until the sources are saved.

use super::Engine;
use super::source::{kind_named, source_doc};
use crate::ai::readers::{self, SourceDoc};
use crate::ai::source::{Doc, DocPicture};
use crate::error::{AppError, Result};
use crate::requests::SourcePick;
use crate::taxonomy::Lists;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Pictures of sources that are not saved yet, a folder for each request.
const PICTURES: &str = "source-pictures";

/// A file, or the pasted text: the sources it holds, or why it cannot be read.
#[derive(Debug, Serialize)]
pub struct SourceFile {
    pub file: Option<String>,
    pub sources: Vec<FoundSource>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FoundSource {
    /// Its position in the file.
    pub at: usize,
    pub title: String,
    pub kind: String,
    pub pictures: usize,
    pub sections: Vec<SectionPreview>,
    /// Of a web page: where it is, and the text taken from it, so that it can be read before it is
    /// added.
    pub address: Option<String>,
    pub text: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SectionPreview {
    pub title: String,
    pub words: usize,
    /// Into how many parts it is cut for reading.
    pub parts: usize,
}

/// A source as read, with its pictures still to be kept aside.
pub(crate) struct Gathered {
    pub doc: Doc,
    pictures: Vec<readers::Picture>,
    files: Vec<String>,
}

impl Gathered {
    pub(crate) fn new(
        read: SourceDoc,
        file: Option<&str>,
        title: Option<&str>,
        kind: Option<String>,
        chosen: &[String],
        lists: &Lists,
    ) -> Result<Gathered> {
        let mut read = read;
        let pictures = std::mem::take(&mut read.pictures);
        let address = read.address.take();
        let mut doc = source_doc(read, title, kind, chosen, lists)?;
        doc.addresses.extend(address);
        Ok(Gathered {
            doc,
            pictures,
            files: file.map(str::to_string).into_iter().collect(),
        })
    }

    fn holds_nothing(&self) -> bool {
        self.doc.sections.is_empty()
    }
}

fn file_name(file: &str) -> String {
    Path::new(file)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// The most of a page's text shown before it is added.
const SHOWN_CHARS: usize = 20_000;

/// The text of a page as its preview shows it.
fn shown(sections: &[(String, String)]) -> String {
    let whole = sections
        .iter()
        .map(|(title, text)| match sections.len() {
            1 => text.clone(),
            _ => format!("## {title}\n\n{text}"),
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    match whole.char_indices().nth(SHOWN_CHARS) {
        Some((end, _)) => format!("{}...", &whole[..end]),
        None => whole,
    }
}

/// Reads files side by side; the answers are in the order of the files.
fn read_all(files: &[String]) -> Vec<Result<Vec<SourceDoc>>> {
    std::thread::scope(|scope| {
        let reading: Vec<_> = files
            .iter()
            .map(|file| scope.spawn(move || readers::read_file(Path::new(file))))
            .collect();
        reading
            .into_iter()
            .map(|one| {
                one.join()
                    .unwrap_or_else(|_| Err(AppError::invalid("This file could not be read.")))
            })
            .collect()
    })
}

fn naming(file: &str, e: AppError) -> AppError {
    AppError::new(e.kind, format!("{}: {}", file_name(file), e.message))
}

/// Every source of the given files, each on its own.
pub(crate) fn gather(
    files: &[String],
    title: Option<&str>,
    kind: Option<&str>,
    chosen: &[String],
    lists: &Lists,
) -> Result<Vec<Gathered>> {
    let mut out = Vec::new();
    for (file, read) in files.iter().zip(read_all(files)) {
        let read = read.map_err(|e| naming(file, e))?;
        // A title or a choice of sections is said about one source.
        let one = files.len() == 1 && read.len() == 1;
        for doc in read {
            out.push(Gathered::new(
                doc,
                Some(file),
                title.filter(|_| one),
                kind.map(str::to_string),
                if one { chosen } else { &[] },
                lists,
            )?);
        }
    }
    out.retain(|g| !g.holds_nothing());
    Ok(out)
}

/// The sources chosen in the window.
pub(crate) fn gather_picks(picks: &[SourcePick], lists: &Lists) -> Result<Vec<Gathered>> {
    let mut files: Vec<String> = Vec::new();
    for pick in picks {
        if !files.contains(&pick.file) {
            files.push(pick.file.clone());
        }
    }
    let mut read = Vec::new();
    for (file, docs) in files.iter().zip(read_all(&files)) {
        read.push(docs.map_err(|e| naming(file, e))?);
    }
    picks
        .iter()
        .map(|pick| {
            let doc = files
                .iter()
                .position(|f| *f == pick.file)
                .and_then(|i| read[i].get(pick.at))
                .cloned()
                .ok_or_else(|| {
                    AppError::not_found(format!("{} has changed.", file_name(&pick.file)))
                })?;
            // Cut as the preview showed it, so that the chosen positions still fit; the title and
            // the kind the user gave are put on afterwards.
            let mut one = Gathered::new(doc, Some(&pick.file), None, None, &[], lists)?;
            if let Some(title) = pick
                .title
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
            {
                one.doc.title = title.to_string();
            }
            if let Some(kind) = kind_named(pick.kind.as_deref(), lists)? {
                one.doc.kind = kind;
                one.doc.told = false;
            }
            if let Some(sections) = &pick.sections {
                if sections.is_empty() || sections.iter().any(|&s| s >= one.doc.sections.len()) {
                    return Err(AppError::invalid(format!(
                        "Choose what to read of {}.",
                        one.doc.title
                    )));
                }
                one.doc.read.clone_from(sections);
            }
            Ok(one)
        })
        .collect()
}

/// Puts the parts of one source together, in their order. A part of one section is a section named
/// after the part.
pub(crate) fn join_parts(title: &str, parts: Vec<Gathered>) -> Result<Gathered> {
    let mut parts = parts.into_iter();
    let mut whole = parts
        .next()
        .ok_or_else(|| AppError::invalid("Choose what to add."))?;
    let rest: Vec<Gathered> = parts.collect();
    let all_read = whole.doc.read.is_empty() && rest.iter().all(|p| p.doc.read.is_empty());
    let first = std::mem::take(&mut whole.doc.sections);
    let chosen = std::mem::take(&mut whole.doc.read);
    let mut files = std::mem::take(&mut whole.files);
    let mut addresses = std::mem::take(&mut whole.doc.addresses);
    let name = std::mem::replace(&mut whole.doc.title, title.trim().to_string());
    let pictures = std::mem::take(&mut whole.pictures);
    let mut add = |n: usize, name: String, sections, chosen: Vec<usize>, pictures| {
        let start = whole.doc.sections.len();
        let mut sections: Vec<(String, String)> = sections;
        if let [(title, _)] = sections.as_mut_slice() {
            *title = name;
        }
        for picture in pictures {
            let mut picture: readers::Picture = picture;
            let new = format!("{n}-{}", picture.name);
            for (_, text) in &mut sections {
                *text = text
                    .replace(&format!("![[{}]]", picture.name), &format!("![[{new}]]"))
                    .replace(&format!("![[{}|", picture.name), &format!("![[{new}|"));
            }
            picture.name = new;
            whole.pictures.push(picture);
        }
        if !all_read {
            let every: Vec<usize> = (0..sections.len()).collect();
            let chosen = if chosen.is_empty() { every } else { chosen };
            whole.doc.read.extend(chosen.iter().map(|i| start + i));
        }
        whole.doc.sections.extend(sections);
    };
    add(1, name, first, chosen, pictures);
    for (i, part) in rest.into_iter().enumerate() {
        files.extend(part.files);
        addresses.extend(part.doc.addresses);
        add(
            i + 2,
            part.doc.title,
            part.doc.sections,
            part.doc.read,
            part.pictures,
        );
    }
    files.dedup();
    whole.files = files;
    addresses.dedup();
    whole.doc.addresses = addresses;
    Ok(whole)
}

impl Engine {
    /// What files and a pasted text hold, before they are added.
    pub fn source_preview(
        &self,
        files: &[String],
        text: Option<&str>,
        title: &str,
    ) -> Result<Vec<SourceFile>> {
        let lists = self.lists()?;
        let look = |file: Option<String>, read: Result<Vec<SourceDoc>>| {
            let found = read.and_then(|docs| {
                docs.into_iter()
                    .enumerate()
                    .map(|(at, doc)| {
                        let one = Gathered::new(doc, None, None, None, &[], &lists)?;
                        Ok(FoundSource {
                            at,
                            title: one.doc.title.clone(),
                            kind: one.doc.kind.clone(),
                            pictures: one.pictures.len(),
                            sections: one
                                .doc
                                .sections
                                .iter()
                                .zip(one.doc.parts())
                                .map(|((title, text), parts)| SectionPreview {
                                    title: title.clone(),
                                    words: text.split_whitespace().count(),
                                    parts,
                                })
                                .collect(),
                            text: one.doc.addresses.first().map(|_| shown(&one.doc.sections)),
                            address: one.doc.addresses.first().cloned(),
                        })
                    })
                    .collect::<Result<Vec<_>>>()
            });
            match found {
                Ok(sources) if sources.iter().all(|s| s.sections.is_empty()) => SourceFile {
                    file,
                    sources: Vec::new(),
                    error: Some("No readable text was found in it.".into()),
                },
                Ok(sources) => SourceFile {
                    file,
                    sources,
                    error: None,
                },
                Err(e) => SourceFile {
                    file,
                    sources: Vec::new(),
                    error: Some(e.message),
                },
            }
        };
        let mut out = Vec::new();
        if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
            out.push(look(None, Ok(vec![readers::from_text(title, text)])));
        }
        for (file, read) in files.iter().zip(read_all(files)) {
            out.push(look(Some(file.clone()), read));
        }
        Ok(out)
    }

    /// Puts the pictures of the sources aside, for the review may wait for days.
    pub(super) fn set_aside(&self, id: i64, sources: Vec<Gathered>) -> Result<Vec<Doc>> {
        let folder = self.pictures_of(id);
        let _ = std::fs::remove_dir_all(&folder);
        let mut docs = Vec::new();
        for (i, one) in sources.into_iter().enumerate() {
            let mut doc = one.doc;
            // A pasted text has no file of the user's to name.
            let named = one.files.iter().filter(|f| !self.is_pasted(f));
            let names: Vec<String> = named.map(|f| file_name(f)).collect();
            doc.file = Some(names.join(", ")).filter(|f| !f.is_empty());
            for (n, picture) in one.pictures.into_iter().enumerate() {
                std::fs::create_dir_all(&folder)?;
                // The name comes from the source: only its ending is used on disk.
                let ext = picture.name.rsplit_once('.').map_or("png", |(_, ext)| ext);
                let ext: String = ext.chars().filter(char::is_ascii_alphanumeric).collect();
                let file = folder.join(format!("{i}-{n}.{ext}"));
                std::fs::write(&file, &picture.bytes)?;
                doc.pictures.push(DocPicture {
                    name: picture.name,
                    file,
                });
            }
            docs.push(doc);
        }
        Ok(docs)
    }

    fn pictures_of(&self, id: i64) -> PathBuf {
        self.inner.config_dir.join(PICTURES).join(id.to_string())
    }

    /// Removes what was only kept until the sources were saved: the pictures put aside and the
    /// request's own copies of its files. A file elsewhere on the disk is the user's.
    pub(super) fn clear_aside<'a>(&self, id: i64, files: impl Iterator<Item = &'a String>) {
        let _ = std::fs::remove_dir_all(self.pictures_of(id));
        for file in files.filter(|f| self.is_pasted(f) || self.is_copied(f)) {
            if let Some(folder) = Path::new(file).parent() {
                let _ = std::fs::remove_dir_all(folder);
            }
        }
    }
}
