//! The shortcut that opens the capture window: which ones may be chosen, in one way of writing.

use crate::error::{AppError, Result};

pub const DEFAULT: &str = "Ctrl+Alt+E";

/// `ctrl + alt+e` as `Ctrl+Alt+E`. It takes Ctrl, Alt or Win, for a letter alone would be lost to
/// every other program, and a letter, a digit or F1 to F24.
pub fn checked(text: &str) -> Result<String> {
    let unfit = || {
        AppError::invalid(
            "Use Ctrl, Alt or the Windows key together with a letter, a digit or F1 to F24.",
        )
    };
    let mut parts: Vec<String> = text.split('+').map(|p| p.trim().to_uppercase()).collect();
    let main = parts.pop().ok_or_else(unfit)?;
    let single = main.len() == 1 && main.chars().all(|c| c.is_ascii_alphanumeric());
    let function = main
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n) && main == format!("F{n}"));
    if !single && !function {
        return Err(unfit());
    }
    let (mut ctrl, mut alt, mut shift, mut win) = (false, false, false, false);
    for part in &parts {
        let held = match part.as_str() {
            "CTRL" | "CONTROL" => &mut ctrl,
            "ALT" => &mut alt,
            "SHIFT" => &mut shift,
            "WIN" | "SUPER" => &mut win,
            _ => return Err(unfit()),
        };
        *held = true;
    }
    if !(ctrl || alt || win) {
        return Err(unfit());
    }
    let mut out = String::new();
    for (held, name) in [
        (ctrl, "Ctrl+"),
        (alt, "Alt+"),
        (shift, "Shift+"),
        (win, "Win+"),
    ] {
        if held {
            out.push_str(name);
        }
    }
    Ok(out + &main)
}

/// The same in the words of the library that registers it.
pub fn for_windows(shortcut: &str) -> String {
    shortcut.replace("Win+", "Super+")
}

/// Why Windows refused it, for the owner.
pub fn refusal(shortcut: &str, cause: &str) -> String {
    match cause.contains("already registered") {
        true => format!("Another program already uses {shortcut}. Choose another shortcut."),
        false => format!("Windows does not allow {shortcut}. Choose another shortcut."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_is_written_one_way() {
        assert_eq!(checked(DEFAULT).unwrap(), DEFAULT);
        assert_eq!(checked("alt + ctrl+e").unwrap(), DEFAULT);
        assert_eq!(checked("Super+Shift+f12").unwrap(), "Shift+Win+F12");
        assert_eq!(for_windows("Shift+Win+F12"), "Shift+Super+F12");
        for unfit in [
            "",
            "E",
            "Shift+E",
            "Ctrl",
            "Ctrl+",
            "Ctrl+F25",
            "Ctrl+F01",
            "Ctrl+E+A",
            "Ctrl+Enter",
            "Hyper+E",
            "Ctrl+é",
        ] {
            assert!(checked(unfit).is_err(), "{unfit}");
        }
    }

    /// The library reads every shortcut that can be chosen.
    #[test]
    fn shortcut_is_known_to_the_library() {
        for shortcut in ["Ctrl+Alt+E", "Alt+7", "Ctrl+Shift+F24", "Win+A"] {
            let read = for_windows(shortcut).parse::<tauri_plugin_global_shortcut::Shortcut>();
            assert!(read.is_ok(), "{shortcut}");
        }
    }

    #[test]
    fn shortcut_refusal_says_who_has_it() {
        assert!(refusal(DEFAULT, "HotKey already registered: x").starts_with("Another program"));
        assert!(refusal(DEFAULT, "Access denied").starts_with("Windows"));
    }
}
