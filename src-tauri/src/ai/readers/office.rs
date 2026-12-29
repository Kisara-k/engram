//! Word, PowerPoint and OpenDocument files to Markdown.

use super::pack::{Pack, resolve};
use super::{Pictures, SourceDoc, in_sections, join, table};
use crate::error::{AppError, Result};
use roxmltree::{Document, Node};
use std::collections::HashMap;

/// Elements deeper than this are not walked; no real document comes near it.
const DEPTH: usize = 64;

/// An attribute by its local name.
fn get<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == name)
        .map(|a| a.value())
}

fn is(node: Node, name: &str) -> bool {
    node.is_element() && node.tag_name().name() == name
}

fn find<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.descendants().filter(move |n| is(*n, name))
}

fn parse(text: &str) -> Result<Document<'_>> {
    Document::parse(text)
        .map_err(|e| AppError::invalid(format!("This document could not be read: {e}")))
}

/// The links of a part: id to (kind, target). An inner target is the name of an entry.
struct Links(HashMap<String, (String, String)>);

impl Links {
    fn of(pack: &mut Pack, part: &str) -> Links {
        let (folder, name) = part.rsplit_once('/').unwrap_or(("", part));
        let path = format!("{folder}/_rels/{name}.rels");
        let mut links = HashMap::new();
        if let Some(text) = pack.text(path.trim_start_matches('/'))
            && let Ok(xml) = Document::parse(&text)
        {
            for rel in find(xml.root(), "Relationship") {
                let (Some(id), Some(target)) = (get(rel, "Id"), get(rel, "Target")) else {
                    continue;
                };
                let outer = get(rel, "TargetMode") == Some("External");
                let target = match outer {
                    true => target.to_string(),
                    false => resolve(part, target),
                };
                let kind = get(rel, "Type").unwrap_or_default();
                let kind = kind.rsplit('/').next().unwrap_or_default().to_string();
                links.insert(id.to_string(), (kind, target));
            }
        }
        Links(links)
    }

    fn target(&self, id: Option<&str>) -> Option<&str> {
        Some(self.0.get(id?)?.1.as_str())
    }

    fn all<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a str> {
        let mut found: Vec<&str> = self
            .0
            .values()
            .filter(move |(k, _)| k == kind)
            .map(|(_, t)| t.as_str())
            .collect();
        found.sort_unstable();
        found.into_iter()
    }
}

/// A picture of the archive; one the window cannot show is named.
fn picture(pack: &mut Pack, name: &str, caption: &str, pictures: &mut Pictures) -> Option<String> {
    let bytes = pack.bytes(name)?;
    let kind = name.rsplit('.').next().unwrap_or_default().to_uppercase();
    pictures
        .line(bytes, caption)
        .or_else(|| Some(format!("(A {kind} drawing that cannot be shown here.)")))
}

/// The data of a chart as a table.
pub fn chart(xml: &str) -> String {
    let Ok(xml) = Document::parse(xml) else {
        return String::new();
    };
    let words = |node: Node| -> Vec<String> {
        find(node, "v")
            .chain(find(node, "t"))
            .filter_map(|n| n.text().map(String::from))
            .collect()
    };
    let title = find(xml.root(), "title")
        .next()
        .map(|t| words(t).join(""))
        .unwrap_or_default();
    let mut head = vec![String::new()];
    let mut columns: Vec<Vec<String>> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for series in find(xml.root(), "ser") {
        let part = |names: &[&str]| {
            series
                .children()
                .find(|c| names.iter().any(|n| is(*c, n)))
                .map(words)
                .unwrap_or_default()
        };
        head.push(part(&["tx"]).join(" "));
        let categories = part(&["cat", "xVal"]);
        if categories.len() > labels.len() {
            labels = categories;
        }
        columns.push(part(&["val", "yVal"]));
    }
    if columns.is_empty() {
        return String::new();
    }
    let height = columns
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(labels.len());
    let mut rows = vec![head];
    for i in 0..height {
        let mut row = vec![labels.get(i).cloned().unwrap_or_default()];
        row.extend(
            columns
                .iter()
                .map(|c| c.get(i).cloned().unwrap_or_default()),
        );
        rows.push(row);
    }
    join(&[format!("**Chart: {title}**"), table(&rows)])
}

