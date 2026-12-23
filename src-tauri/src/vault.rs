//! The vault folder: safe relative paths and file operations. Knows nothing of Markdown.
//!
//! Two write primitives, never mixed up: `write` replaces a file atomically (saves), while
//! `create_new`, `rename` and `trash` refuse to clobber an existing file.

use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const TRASH: &str = ".trash";
const TEMP_PREFIX: &str = ".~engram-";

#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    pub mtime: i64,
    pub ctime: i64,
}

/// The kinds of file the vault shows as content of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Note,
    Canvas,
}

impl ItemKind {
    /// The file extension, without the dot.
    pub fn ext(self) -> &'static str {
        match self {
            ItemKind::Note => "md",
            ItemKind::Canvas => "canvas",
        }
    }
}

/// Normalizes a vault-relative path to forward slashes and rejects anything that could leave the vault.
pub fn normalize_rel(rel: &str) -> Result<String> {
    let rel = rel.trim().replace('\\', "/");
    let escape = || AppError::invalid(format!("\"{rel}\" is not a path inside your second brain."));
    if rel.is_empty() || rel.starts_with('/') || rel.contains(':') || rel.contains('\0') {
        return Err(escape());
    }
    let mut parts = Vec::new();
    for part in rel.split('/') {
        match part {
            "" | "." => continue,
            ".." => return Err(escape()),
            p if p.ends_with('.') || p.ends_with(' ') || p.starts_with(' ') => return Err(escape()),
            p => parts.push(p),
        }
    }
    if parts.is_empty() {
        return Err(escape());
    }
    Ok(parts.join("/"))
}

/// Turns a title into a file name stem that is valid on Windows and in a wikilink.
pub fn sanitize_name(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']' => {
                out.push(' ')
            }
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    let mut name = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.chars().count() > 120 {
        name = name
            .chars()
            .take(120)
            .collect::<String>()
            .trim()
            .to_string();
    }
    let name = name.trim_matches(|c| c == '.' || c == ' ').to_string();
    let upper = name.to_uppercase();
    let base = upper.split('.').next().unwrap_or("");
    let reserved = matches!(base, "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    if name.is_empty() {
        "Untitled".to_string()
    } else if reserved {
        format!("{name} note")
    } else {
        name
    }
}

pub fn stem_of(rel: &str) -> &str {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    file.strip_suffix(".md").unwrap_or(file)
}

pub fn folder_of(rel: &str) -> &str {
    rel.rfind('/').map(|i| &rel[..i]).unwrap_or("")
}

fn hidden(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// What a path is by its extension, whatever folder it is in.
pub fn item_kind(rel: &str) -> Option<ItemKind> {
    let (_, ext) = rel.rsplit_once('.')?;
    [ItemKind::Note, ItemKind::Canvas]
        .into_iter()
        .find(|k| ext.eq_ignore_ascii_case(k.ext()))
}

/// The SHA-256 of a file's bytes, as hex.
pub fn hash_of(path: &Path) -> Result<String> {
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hasher)?;
    Ok(crate::library::hex(&hasher.finalize()))
}

/// The file name of an item without its extension.
pub fn name_of(rel: &str) -> &str {
    let file = rel.rsplit('/').next().unwrap_or(rel);
    match (item_kind(file), file.rsplit_once('.')) {
        (Some(_), Some((name, _))) => name,
        _ => file,
    }
}

/// True for a note or canvas file outside hidden folders and outside the library's originals,
/// which are kept as they came.
pub fn is_item_path(rel: &str) -> bool {
    item_kind(rel).is_some() && !rel.split('/').any(hidden) && !is_original(rel)
}

fn is_original(rel: &str) -> bool {
    let prefix = crate::library::ORIGINALS.len();
    rel.len() > prefix
        && rel.as_bytes()[prefix] == b'/'
        && rel.as_bytes()[..prefix].eq_ignore_ascii_case(crate::library::ORIGINALS.as_bytes())
}

/// True for a path the note index should hold: a Markdown file outside hidden folders.
pub fn is_note_path(rel: &str) -> bool {
    is_item_path(rel) && item_kind(rel) == Some(ItemKind::Note)
}

