//! JSON and JSON Lines: chat exports as conversations, books by chapter, anything else whole.

use super::{Section, SourceDoc, fenced, from_sections, in_sections, join, table};
use serde_json::{Map, Value};

/// A string of this many characters is a paragraph, not a value beside its key.
const LONG: usize = 120;

pub fn json(text: &str, stem: &str) -> Option<Vec<SourceDoc>> {
    let text = text.trim_start_matches('\u{feff}');
    let value = match serde_json::from_str::<Value>(text) {
        Ok(value) => value,
        // One value on every line.
        Err(_) => Value::Array(
            text.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| serde_json::from_str(l).ok())
                .collect::<Option<Vec<Value>>>()
                .filter(|values| !values.is_empty())?,
        ),
    };
    if let Some(chats) = chats(&value) {
        return Some(chats);
    }
    if let Some(book) = book(&value, stem) {
        return Some(vec![book]);
    }
    let mut blocks = Vec::new();
    render(&value, 2, &mut blocks);
    Some(vec![in_sections(stem, &join(&blocks))])
}

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// A turn as `ai::kinds::turns` knows it.
fn turn(own: bool, speaker: &str, text: &str) -> String {
    let label = if own { "You" } else { speaker };
    // A fence left open would hide the labels that follow.
    let open = text
        .lines()
        .filter(|l| l.trim_start().starts_with("```"))
        .count()
        % 2
        == 1;
    let close = if open { "\n```" } else { "" };
    format!("**{label}:**\n\n{}{close}", text.trim())
}

fn chat(title: &str, date: Option<String>, turns: Vec<String>) -> Option<SourceDoc> {
    if turns.is_empty() {
        return None;
    }
    let title = if title.is_empty() {
        "Conversation"
    } else {
        title
    };
    let mut blocks = Vec::new();
    blocks.extend(date);
    blocks.extend(turns);
    let raw = join(&blocks);
    Some(SourceDoc {
        title: title.to_string(),
        author: None,
        address: None,
        kind: "text".into(),
        sections: vec![Section {
            title: title.to_string(),
            text: raw.clone(),
        }],
        raw,
        pictures: Vec::new(),
    })
}

/// The words of one ChatGPT message.
fn chatgpt_words(message: &Value) -> String {
    let content = &message["content"];
    let mut words: Vec<String> = content["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| match part {
            Value::String(s) => Some(s.clone()),
            part => match (str_of(part, "text"), str_of(part, "content_type")) {
                ("", "") => None,
                ("", kind) => Some(format!("({})", kind.replace("_asset_pointer", ""))),
                (text, _) => Some(text.to_string()),
            },
        })
        .collect();
    // Code, its output, quotes and reasoning come without parts.
    for key in ["text", "result"] {
        if !str_of(content, key).is_empty() {
            words.push(match str_of(content, "content_type") {
                "code" | "execution_output" => fenced("", str_of(content, key)),
                _ => str_of(content, key).to_string(),
            });
        }
    }
    for file in message["metadata"]["attachments"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if !str_of(file, "name").is_empty() {
            words.push(format!("(attached: {})", str_of(file, "name")));
        }
    }
    join(&words)
}

/// A conversation of a ChatGPT export: the branch that ends at `current_node`.
fn chatgpt(conversation: &Value) -> Option<SourceDoc> {
    let mapping = conversation.get("mapping")?.as_object()?;
    let mut id = str_of(conversation, "current_node");
    if !mapping.contains_key(id) {
        id = mapping
            .iter()
            .find(|(_, n)| n["children"].as_array().is_none_or(Vec::is_empty))
            .map_or("", |(id, _)| id);
    }
    let mut path = Vec::new();
    while let Some(node) = mapping.get(id)
        && path.len() <= mapping.len()
    {
        path.push(node);
        id = str_of(node, "parent");
    }
    let mut turns: Vec<(bool, String)> = Vec::new();
    for node in path.iter().rev() {
        let message = &node["message"];
        if message["metadata"]["is_visually_hidden_from_conversation"] == Value::Bool(true) {
            continue;
        }
        let role = str_of(&message["author"], "role");
        let mut words = chatgpt_words(message);
        if words.is_empty() || role.is_empty() || role == "system" {
            continue;
        }
        if role == "tool" {
            let name = str_of(&message["author"], "name");
            words = format!("(from the tool {name})\n\n{words}");
        }
        let own = role == "user";
        match turns.last_mut() {
            Some((last, text)) if *last == own => {
                text.push_str("\n\n");
                text.push_str(&words);
            }
            _ => turns.push((own, words)),
        }
    }
    let date = conversation["create_time"]
        .as_f64()
        .and_then(|t| chrono::DateTime::from_timestamp(t as i64, 0))
        .map(|t| format!("Date: {}", t.format("%Y-%m-%d")));
    chat(
        str_of(conversation, "title"),
        date,
        turns
            .iter()
            .map(|(own, t)| turn(*own, "ChatGPT", t))
            .collect(),
    )
}