struct Word<'a> {
    pack: &'a mut Pack,
    pictures: &'a mut Pictures,
    links: Links,
    /// Style id to heading level.
    headings: HashMap<String, usize>,
    /// (list id, level) of numbered lists.
    numbered: HashMap<(String, String), bool>,
}

impl Word<'_> {
    /// The words of a paragraph; what has to stand on its own lines goes to `after`.
    fn inline(&mut self, node: Node, out: &mut String, after: &mut Vec<String>, depth: usize) {
        if depth > DEPTH {
            return;
        }
        for child in node.children().filter(Node::is_element) {
            match child.tag_name().name() {
                "t" => out.push_str(child.text().unwrap_or_default()),
                "tab" => out.push('\t'),
                "br" | "cr" => out.push('\n'),
                "noBreakHyphen" => out.push('-'),
                "del" | "moveFrom" | "instrText" | "delText" | "Fallback" | "pPr" | "rPr" => {}
                "footnoteReference" | "endnoteReference" => {
                    let mark = if is(child, "footnoteReference") {
                        ""
                    } else {
                        "e"
                    };
                    out.push_str(&format!(
                        "[^{mark}{}]",
                        get(child, "id").unwrap_or_default()
                    ));
                }
                "hyperlink" => {
                    let mut words = String::new();
                    self.inline(child, &mut words, after, depth + 1);
                    let target = self.links.target(get(child, "id"));
                    match target.filter(|t| t.contains("://") || t.starts_with("mailto:")) {
                        Some(to) if !words.is_empty() => {
                            out.push_str(&format!("[{words}]({})", to.replace(' ', "%20")))
                        }
                        _ => out.push_str(&words),
                    }
                }
                "drawing" | "pict" | "object" => {
                    let caption = find(child, "docPr")
                        .find_map(|n| get(n, "descr"))
                        .unwrap_or_default()
                        .to_string();
                    let shown: Vec<String> = find(child, "blip")
                        .filter_map(|n| get(n, "embed"))
                        .chain(find(child, "imagedata").filter_map(|n| get(n, "id")))
                        .filter_map(|id| self.links.target(Some(id)).map(String::from))
                        .collect();
                    for name in shown {
                        after.extend(picture(self.pack, &name, &caption, self.pictures));
                    }
                    let charts: Vec<String> = find(child, "chart")
                        .filter_map(|n| self.links.target(get(n, "id")).map(String::from))
                        .collect();
                    for name in charts {
                        after.extend(self.pack.text(&name).map(|x| chart(&x)));
                    }
                    // Text boxes; the copy kept for older programs is passed over.
                    let boxes: Vec<Node> = find(child, "txbxContent")
                        .filter(|b| !b.ancestors().any(|a| is(a, "Fallback")))
                        .collect();
                    for text_box in boxes {
                        self.blocks(text_box, after, depth + 1);
                    }
                }
                _ => self.inline(child, out, after, depth + 1),
            }
        }
    }

    fn paragraph(&mut self, node: Node, out: &mut Vec<String>, depth: usize) {
        let mut words = String::new();
        let mut after = Vec::new();
        self.inline(node, &mut words, &mut after, depth);
        let words = words.trim();
        let property = |name: &'static str| {
            node.children()
                .find(|c| is(*c, "pPr"))
                .and_then(|p| find(p, name).next())
                .and_then(|n| get(n, "val"))
        };
        if !words.is_empty() {
            let level = property("pStyle")
                .and_then(|s| self.headings.get(s).copied())
                .or_else(|| {
                    property("outlineLvl")
                        .and_then(|l| l.parse::<usize>().ok())
                        .filter(|l| *l < 9)
                        .map(|l| l + 1)
                });
            let line = match (level, property("numId")) {
                (Some(level), _) => {
                    format!("{} {}", "#".repeat(level.min(6)), words.replace('\n', " "))
                }
                (None, Some(list)) if list != "0" => {
                    let at = property("ilvl").unwrap_or("0");
                    let ordered = self
                        .numbered
                        .get(&(list.to_string(), at.to_string()))
                        .copied()
                        .unwrap_or(false);
                    let indent = "    ".repeat(at.parse().unwrap_or(0).min(8));
                    format!("{indent}{} {words}", if ordered { "1." } else { "-" })
                }
                _ => words.to_string(),
            };
            // Items of one list stay together.
            let item =
                |l: &str| l.trim_start().starts_with("- ") || l.trim_start().starts_with("1. ");
            match out.last_mut() {
                Some(last) if item(&line) && item(last.lines().last().unwrap_or_default()) => {
                    last.push('\n');
                    last.push_str(&line);
                }
                _ => out.push(line),
            }
        }
        out.append(&mut after);
    }

    fn blocks(&mut self, node: Node, out: &mut Vec<String>, depth: usize) {
        if depth > DEPTH {
            return;
        }
        for child in node.children().filter(Node::is_element) {
            match child.tag_name().name() {
                "p" => self.paragraph(child, out, depth),
                "tbl" => {
                    let mut rows = Vec::new();
                    let mut after = Vec::new();
                    for row in child.children().filter(|c| is(*c, "tr")) {
                        let mut cells = Vec::new();
                        for cell in row.children().filter(|c| is(*c, "tc")) {
                            let mut inside = Vec::new();
                            self.blocks(cell, &mut inside, depth + 1);
                            let (shown, words): (Vec<String>, Vec<String>) =
                                inside.into_iter().partition(|b| b.starts_with("![["));
                            after.extend(shown);
                            cells.push(words.join(" "));
                        }
                        rows.push(cells);
                    }
                    out.push(table(&rows));
                    out.append(&mut after);
                }
                "Fallback" | "sectPr" => {}
                _ => self.blocks(child, out, depth + 1),
            }
        }
    }

    /// The blocks of a whole part, with its own links.
    fn part(&mut self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(text) = self.pack.text(name)
            && let Ok(xml) = Document::parse(&text)
        {
            self.links = Links::of(self.pack, name);
            self.blocks(xml.root_element(), &mut out, 0);
        }
        out
    }

    /// Footnotes and comments, each with its number.
    fn notes(&mut self, name: &str, tag: &str, mark: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(text) = self.pack.text(name)
            && let Ok(xml) = Document::parse(&text)
        {
            self.links = Links::of(self.pack, name);
            for note in xml.root_element().children().filter(|c| is(*c, tag)) {
                let mut blocks = Vec::new();
                self.blocks(note, &mut blocks, 0);
                if !blocks.is_empty() {
                    let id = get(note, "id").unwrap_or_default();
                    let by = get(note, "author")
                        .map(|a| format!(" {a}"))
                        .unwrap_or_default();
                    out.push(format!("[^{mark}{id}]:{by} {}", blocks.join(" ")));
                }
            }
        }
        out
    }
}