impl Vault {
    pub fn open(root: &Path) -> Result<Vault> {
        if !root.is_dir() {
            return Err(AppError::not_found(format!(
                "The folder {} does not exist.",
                root.display()
            )));
        }
        let vault = Vault {
            root: root.to_path_buf(),
        };
        vault.clean_temp_files(&vault.root.clone());
        Ok(vault)
    }

    /// Creates the folder (it may exist) and, when it is empty, the starter folders and the welcome
    /// note. Hidden files and folders do not count: another program's settings are not content.
    pub fn create(root: &Path) -> Result<Vault> {
        fs::create_dir_all(root)?;
        let vault = Vault::open(root)?;
        let mut empty = true;
        for entry in fs::read_dir(root)? {
            empty &= hidden(&entry?.file_name().to_string_lossy());
        }
        if empty {
            for dir in STARTER_FOLDERS {
                fs::create_dir_all(root.join(dir))?;
            }
            vault.create_new("Welcome.md", WELCOME)?;
            vault.create_new(
                "log.md",
                "# Log\n\nAppend-only record of what was added to your second brain.\n",
            )?;
        }
        Ok(vault)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn abs(&self, rel: &str) -> Result<PathBuf> {
        let rel = normalize_rel(rel)?;
        let path = self
            .root
            .join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        // A junction or symlink inside the vault must not lead outside it.
        let mut probe = path.as_path();
        while !probe.exists() {
            match probe.parent() {
                Some(p) => probe = p,
                None => break,
            }
        }
        if let (Ok(real), Ok(root)) = (probe.canonicalize(), self.root.canonicalize())
            && !real.starts_with(&root)
        {
            return Err(AppError::invalid(format!(
                "\"{rel}\" leads outside your second brain."
            )));
        }
        Ok(path)
    }

    /// Vault-relative form of an absolute path, if it is inside the vault.
    pub fn rel(&self, abs: &Path) -> Option<String> {
        let rel = abs.strip_prefix(&self.root).ok()?;
        let s = rel.to_string_lossy().replace('\\', "/");
        if s.is_empty() { None } else { Some(s) }
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.abs(rel).map(|p| p.exists()).unwrap_or(false)
    }

    pub fn read(&self, rel: &str) -> Result<String> {
        let path = self.abs(rel)?;
        let bytes = fs::read(&path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::not_found(format!("{rel} no longer exists."))
            } else {
                e.into()
            }
        })?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Replaces the file's content atomically: a temp file in the same folder, then a rename over it.
    pub fn write(&self, rel: &str, content: &str) -> Result<()> {
        let path = self.abs(rel)?;
        let dir = path.parent().unwrap_or(&self.root);
        fs::create_dir_all(dir)?;
        let temp = dir.join(format!("{TEMP_PREFIX}{}.tmp", std::process::id()));
        {
            let mut file = fs::File::create(&temp)?;
            file.write_all(content.as_bytes())?;
            file.sync_all()?;
        }
        retry(|| fs::rename(&temp, &path)).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })?;
        Ok(())
    }

    /// Creates a file that must not exist yet.
    pub fn create_new(&self, rel: &str, content: &str) -> Result<()> {
        let path = self.abs(rel)?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    AppError::exists(format!("{rel} already exists."))
                } else {
                    e.into()
                }
            })?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        Ok(())
    }

    /// Moves a file or folder; refuses to replace anything. A change of letter case only is allowed.
    pub fn rename(&self, from: &str, to: &str) -> Result<()> {
        let src = self.abs(from)?;
        let dst = self.abs(to)?;
        if !src.exists() {
            return Err(AppError::not_found(format!("{from} no longer exists.")));
        }
        let case_only = normalize_rel(from)?.to_lowercase() == normalize_rel(to)?.to_lowercase();
        if dst.exists() && !case_only {
            return Err(AppError::exists(format!("{to} already exists.")));
        }
        if let Some(dir) = dst.parent() {
            fs::create_dir_all(dir)?;
        }
        retry(|| fs::rename(&src, &dst))?;
        Ok(())
    }

    /// Moves a file into `.trash` under a name that is free there. Returns the trash path.
    pub fn trash(&self, rel: &str) -> Result<String> {
        let rel = normalize_rel(rel)?;
        let file = rel.rsplit('/').next().unwrap_or(&rel).to_string();
        let (stem, ext) = match file.rfind('.') {
            Some(i) => (file[..i].to_string(), file[i..].to_string()),
            None => (file.clone(), String::new()),
        };
        let mut target = format!("{TRASH}/{file}");
        let mut n = 2;
        while self.exists(&target) {
            target = format!("{TRASH}/{stem} {n}{ext}");
            n += 1;
        }
        self.rename(&rel, &target)?;
        Ok(target)
    }

    /// The SHA-256 of a file's bytes; `None` when there is no such file.
    pub fn file_hash(&self, rel: &str) -> Result<Option<String>> {
        let path = self.abs(rel)?;
        path.is_file().then(|| hash_of(&path)).transpose()
    }

    /// Copies a file from anywhere into a place that must be free, byte for byte.
    pub fn copy_in(&self, from: &Path, rel: &str) -> Result<()> {
        let path = self.abs(rel)?;
        let dir = path.parent().unwrap_or(&self.root);
        fs::create_dir_all(dir)?;
        if path.exists() {
            return Err(AppError::exists(format!("{rel} already exists.")));
        }
        let temp = dir.join(format!("{TEMP_PREFIX}{}.tmp", std::process::id()));
        fs::copy(from, &temp)
            .and_then(|_| retry(|| fs::rename(&temp, &path)))
            .inspect_err(|_| {
                let _ = fs::remove_file(&temp);
            })?;
        Ok(())
    }

    /// Brings back the file in `.trash` with these bytes.
    pub fn restore_file(&self, rel: &str, hash: &str) -> Result<()> {
        let trash = self.abs(TRASH)?;
        let found = fs::read_dir(trash)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .find(|p| p.is_file() && hash_of(p).is_ok_and(|h| h == hash));
        let gone = || AppError::not_found(format!("{rel} is no longer in the trash."));
        let found = found.ok_or_else(gone)?;
        let name = found.file_name().ok_or_else(gone)?.to_string_lossy();
        self.rename(&format!("{TRASH}/{name}"), rel)
    }

    pub fn create_dir(&self, rel: &str) -> Result<()> {
        fs::create_dir_all(self.abs(rel)?)?;
        Ok(())
    }

    /// Removes a folder only when it is empty.
    pub fn remove_empty_dir(&self, rel: &str) -> Result<()> {
        fs::remove_dir(self.abs(rel)?).map_err(|_| {
            AppError::invalid(
                "Only an empty folder can be removed. Move or delete its notes first.",
            )
        })
    }

    #[cfg(test)]
    pub fn list_notes(&self) -> Result<Vec<FileEntry>> {
        self.list_files(is_note_path)
    }

    /// Notes and canvases.
    pub fn list_items(&self) -> Result<Vec<FileEntry>> {
        self.list_files(is_item_path)
    }

    fn list_files(&self, wanted: fn(&str) -> bool) -> Result<Vec<FileEntry>> {
        let mut out = Vec::new();
        self.walk(&self.root, &mut |path, meta| {
            if let Some(rel) = self.rel(path)
                && wanted(&rel)
            {
                out.push(FileEntry {
                    path: rel,
                    mtime: mtime_of(meta),
                    ctime: ctime_of(meta),
                });
            }
        })?;
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// A file that is not a note (an image, say) named as a link names one: by path, path ending
    /// or bare name; the one beside `from` wins, then the shortest path.
    pub fn find_file(&self, target: &str, from: &str) -> Result<Option<String>> {
        let wanted = target.trim().replace('\\', "/");
        let wanted = wanted
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_lowercase();
        if wanted.is_empty() || wanted.ends_with(".md") || !wanted.contains('.') {
            return Ok(None);
        }
        let suffix = format!("/{wanted}");
        let here = folder_of(from).to_lowercase();
        let found = self.list_files(|_| true)?;
        Ok(found
            .into_iter()
            .map(|f| f.path)
            .filter(|p| {
                let lower = p.to_lowercase();
                lower == wanted || lower.ends_with(&suffix)
            })
            .min_by_key(|p| (folder_of(p).to_lowercase() != here, p.len(), p.clone())))
    }

    pub fn list_dirs(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        self.walk_dirs(&self.root, &mut out)?;
        out.sort();
        Ok(out)
    }

    fn walk(&self, dir: &Path, visit: &mut dyn FnMut(&Path, &fs::Metadata)) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if hidden(&name) {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                self.walk(&entry.path(), visit)?;
            } else if meta.is_file() {
                visit(&entry.path(), &meta);
            }
        }
        Ok(())
    }

    fn walk_dirs(&self, dir: &Path, out: &mut Vec<String>) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_string();
            if hidden(&name) || !entry.metadata().map(|m| m.is_dir()).unwrap_or(false) {
                continue;
            }
            if let Some(rel) = self.rel(&entry.path()) {
                out.push(rel);
            }
            self.walk_dirs(&entry.path(), out)?;
        }
        Ok(())
    }

    /// Temp files left by a crash in the middle of a save.
    fn clean_temp_files(&self, dir: &Path) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            if name.starts_with(TEMP_PREFIX) && name.ends_with(".tmp") {
                let _ = fs::remove_file(path);
            } else if !hidden(&name) && path.is_dir() {
                self.clean_temp_files(&path);
            }
        }
    }
}

