//! The text on the clipboard, read when the capture window opens so that it can be offered. It is
//! kept nowhere.

use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::core::{PCWSTR, w};

const UNICODE_TEXT: u32 = 13;
/// A longer text is a file's worth and is not offered.
const MOST_UNITS: usize = 500_000;

/// What password managers and private windows put beside a text that is not to be looked at.
const PRIVATE: [PCWSTR; 3] = [
    w!("ExcludeClipboardContentFromMonitorProcessing"),
    w!("CanIncludeInClipboardHistory"),
    w!("Clipboard Viewer Ignore"),
];

struct Opened;

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: opened by this thread, in `text`.
        let _ = unsafe { CloseClipboard() };
    }
}

/// The text there, unless there is none or its owner marked it as private.
pub fn text() -> Option<String> {
    // SAFETY: plain calls without pointers of ours; the clipboard is closed by `Opened`.
    unsafe { OpenClipboard(None) }.ok()?;
    let _opened = Opened;
    let has = |format| unsafe { IsClipboardFormatAvailable(format) }.is_ok();
    // SAFETY: the names are constant strings that end in a zero.
    let private = |name| has(unsafe { RegisterClipboardFormatW(name) });
    if !has(UNICODE_TEXT) || PRIVATE.into_iter().any(private) {
        return None;
    }
    // SAFETY: the clipboard stays open, so the memory stays valid; it is read within its size and
    // unlocked before the clipboard is closed.
    let units = unsafe {
        let memory = HGLOBAL(GetClipboardData(UNICODE_TEXT).ok()?.0);
        let start = GlobalLock(memory) as *const u16;
        if start.is_null() {
            return None;
        }
        let size = GlobalSize(memory) / 2;
        let units = std::slice::from_raw_parts(start, size.min(MOST_UNITS + 1)).to_vec();
        let _ = GlobalUnlock(memory);
        units
    };
    offered(&units)
}

fn offered(units: &[u16]) -> Option<String> {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    if end > MOST_UNITS {
        return None;
    }
    let text = String::from_utf16_lossy(&units[..end]).replace("\r\n", "\n");
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_text_ends_at_its_zero() {
        let units: Vec<u16> = " One\r\ntwo \0rest".encode_utf16().collect();
        assert_eq!(offered(&units).as_deref(), Some("One\ntwo"));
        assert_eq!(offered(&[32, 0]), None);
        assert_eq!(offered(&vec![65; MOST_UNITS + 1]), None);
    }
}