fn properties(pack: &mut Pack, name: &str) -> (Option<String>, Option<String>) {
    let Some(text) = pack.text(name) else {
        return (None, None);
    };
    let Ok(xml) = Document::parse(&text) else {
        return (None, None);
    };
    let value = |tag: &'static str| {
        find(xml.root(), tag)
            .find_map(|n| n.text())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    };
    (value("title"), value("creator"))
}

fn finish(
    md: String,
    pictures: Pictures,
    (title, author): (Option<String>, Option<String>),
    stem: &str,
) -> SourceDoc {
    SourceDoc {
        author,
        pictures: pictures.list,
        ..in_sections(title.as_deref().unwrap_or(stem), &md)
    }
}

pub fn docx(mut pack: Pack, stem: &str) -> Result<SourceDoc> {
    let about = properties(&mut pack, "docProps/core.xml");
    let mut headings = HashMap::new();
    if let Some(text) = pack.text("word/styles.xml")
        && let Ok(xml) = Document::parse(&text)
    {
        for style in find(xml.root(), "style") {
            let value = |tag: &'static str| find(style, tag).find_map(|n| get(n, "val"));
            let name = value("name").unwrap_or_default().to_lowercase();
            let level = match name.as_str() {
                "title" => Some(1),
                n => n
                    .strip_prefix("heading ")
                    .and_then(|l| l.parse().ok())
                    .or_else(|| {
                        let level: usize = value("outlineLvl")?.parse().ok()?;
                        (level < 9).then_some(level + 1)
                    }),
            };
            if let (Some(id), Some(level)) = (get(style, "styleId"), level) {
                headings.insert(id.to_string(), level);
            }
        }
    }
    let mut numbered = HashMap::new();
    if let Some(text) = pack.text("word/numbering.xml")
        && let Ok(xml) = Document::parse(&text)
    {
        let mut forms: HashMap<&str, Vec<(&str, bool)>> = HashMap::new();
        for list in find(xml.root(), "abstractNum") {
            let levels = find(list, "lvl").filter_map(|l| {
                let form = find(l, "numFmt").find_map(|n| get(n, "val"))?;
                Some((get(l, "ilvl")?, form != "bullet" && form != "none"))
            });
            forms.insert(
                get(list, "abstractNumId").unwrap_or_default(),
                levels.collect(),
            );
        }
        for list in find(xml.root(), "num") {
            let of = find(list, "abstractNumId").find_map(|n| get(n, "val"));
            for (level, ordered) in of.and_then(|a| forms.get(a)).into_iter().flatten() {
                let id = get(list, "numId").unwrap_or_default().to_string();
                numbered.insert((id, level.to_string()), *ordered);
            }
        }
    }
    let mut pictures = Pictures::default();
    let links = Links(HashMap::new());
    let mut word = Word {
        pack: &mut pack,
        pictures: &mut pictures,
        links,
        headings,
        numbered,
    };
    if !word.pack.has("word/document.xml") {
        return Err(AppError::invalid("This Word document has no text part."));
    }
    let mut blocks = word.part("word/document.xml");
    let mut margins: Vec<String> = Vec::new();
    let names = word.pack.names();
    for name in names
        .iter()
        .filter(|n| n.starts_with("word/header") || n.starts_with("word/footer"))
    {
        for block in word.part(name) {
            if !margins.contains(&block) {
                margins.push(block);
            }
        }
    }
    for (heading, name, tag, mark) in [
        ("Footnotes", "word/footnotes.xml", "footnote", ""),
        ("Endnotes", "word/endnotes.xml", "endnote", "e"),
        ("Comments", "word/comments.xml", "comment", "c"),
    ] {
        let notes = word.notes(name, tag, mark);
        if !notes.is_empty() {
            blocks.push(format!("## {heading}"));
            blocks.extend(notes);
        }
    }
    if !margins.is_empty() {
        blocks.push("## Headers and footers".into());
        blocks.extend(margins);
    }
    Ok(finish(join(&blocks), pictures, about, stem))
}

