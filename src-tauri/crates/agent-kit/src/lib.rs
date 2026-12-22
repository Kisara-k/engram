//! Shared AI plumbing for the Agentic apps. Interfaces: `docs/INTERFACES.md`.
pub mod connect;
pub mod history;
pub mod models;
pub mod paths;
pub mod tools;

pub use tools::{ToolDef, ToolHost, ToolResult};
