//! One error type for everything a command can return. Messages are written for the user.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppError {
    pub kind: &'static str,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn new(kind: &'static str, message: impl Into<String>) -> Self {
        AppError {
            kind,
            message: message.into(),
        }
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid", message)
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message)
    }
    pub fn exists(message: impl Into<String>) -> Self {
        Self::new("exists", message)
    }
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new("conflict", message)
    }
    pub fn ai(message: impl Into<String>) -> Self {
        Self::new("ai", message)
    }
    pub fn cancelled() -> Self {
        Self::new("cancelled", "Cancelled.")
    }
    pub fn no_vault() -> Self {
        Self::new(
            "no_vault",
            "Engram has not been set up yet. Open its window and choose where your second brain \
             lives.",
        )
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::new("io", format!("File operation failed: {e}"))
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::new("index", format!("Search index error: {e}"))
    }
}