/// The paragraphs of a DrawingML body, each with its indent level.
fn paragraphs(node: Node) -> Vec<(usize, String)> {
    find(node, "p")
        .filter_map(|p| {
            let words: String = p
                .descendants()
                .filter_map(|n| match n.tag_name().name() {
                    "t" => n.text(),
                    "br" => Some("\n"),
                    _ => None,
                })
                .collect();
            let level = find(p, "pPr")
                .find_map(|n| get(n, "lvl"))
                .and_then(|l| l.parse().ok())
                .unwrap_or(0);
            (!words.trim().is_empty()).then(|| (level, words.trim().to_string()))
        })
        .collect()
}

fn slide(pack: &mut Pack, name: &str, number: usize, pictures: &mut Pictures) -> Vec<String> {
    let Some(text) = pack.text(name) else {
        return Vec::new();
    };
    let Ok(xml) = Document::parse(&text) else {
        return vec![format!("## Slide {number}\n\n(This slide is damaged.)")];
    };
    let links = Links::of(pack, name);
    let mut title = String::new();
    let mut blocks = Vec::new();
    for shape in xml.descendants().filter(|n| n.is_element()) {
        match shape.tag_name().name() {
            "sp" => {
                let role = find(shape, "ph").find_map(|n| get(n, "type"));
                let lines = paragraphs(shape);
                if matches!(role, Some("title" | "ctrTitle")) && title.is_empty() {
                    title = lines.into_iter().map(|l| l.1).collect::<Vec<_>>().join(" ");
                } else if !matches!(role, Some("sldNum")) {
                    let list: Vec<String> = lines
                        .iter()
                        .map(|(level, words)| {
                            format!("{}- {words}", "    ".repeat((*level).min(8)))
                        })
                        .collect();
                    blocks.push(list.join("\n"));
                }
            }
            "tbl" => {
                let rows: Vec<Vec<String>> = shape
                    .children()
                    .filter(|c| is(*c, "tr"))
                    .map(|row| {
                        row.children()
                            .filter(|c| is(*c, "tc"))
                            .map(|cell| {
                                let lines = paragraphs(cell);
                                lines.into_iter().map(|l| l.1).collect::<Vec<_>>().join(" ")
                            })
                            .collect()
                    })
                    .collect();
                blocks.push(table(&rows));
            }
            "pic" => {
                let caption = find(shape, "cNvPr")
                    .find_map(|n| get(n, "descr"))
                    .unwrap_or_default();
                if let Some(target) =
                    find(shape, "blip").find_map(|n| links.target(get(n, "embed")))
                {
                    blocks.extend(picture(pack, target, caption, pictures));
                }
            }
            "chart" => {
                if let Some(target) = links.target(get(shape, "id")) {
                    blocks.extend(pack.text(target).map(|x| chart(&x)));
                }
            }
            _ => {}
        }
    }
    // The words of diagrams (SmartArt).
    for target in links.all("diagramData") {
        if let Some(text) = pack.text(target)
            && let Ok(xml) = Document::parse(&text)
        {
            let words: Vec<String> = paragraphs(xml.root())
                .into_iter()
                .map(|(_, w)| format!("- {w}"))
                .collect();
            blocks.push(words.join("\n"));
        }
    }
    for target in links.all("notesSlide") {
        if let Some(text) = pack.text(target)
            && let Ok(xml) = Document::parse(&text)
        {
            let notes: Vec<String> = find(xml.root(), "sp")
                .filter(|s| !find(*s, "ph").any(|p| get(p, "type") == Some("sldNum")))
                .flat_map(paragraphs)
                .map(|l| l.1)
                .collect();
            if !notes.is_empty() {
                blocks.push(format!("**Notes:** {}", notes.join("\n")));
            }
        }
    }
    let heading = match title.is_empty() {
        true => format!("## Slide {number}"),
        false => format!("## Slide {number}: {}", title.replace('\n', " ")),
    };
    blocks.insert(0, heading);
    blocks
}

