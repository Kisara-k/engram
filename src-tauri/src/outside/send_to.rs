//! Engram's entry in Explorer's "Send to" menu: a shortcut in the user's SendTo folder. Whether it
//! is there is read from the folder, never remembered.

use super::files::ADD;
use crate::error::{AppError, Result};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{
    FOLDERID_SendTo, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
};
use windows::core::{HSTRING, Interface};

/// The shell's objects live between this and its end, on one thread.
struct Shell(bool);

impl Shell {
    fn open() -> Shell {
        // SAFETY: balanced by `drop` when it succeeded; a thread set up otherwise works as well.
        Shell(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: matches the successful call in `open`.
            unsafe { CoUninitialize() };
        }
    }
}

struct Entry {
    program: PathBuf,
    arguments: String,
}

fn failed(e: windows::core::Error) -> AppError {
    AppError::new(
        "io",
        format!("The Send to menu could not be changed: {}", e.message()),
    )
}

fn folder() -> Result<PathBuf> {
    // SAFETY: the text belongs to us and is freed once, after it was copied.
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_SendTo, KF_FLAG_DEFAULT, None).map_err(failed)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0 as *const _));
        text.map(PathBuf::from)
            .map_err(|e| AppError::new("io", e.to_string()))
    }
}

fn read(file: &Path) -> windows::core::Result<Entry> {
    let _shell = Shell::open();
    // SAFETY: the buffers outlive the calls and are passed with their length.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.cast::<IPersistFile>()?
            .Load(&HSTRING::from(file), STGM_READ)?;
        let (mut program, mut arguments) = ([0u16; 1024], [0u16; 1024]);
        link.GetPath(&mut program, std::ptr::null_mut(), 0)?;
        link.GetArguments(&mut arguments)?;
        let text = |units: &[u16]| {
            let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
            String::from_utf16_lossy(&units[..end])
        };
        Ok(Entry {
            program: text(&program).into(),
            arguments: text(&arguments),
        })
    }
}

fn write(file: &Path, program: &Path) -> windows::core::Result<()> {
    let _shell = Shell::open();
    // SAFETY: every text lives until the call it is passed to returns.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program))?;
        link.SetArguments(&HSTRING::from(ADD))?;
        link.SetIconLocation(&HSTRING::from(program), 0)?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(file), true)
    }
}

/// Whether an entry is one of Engram's: made by a program of this name, for adding sources.
fn is_ours(entry: &Entry, program: &Path) -> bool {
    let name = |p: &Path| p.file_name().map(|n| n.to_ascii_lowercase());
    entry.arguments.trim() == ADD && name(&entry.program) == name(program)
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

fn place(app: &str) -> Result<(PathBuf, PathBuf)> {
    Ok((
        folder()?.join(format!("{app}.lnk")),
        std::env::current_exe()?,
    ))
}

/// Whether "Send to" leads to this Engram. An entry an earlier copy left elsewhere does not count.
pub fn is_on(app: &str) -> Result<bool> {
    let (file, program) = place(app)?;
    Ok(file.is_file()
        && read(&file).is_ok_and(|e| is_ours(&e, &program) && same(&e.program, &program)))
}

/// Puts the entry there or takes it away. A shortcut of that name that is not Engram's stays.
pub fn set(app: &str, on: bool) -> Result<()> {
    let (file, program) = place(app)?;
    if file.exists() && !read(&file).is_ok_and(|e| is_ours(&e, &program)) {
        return Err(AppError::invalid(format!(
            "The Send to menu has another entry named {app}, which was left as it is."
        )));
    }
    match on {
        true => write(&file, &program).map_err(failed),
        false if file.exists() => Ok(std::fs::remove_file(&file)?),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_to_knows_its_own_entry() {
        let program = Path::new("C:\\Apps\\Engram\\engram.exe");
        let entry = |program: &str, arguments: &str| Entry {
            program: program.into(),
            arguments: arguments.into(),
        };
        assert!(is_ours(
            &entry("D:\\Old\\Engram.exe", " --add-source "),
            program
        ));
        assert!(!is_ours(
            &entry("C:\\Apps\\Engram\\engram.exe", ""),
            program
        ));
        assert!(!is_ours(&entry("C:\\Other\\tool.exe", ADD), program));
        assert!(same(Path::new("c:\\apps\\engram\\ENGRAM.exe"), program));
    }

    /// Writes a shortcut file in a temporary folder, so it runs only when asked for:
    /// `cargo test send_to_writes -- --ignored`.
    #[test]
    #[ignore = "writes a Windows shortcut file"]
    fn send_to_writes_what_it_reads() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Engram.lnk");
        let program = std::env::current_exe().unwrap();
        write(&file, &program).unwrap();
        let entry = read(&file).unwrap();
        assert!(same(&entry.program, &program) && entry.arguments == ADD);
    }
}