/// A conversation of a Claude export.
fn claude(conversation: &Value) -> Option<SourceDoc> {
    let messages = conversation.get("chat_messages")?.as_array()?;
    let turns = messages
        .iter()
        .filter_map(|message| {
            let mut words: Vec<String> = message["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| str_of(c, "type") == "text")
                .map(|c| str_of(c, "text").to_string())
                .collect();
            if words.iter().all(|w| w.trim().is_empty()) {
                words = vec![str_of(message, "text").to_string()];
            }
            for file in message["attachments"].as_array().into_iter().flatten() {
                let name = str_of(file, "file_name");
                let held = str_of(file, "extracted_content");
                words.push(match held {
                    "" => format!("(attached: {name})"),
                    held => format!("(attached: {name})\n\n{}", fenced("", held)),
                });
            }
            for file in message["files"].as_array().into_iter().flatten() {
                words.push(format!("(attached: {})", str_of(file, "file_name")));
            }
            let words = join(&words);
            let own = str_of(message, "sender") == "human";
            (!words.is_empty()).then(|| turn(own, "Claude", &words))
        })
        .collect();
    let date = str_of(conversation, "created_at")
        .get(..10)
        .map(|d| format!("Date: {d}"));
    chat(str_of(conversation, "name"), date, turns)
}

/// The conversations of a chat export, one source each.
fn chats(value: &Value) -> Option<Vec<SourceDoc>> {
    let list = match value {
        Value::Array(list) => list.as_slice(),
        Value::Object(map) => match map.get("conversations") {
            Some(Value::Array(list)) => list.as_slice(),
            _ => std::slice::from_ref(value),
        },
        _ => return None,
    };
    let chat_like = |c: &Value| c.get("mapping").is_some() || c.get("chat_messages").is_some();
    if list.is_empty() || !list.iter().all(chat_like) {
        return None;
    }
    let docs: Vec<SourceDoc> = list
        .iter()
        .filter_map(|c| chatgpt(c).or_else(|| claude(c)))
        .collect();
    (!docs.is_empty()).then_some(docs)
}

const TITLES: &[&str] = &["title", "chapter_title", "heading", "name", "chapter"];
const BODIES: &[&str] = &["content", "text", "body", "paragraphs"];

fn title_of(entry: &Map<String, Value>) -> Option<(&str, String)> {
    TITLES.iter().find_map(|key| {
        let value = entry.get(*key)?;
        let title = match value {
            Value::String(s) if !s.is_empty() && s.len() < 300 => s.clone(),
            Value::Number(n) => format!("Chapter {n}"),
            _ => return None,
        };
        Some((*key, title))
    })
}

/// How many characters of text a value holds.
fn weight(value: &Value) -> usize {
    match value {
        Value::String(s) => s.len(),
        Value::Array(list) => list.iter().map(weight).sum(),
        Value::Object(map) => map.values().map(weight).sum(),
        _ => 0,
    }
}

/// Chapters: entries that each have a title and a lot of text.
fn is_chapters(list: &[Value]) -> bool {
    let titled = list
        .iter()
        .filter(|e| e.as_object().is_some_and(|e| title_of(e).is_some()))
        .count();
    let total: usize = list.iter().map(weight).sum();
    list.len() > 1 && titled == list.len() && total / list.len() >= 500
}

/// Takes the first list of chapters out of a value.
fn take_chapters(value: &mut Value) -> Option<Vec<Value>> {
    match value {
        Value::Array(list) if is_chapters(list) => Some(std::mem::take(list)),
        Value::Array(list) => list.iter_mut().find_map(take_chapters),
        Value::Object(map) => map.values_mut().find_map(take_chapters),
        _ => None,
    }
}

fn book(value: &Value, stem: &str) -> Option<SourceDoc> {
    let mut rest = value.clone();
    let chapters = take_chapters(&mut rest)?;
    let root =
        |key: &str| Some(str_of(value, key).to_string()).filter(|s| !s.is_empty() && s.len() < 300);
    let title = root("title")
        .or_else(|| root("book"))
        .or_else(|| root("name"))
        .unwrap_or_else(|| stem.to_string());
    let author = root("author");
    let mut parts = Vec::new();
    let mut about = Vec::new();
    render(&rest, 3, &mut about);
    let about = join(&about);
    if !about.is_empty() {
        parts.push(("About".to_string(), about));
    }
    for chapter in chapters {
        let Value::Object(mut entry) = chapter else {
            continue;
        };
        let (key, name) = title_of(&entry).map(|(k, t)| (k.to_string(), t))?;
        entry.shift_remove(&key);
        let mut blocks = Vec::new();
        for key in BODIES {
            if let Some(body) = entry.shift_remove(*key) {
                match body {
                    Value::Array(list) if list.iter().all(Value::is_string) => {
                        blocks.extend(list.iter().filter_map(Value::as_str).map(String::from))
                    }
                    body => render(&body, 3, &mut blocks),
                }
            }
        }
        render(&Value::Object(entry), 3, &mut blocks);
        let text = join(&blocks);
        let text = if text.is_empty() { name.clone() } else { text };
        parts.push((name, text));
    }
    Some(SourceDoc {
        author,
        ..from_sections(&title, "book", parts)
    })
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some("null".into()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) if s.chars().count() <= LONG && !s.contains('\n') => Some(s.clone()),
        Value::Array(list) if list.is_empty() => Some("(none)".into()),
        // A few short words, such as the tags of an entry.
        Value::Array(list)
            if list.len() <= 12 && !list.iter().any(|v| v.is_array() || v.is_object()) =>
        {
            let words: Option<Vec<String>> = list.iter().map(scalar).collect();
            words
                .filter(|w| !w.iter().any(|w| w.contains(',')))
                .map(|w| w.join(", "))
                .filter(|line| line.chars().count() <= LONG)
        }
        Value::Object(map) if map.is_empty() => Some("(empty)".into()),
        _ => None,
    }
}

