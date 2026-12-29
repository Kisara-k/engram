//! CSV, spreadsheets and SQLite databases as Markdown tables, every row.

use super::pack::Pack;
use super::{Pictures, SourceDoc, in_sections, join, office, table};
use crate::error::{AppError, Result};
use calamine::{Data, Reader, Sheets};
use std::io::Cursor;
use std::path::Path;

pub fn csv(text: &str, extension: &str) -> String {
    let first = text.lines().next().unwrap_or_default();
    let delimiter = match extension {
        "tsv" => b'\t',
        _ => *b",;\t"
            .iter()
            .rev()
            .max_by_key(|d| first.bytes().filter(|b| b == *d).count())
            .unwrap_or(&b','),
    };
    let rows: Vec<Vec<String>> = ::csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes())
        .records()
        .filter_map(|r| r.ok())
        .map(|r| r.iter().map(String::from).collect())
        .collect();
    table(&rows)
}

fn cell(value: &Data) -> String {
    match value {
        Data::Empty => String::new(),
        Data::DateTime(date) => match date.as_datetime() {
            Some(at) if at.time() == Default::default() => at.date().to_string(),
            Some(at) => at.to_string(),
            None => date.to_string(),
        },
        other => other.to_string(),
    }
}

pub enum Book {
    Xlsx,
    Xlsb,
    Ods,
    /// The old format, the only one that is not a zip file.
    Xls,
}

pub fn sheets(bytes: Vec<u8>, kind: Book, stem: &str) -> Result<SourceDoc> {
    let bad =
        |e: calamine::Error| AppError::invalid(format!("This spreadsheet could not be read: {e}"));
    // Charts, pictures and comments, which the sheet reader does not give.
    let mut extra = Vec::new();
    let mut pictures = Pictures::default();
    if !matches!(kind, Book::Xls) {
        let mut pack = Pack::open(bytes.clone())?;
        for name in pack.names() {
            if name.starts_with("xl/media/") || name.starts_with("Pictures/") {
                extra.extend(pack.bytes(&name).and_then(|b| pictures.line(b, "")));
            } else if name.starts_with("xl/charts/chart") {
                extra.extend(pack.text(&name).map(|x| office::chart(&x)));
            } else if name.starts_with("xl/comments") && name.ends_with(".xml") {
                extra.extend(pack.text(&name).and_then(|x| comments(&x)));
            }
        }
    }
    let data = Cursor::new(bytes);
    let mut book = match kind {
        Book::Xlsx => calamine::Xlsx::new(data)
            .map(Sheets::Xlsx)
            .map_err(calamine::Error::Xlsx),
        Book::Xlsb => calamine::Xlsb::new(data)
            .map(Sheets::Xlsb)
            .map_err(calamine::Error::Xlsb),
        Book::Ods => calamine::Ods::new(data)
            .map(Sheets::Ods)
            .map_err(calamine::Error::Ods),
        Book::Xls => calamine::Xls::new(data)
            .map(Sheets::Xls)
            .map_err(calamine::Error::Xls),
    }
    .map_err(bad)?;
    let mut blocks = Vec::new();
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).map_err(bad)?;
        let rows: Vec<Vec<String>> = range
            .rows()
            .map(|row| row.iter().map(cell).collect::<Vec<_>>())
            .filter(|row| row.iter().any(|c| !c.is_empty()))
            .collect();
        if !rows.is_empty() {
            blocks.push(format!("## {name}\n\n{}", table(&rows)));
        }
    }
    if !extra.is_empty() {
        blocks.push("## Charts, pictures and comments".into());
        blocks.append(&mut extra);
    }
    Ok(SourceDoc {
        pictures: pictures.list,
        ..in_sections(stem, &join(&blocks))
    })
}

fn comments(xml: &str) -> Option<String> {
    let xml = roxmltree::Document::parse(xml).ok()?;
    let notes: Vec<String> = xml
        .descendants()
        .filter(|n| n.tag_name().name() == "comment")
        .map(|c| {
            let words: String = c
                .descendants()
                .filter(|n| n.tag_name().name() == "t")
                .filter_map(|n| n.text())
                .collect();
            format!(
                "- {}: {}",
                c.attribute("ref").unwrap_or_default(),
                words.trim()
            )
        })
        .collect();
    Some(notes.join("\n"))
}

/// Every table of a database, read without changing the file.
pub fn sqlite(path: &Path, stem: &str) -> Result<SourceDoc> {
    use rusqlite::types::ValueRef;
    let bad =
        |e: rusqlite::Error| AppError::invalid(format!("This database could not be read: {e}"));
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(bad)?;
    let names: Vec<String> = db
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .map_err(bad)?
        .query_map([], |row| row.get(0))
        .map_err(bad)?
        .collect::<rusqlite::Result<_>>()
        .map_err(bad)?;
    let mut blocks = Vec::new();
    for name in names {
        let query = format!("SELECT * FROM \"{}\"", name.replace('"', "\"\""));
        // A table of an add-on that is not there cannot be read; the others still are.
        let Ok(mut statement) = db.prepare(&query) else {
            blocks.push(format!("## {name}\n\n(This table could not be read.)"));
            continue;
        };
        let mut rows = vec![
            statement
                .column_names()
                .iter()
                .map(|c| c.to_string())
                .collect::<Vec<_>>(),
        ];
        let columns = rows[0].len();
        let mut found = statement.query([]).map_err(bad)?;
        while let Some(row) = found.next().map_err(bad)? {
            let mut cells = Vec::with_capacity(columns);
            for i in 0..columns {
                cells.push(match row.get_ref(i).map_err(bad)? {
                    ValueRef::Null => String::new(),
                    ValueRef::Integer(n) => n.to_string(),
                    ValueRef::Real(n) => n.to_string(),
                    ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                    ValueRef::Blob(b) => format!("({} bytes of binary data)", b.len()),
                });
            }
            rows.push(cells);
        }
        blocks.push(format!("## {name}\n\n{}", table(&rows)));
    }
    Ok(in_sections(stem, &join(&blocks)))
}
