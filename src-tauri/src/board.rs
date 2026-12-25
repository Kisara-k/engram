//! A board (JSON Canvas) as plain text, for the Assistant and a connected agent: cards, what each group
//! holds, and the connections.

use crate::error::{AppError, Result};
use serde_json::Value;

const CARD_CHARS: usize = 500;

fn one_line(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(CARD_CHARS) {
        Some((end, _)) => format!("{}...", &flat[..end]),
        None => flat,
    }
}

fn field<'a>(node: &'a Value, key: &str) -> &'a str {
    node[key].as_str().unwrap_or_default()
}

fn name(node: &Value) -> String {
    match field(node, "type") {
        "text" => format!("text \"{}\"", one_line(field(node, "text"))),
        "file" => format!("file {}{}", field(node, "file"), field(node, "subpath")),
        "link" => format!("link {}", field(node, "url")),
        "group" => format!("group \"{}\"", field(node, "label")),
        other => format!("{other} card"),
    }
}

fn rect(node: &Value) -> [f64; 4] {
    ["x", "y", "width", "height"].map(|key| node[key].as_f64().unwrap_or_default())
}

fn holds(group: &Value, node: &Value) -> bool {
    let ([x, y, w, h], [a, b, c, d]) = (rect(group), rect(node));
    let inside = a >= x && b >= y && a + c <= x + w && b + d <= y + h;
    inside && (field(node, "type") != "group" || c * d < w * h)
}

pub fn outline(content: &str) -> Result<String> {
    let doc: Value = if content.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(content)
            .map_err(|_| AppError::invalid("This board's file cannot be read."))?
    };
    let none = Vec::new();
    let nodes = doc["nodes"].as_array().unwrap_or(&none);
    let edges = doc["edges"].as_array().unwrap_or(&none);
    let mut lines = vec![format!("Cards ({}):", nodes.len())];
    for node in nodes {
        let id = field(node, "id");
        let mut line = format!("- [{id}] {}", name(node));
        if field(node, "type") == "group" {
            let members: Vec<&str> = nodes
                .iter()
                .filter(|n| field(n, "id") != id && holds(node, n))
                .map(|n| field(n, "id"))
                .collect();
            let members = if members.is_empty() {
                "nothing".to_string()
            } else {
                members.join(", ")
            };
            line = format!("{line} holds {members}");
        }
        lines.push(line);
    }
    lines.push(format!("Connections ({}):", edges.len()));
    for edge in edges {
        let end = |key: &str| {
            let id = field(edge, key);
            if nodes.iter().any(|n| field(n, "id") == id) {
                format!("[{id}]")
            } else {
                format!("[{id}, missing]")
            }
        };
        let back = if field(edge, "fromEnd") == "arrow" {
            "<"
        } else {
            ""
        };
        let forward = if edge["toEnd"].as_str().unwrap_or("arrow") == "arrow" {
            ">"
        } else {
            ""
        };
        let label = match field(edge, "label") {
            "" => String::new(),
            label => format!(" \"{}\"", one_line(label)),
        };
        lines.push(format!(
            "- {} {back}-{forward} {}{label}",
            end("fromNode"),
            end("toNode")
        ));
    }
    Ok(lines.join("\n"))
}