pub fn pptx(mut pack: Pack, stem: &str) -> Result<SourceDoc> {
    let about = properties(&mut pack, "docProps/core.xml");
    let main = pack
        .text("ppt/presentation.xml")
        .ok_or_else(|| AppError::invalid("This presentation has no slide list."))?;
    let links = Links::of(&mut pack, "ppt/presentation.xml");
    let slides: Vec<String> = find(parse(&main)?.root(), "sldId")
        .filter_map(|s| {
            // `id` is the slide's number, `r:id` its link.
            let link = s
                .attributes()
                .find(|a| a.name() == "id" && a.namespace().is_some())?;
            links.target(Some(link.value())).map(String::from)
        })
        .collect();
    let mut pictures = Pictures::default();
    let mut blocks = Vec::new();
    for (i, name) in slides.iter().enumerate() {
        blocks.extend(slide(&mut pack, name, i + 1, &mut pictures));
    }
    Ok(finish(join(&blocks), pictures, about, stem))
}

struct Open<'a> {
    pack: &'a mut Pack,
    pictures: &'a mut Pictures,
    slide: usize,
}

impl Open<'_> {
    fn inline(&mut self, node: Node, out: &mut String, after: &mut Vec<String>, depth: usize) {
        if depth > DEPTH {
            return;
        }
        for child in node.children() {
            if child.is_text() {
                out.push_str(child.text().unwrap_or_default());
                continue;
            }
            match child.tag_name().name() {
                "s" => {
                    let count = get(child, "c").and_then(|c| c.parse().ok()).unwrap_or(1);
                    out.push_str(&" ".repeat(usize::min(count, 100)));
                }
                "tab" => out.push('\t'),
                "line-break" => out.push('\n'),
                "a" => {
                    let mut words = String::new();
                    self.inline(child, &mut words, after, depth + 1);
                    match get(child, "href").filter(|h| h.contains("://")) {
                        Some(to) => out.push_str(&format!("[{words}]({to})")),
                        None => out.push_str(&words),
                    }
                }
                "note" | "annotation" => {
                    let mut inside = Vec::new();
                    self.blocks(child, &mut inside, depth + 1);
                    out.push_str(&format!(" (note: {})", inside.join(" ")));
                }
                "frame" => self.frame(child, after, depth + 1),
                _ => self.inline(child, out, after, depth + 1),
            }
        }
    }

    fn frame(&mut self, node: Node, out: &mut Vec<String>, depth: usize) {
        let caption = find(node, "desc")
            .find_map(|n| n.text())
            .unwrap_or_default();
        // A frame may hold the same picture in two forms; the first is enough.
        if let Some(name) = find(node, "image").find_map(|n| get(n, "href")) {
            out.extend(picture(self.pack, name, caption, self.pictures));
        }
        self.blocks(node, out, depth);
    }

    fn list(&mut self, node: Node, out: &mut Vec<String>, level: usize, depth: usize) {
        for item in node.children().filter(Node::is_element) {
            for child in item.children().filter(Node::is_element) {
                if is(child, "list") && level < 8 {
                    self.list(child, out, level + 1, depth + 1);
                } else {
                    let mut inside = Vec::new();
                    self.block(child, &mut inside, depth + 1);
                    let words = inside.join(" ");
                    if !words.is_empty() {
                        out.push(format!("{}- {words}", "    ".repeat(level)));
                    }
                }
            }
        }
    }

    fn block(&mut self, node: Node, out: &mut Vec<String>, depth: usize) {
        if depth > DEPTH {
            return;
        }
        match node.tag_name().name() {
            "h" | "p" => {
                let mut words = String::new();
                let mut after = Vec::new();
                self.inline(node, &mut words, &mut after, depth);
                let words = words.trim();
                if !words.is_empty() {
                    let level = get(node, "outline-level").and_then(|l| l.parse().ok());
                    out.push(match (is(node, "h"), level) {
                        (true, level) => {
                            let level: usize = level.unwrap_or(1);
                            format!("{} {words}", "#".repeat(level.clamp(1, 6)))
                        }
                        _ => words.to_string(),
                    });
                }
                out.append(&mut after);
            }
            "list" => {
                let mut items = Vec::new();
                self.list(node, &mut items, 0, depth);
                out.push(items.join("\n"));
            }
            "table" => {
                let rows: Vec<Vec<String>> = find(node, "table-row")
                    .map(|row| {
                        row.children()
                            .filter(|c| is(*c, "table-cell"))
                            .map(|cell| {
                                let mut inside = Vec::new();
                                self.blocks(cell, &mut inside, depth + 1);
                                inside.join(" ")
                            })
                            .collect()
                    })
                    .collect();
                out.push(table(&rows));
            }
            "frame" => self.frame(node, out, depth + 1),
            "page" => {
                self.slide += 1;
                out.push(format!("## Slide {}", self.slide));
                self.blocks(node, out, depth + 1);
            }
            "tracked-changes" => {}
            _ => self.blocks(node, out, depth + 1),
        }
    }

    fn blocks(&mut self, node: Node, out: &mut Vec<String>, depth: usize) {
        if depth > DEPTH {
            return;
        }
        for child in node.children().filter(Node::is_element) {
            self.block(child, out, depth);
        }
    }
}

/// OpenDocument text and presentations.
pub fn odf(mut pack: Pack, stem: &str) -> Result<SourceDoc> {
    let about = properties(&mut pack, "meta.xml");
    let content = pack
        .text("content.xml")
        .ok_or_else(|| AppError::invalid("This document has no content."))?;
    let xml = parse(&content)?;
    let mut pictures = Pictures::default();
    let mut blocks = Vec::new();
    let mut open = Open {
        pack: &mut pack,
        pictures: &mut pictures,
        slide: 0,
    };
    for body in find(xml.root(), "body") {
        open.blocks(body, &mut blocks, 0);
    }
    Ok(finish(join(&blocks), pictures, about, stem))
}