fn millis(time: std::io::Result<std::time::SystemTime>) -> Option<i64> {
    let since = time.ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(since.as_millis() as i64)
}

pub fn mtime_of(meta: &fs::Metadata) -> i64 {
    millis(meta.modified()).unwrap_or(0)
}

/// When the file was made; the modification time where the file system does not say.
pub fn ctime_of(meta: &fs::Metadata) -> i64 {
    millis(meta.created()).unwrap_or_else(|| mtime_of(meta))
}

/// The path as the file system names it, as far as it exists, with the rest appended.
pub(crate) fn resolved(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(real) = base.canonicalize() {
            return match path.strip_prefix(base) {
                Ok(rest) if !rest.as_os_str().is_empty() => real.join(rest),
                _ => real,
            };
        }
    }
    path.to_path_buf()
}

/// Antivirus and sync tools hold files open for a moment; a sharing violation is retried briefly.
pub(crate) fn retry(mut op: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut last = Ok(());
    for attempt in 0..5 {
        last = op();
        match &last {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                std::thread::sleep(std::time::Duration::from_millis(40 * (attempt + 1)));
            }
            _ => break,
        }
    }
    last
}

const STARTER_FOLDERS: [&str; 7] = [
    "Sources",
    "Ideas",
    "Concepts",
    "Questions",
    "Notes",
    "Journal",
    "Boards",
];