/// Objects with the same simple fields, which read best as a table.
fn rows(list: &[Value]) -> Option<Vec<Vec<String>>> {
    if list.len() < 2 {
        return None;
    }
    let mut keys: Vec<&String> = Vec::new();
    for item in list {
        for (key, value) in item.as_object()? {
            scalar(value)?;
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    let fields: usize = list.iter().filter_map(Value::as_object).map(Map::len).sum();
    // Mostly the same keys, and not so many that the table cannot be read.
    if keys.is_empty() || keys.len() > 20 || fields * 2 < keys.len() * list.len() {
        return None;
    }
    let mut out = vec![keys.iter().map(|k| k.to_string()).collect::<Vec<_>>()];
    out.extend(list.iter().map(|item| {
        keys.iter()
            .map(|k| item.get(k.as_str()).and_then(scalar).unwrap_or_default())
            .collect()
    }));
    Some(out)
}

/// A value whole: keys as headings, simple fields as a list, like objects as tables. serde_json
/// limits how deep a value can be, so this recursion is bounded.
fn render(value: &Value, level: usize, out: &mut Vec<String>) {
    let heading = |name: &str| format!("{} {}", "#".repeat(level.min(6)), name.replace('\n', " "));
    match value {
        Value::Object(map) => {
            let mut fields = Vec::new();
            for (key, value) in map {
                match scalar(value) {
                    Some(value) => fields.push(format!("- {key}: {value}")),
                    None => {
                        out.push(std::mem::take(&mut fields).join("\n"));
                        out.push(heading(key));
                        render(value, level + 1, out);
                    }
                }
            }
            out.push(fields.join("\n"));
        }
        Value::Array(list) => {
            if let Some(rows) = rows(list) {
                out.push(table(&rows));
            } else if list.iter().all(|v| scalar(v).is_some()) {
                let items: Vec<String> = list
                    .iter()
                    .filter_map(scalar)
                    .map(|v| format!("- {v}"))
                    .collect();
                out.push(items.join("\n"));
            } else {
                for (i, item) in list.iter().enumerate() {
                    if item.is_object() || item.is_array() {
                        let name = item
                            .as_object()
                            .and_then(title_of)
                            .map(|t| t.1)
                            .unwrap_or_else(|| format!("Item {}", i + 1));
                        out.push(heading(&name));
                    }
                    render(item, level + 1, out);
                }
            }
        }
        Value::String(s) => out.push(s.replace("\r\n", "\n")),
        other => out.extend(scalar(other)),
    }
}
