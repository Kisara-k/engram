use crate::engine::Engine;
use crate::error::Result;
use crate::index::{Connections, Graph, SearchHit};
use tauri::State;

#[tauri::command]
pub fn search(
    engine: State<'_, Engine>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>> {
    engine.search(&query, limit)
}

#[tauri::command]
pub fn library_search(
    engine: State<'_, Engine>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>> {
    engine.library_search(&query, limit)
}

#[tauri::command]
pub fn connections(engine: State<'_, Engine>, path: String) -> Result<Connections> {
    engine.connections(&path)
}

#[tauri::command]
pub fn graph(engine: State<'_, Engine>) -> Result<Graph> {
    engine.graph()
}

#[tauri::command]
pub fn resolve_link(
    engine: State<'_, Engine>,
    target: String,
    from: String,
) -> Result<Option<String>> {
    engine.resolve_link(&target, &from)
}