const WELCOME: &str = "---
tags: [meta]
---
This is your second brain: a folder of plain Markdown notes that Engram keeps for you, and that any Markdown editor (Obsidian included) can read.

## What goes where

- **Sources** holds one note per book, talk or article.
- **Ideas** holds one idea per note, written so it makes sense alone.
- **Concepts** holds what several ideas share.
- **Questions** holds questions and their answers.
- **Notes** holds everything else you write.
- **Journal** holds one note per day.
- **Boards** holds canvases on which you arrange notes.

## Getting started

1. Add a source to turn a chapter, transcript or article into idea notes.
2. Write a note and type `[[` to link another one. A link to a note that does not exist yet is fine.
3. Open the graph to see how your notes connect.
";

#[cfg(test)]
mod tests {
    #[test]
    fn find_file_resolves_attachments_by_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("A/Attachments")).unwrap();
        fs::write(dir.path().join("A/Attachments/pic.png"), "x").unwrap();
        fs::write(dir.path().join("pic.png"), "x").unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        let find = |t: &str, from: &str| vault.find_file(t, from).unwrap();
        assert_eq!(find("Pic.png", "Note.md").as_deref(), Some("pic.png"));
        assert_eq!(
            find("Attachments/pic.png", "Note.md").as_deref(),
            Some("A/Attachments/pic.png")
        );
        assert_eq!(find("none.png", "Note.md"), None);
        assert_eq!(find("Note", "Note.md"), None);
    }

    use super::*;

    #[test]
    fn path_rejects_escapes() {
        for bad in [
            "../x.md",
            "a/../../x.md",
            "/x.md",
            "C:/x.md",
            "c:\\x.md",
            "",
            "a/..",
            "x.md:stream",
            "a /b.md",
            "a./b.md",
        ] {
            assert!(normalize_rel(bad).is_err(), "{bad} should be rejected");
        }
        assert_eq!(normalize_rel("a\\b//c.md").unwrap(), "a/b/c.md");
        assert_eq!(normalize_rel("./a/b.md").unwrap(), "a/b.md");
    }

    #[test]
    fn path_names_are_sanitized() {
        assert_eq!(
            sanitize_name("What is: \"flow\"? [draft]"),
            "What is flow draft"
        );
        assert_eq!(sanitize_name("CON"), "CON note");
        assert_eq!(sanitize_name("com1"), "com1 note");
        assert_eq!(sanitize_name("  ... "), "Untitled");
        assert_eq!(sanitize_name("Ends with dot."), "Ends with dot");
        assert_eq!(sanitize_name("a/b\\c"), "a b c");
    }

    #[test]
    fn vault_create_makes_starter_structure() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Brain");
        let vault = Vault::create(&root).unwrap();
        let notes: Vec<String> = vault
            .list_notes()
            .unwrap()
            .into_iter()
            .map(|e| e.path)
            .collect();
        assert_eq!(notes, vec!["Welcome.md", "log.md"]);
        let mut starters = STARTER_FOLDERS.map(String::from);
        starters.sort();
        assert_eq!(vault.list_dirs().unwrap(), starters);
        let welcome = vault.read("Welcome.md").unwrap();
        assert!(welcome.contains("second brain") && !welcome.to_lowercase().contains("vault"));
        // A folder that holds anything is taken as it is.
        let other = dir.path().join("Attachments");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("a.png"), "x").unwrap();
        Vault::create(&other).unwrap();
        assert_eq!(fs::read_dir(&other).unwrap().count(), 1);
        // Creating again over an existing vault changes nothing.
        vault.write("Welcome.md", "mine").unwrap();
        Vault::create(&root).unwrap();
        assert_eq!(vault.read("Welcome.md").unwrap(), "mine");
    }

    #[test]
    fn writes_never_clobber_except_save() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::create(dir.path()).unwrap();
        vault.create_new("A.md", "a").unwrap();
        vault.create_new("B.md", "b").unwrap();
        assert_eq!(vault.create_new("A.md", "x").unwrap_err().kind, "exists");
        assert_eq!(vault.rename("A.md", "B.md").unwrap_err().kind, "exists");
        assert_eq!(vault.read("B.md").unwrap(), "b");
        vault.write("A.md", "a2").unwrap();
        assert_eq!(vault.read("A.md").unwrap(), "a2");
        // No temp file is left behind.
        assert!(
            fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().starts_with(TEMP_PREFIX))
        );
        // Case-only rename works on a case-insensitive disk.
        vault.rename("A.md", "a.md").unwrap();
        assert!(vault.list_notes().unwrap().iter().any(|e| e.path == "a.md"));
    }

    #[test]
    fn delete_moves_to_trash() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::create(dir.path()).unwrap();
        vault.create_new("Ideas/C.md", "one").unwrap();
        assert_eq!(vault.trash("Ideas/C.md").unwrap(), ".trash/C.md");
        vault.create_new("Ideas/C.md", "two").unwrap();
        assert_eq!(vault.trash("Ideas/C.md").unwrap(), ".trash/C 2.md");
        assert_eq!(vault.read(".trash/C.md").unwrap(), "one");
        assert!(
            !vault
                .list_notes()
                .unwrap()
                .iter()
                .any(|e| e.path.contains("C"))
        );
    }
}
