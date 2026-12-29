//! Files handed over on the command line, as "Send to" in Explorer does. They are only put into
//! Add a source; adding them stays the owner's step.

use serde::Serialize;
use std::path::{Component, Path, Prefix};

/// Everything after this is a file to add.
pub const ADD: &str = "--add-source";
/// More than anyone picks one by one; a command line holds about as many.
const MOST: usize = 100;

/// What waits for the window to put into Add a source.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Handed {
    pub files: Vec<String>,
    /// How many of the things handed over are no files Engram can take.
    pub left_out: usize,
}

impl Handed {
    pub fn join(&mut self, other: Handed) {
        for file in other.files {
            if !self.files.contains(&file) {
                self.files.push(file);
            }
        }
        self.left_out += other.left_out;
    }
}

/// A full path on a drive or a shared folder, without steps back and without the forms that reach
/// devices.
fn is_plain(path: &Path) -> bool {
    let mut parts = path.components();
    let start = match parts.next() {
        Some(Component::Prefix(start)) => start.kind(),
        _ => return false,
    };
    matches!(start, Prefix::Disk(_) | Prefix::UNC(..))
        && path.is_absolute()
        && !path.components().any(|c| c == Component::ParentDir)
}

/// The files a launch hands over; `None` when it hands over nothing.
pub fn handed(args: &[String], is_file: impl Fn(&Path) -> bool) -> Option<Handed> {
    let at = args.iter().position(|a| a == ADD)?;
    let mut out = Handed::default();
    for arg in &args[at + 1..] {
        let path = Path::new(arg);
        if out.files.len() < MOST && is_plain(path) && is_file(path) {
            out.join(Handed {
                files: vec![arg.clone()],
                left_out: 0,
            });
        } else {
            out.left_out += 1;
        }
    }
    (out != Handed::default()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(args: &[&str]) -> Option<Handed> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        handed(&args, |p| p.extension().is_some())
    }

    #[test]
    fn files_come_only_after_their_mark() {
        assert_eq!(given(&["engram.exe"]), None);
        assert_eq!(given(&["engram.exe", "C:\\a.pdf"]), None);
        assert_eq!(given(&["engram.exe", "--background"]), None);
        assert_eq!(given(&["engram.exe", ADD]), None);
        let found = given(&[
            "engram.exe",
            ADD,
            "C:\\My files\\a.pdf",
            "\\\\nas\\books\\b.epub",
        ]);
        assert_eq!(
            found.unwrap().files,
            ["C:\\My files\\a.pdf", "\\\\nas\\books\\b.epub"]
        );
    }

    #[test]
    fn files_that_are_none_are_counted_and_left_out() {
        let found = given(&[
            "engram.exe",
            ADD,
            "C:\\a.pdf",
            "C:\\a.pdf",
            "C:\\Folder",
            "relative.pdf",
            "\\rooted.pdf",
            "C:drive.pdf",
            "C:\\x\\..\\b.pdf",
            "\\\\.\\pipe\\a.b",
            "\\\\?\\C:\\a.pdf",
            "--quit",
        ])
        .unwrap();
        assert_eq!(found.files, ["C:\\a.pdf"]);
        assert_eq!(found.left_out, 8);
    }
}
