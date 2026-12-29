//! HTML pages and EPUB books to Markdown. Nothing is fetched from a network here; a page of the web
//! comes from `address`.

use super::pack::{Pack, percent, resolve};
use super::{Pictures, SourceDoc, from_sections, in_sections, join, re, table};
use crate::error::{AppError, Result};
use base64::Engine as _;
use htmd::element_handler::{HandlerResult, Handlers};
use htmd::node::Node;
use htmd::options::{BulletListMarker, NestingDepthLimit, Options};
use htmd::{Element, HtmlToMarkdown};
use rayon::prelude::*;
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

/// A picture until it is known whether it can be had: `\u{1}address\u{2}caption\u{3}`.
static PENDING: LazyLock<Regex> = LazyLock::new(|| re("\u{1}([^\u{2}]*)\u{2}([^\u{3}]*)\u{3}"));
static TITLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<title\b[^>]*>(.*?)</title>"));
static META: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<meta\b[^>]*>"));
static ATTR: LazyLock<Regex> = LazyLock::new(|| re(r#"([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#));
static HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"^(#{1,6})\s+(.*?)\s*#*$"));
static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[([^\]]*)\]\([^)]*\)|[*_`\\]+"));

static ESCAPE: LazyLock<Regex> = LazyLock::new(|| re(r"\\([[:punct:]])"));

/// Elements deeper than this are not walked; no real page comes near it.
const DEPTH: usize = 256;

fn attr(node: &Node<'_>, name: &str) -> Option<String> {
    node.attr(name)
        .map(|v| v.to_string())
        .filter(|v| !v.is_empty())
}

fn image(_: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let node = element.node;
    let src = ["src", "data-src", "href", "xlink:href"]
        .iter()
        .find_map(|name| attr(node, name))?;
    let alt = attr(node, "alt")
        .or_else(|| attr(node, "title"))
        .unwrap_or_default()
        .replace(['\u{1}', '\u{2}', '\u{3}', '\n'], " ");
    Some(format!("\u{1}{src}\u{2}{alt}\u{3}").into())
}

fn link(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let content = handlers.walk_children_content(element.node, element.context);
    let href = attr(element.node, "href").unwrap_or_default();
    let lower = href.to_lowercase();
    let outside = ["http://", "https://", "mailto:", "ftp://"]
        .iter()
        .any(|p| lower.starts_with(p));
    // A link inside the file leads nowhere once it is Markdown: its words stay.
    if !outside {
        return Some(content.into());
    }
    let address = href
        .replace(' ', "%20")
        .replace('(', "%28")
        .replace(')', "%29");
    let words = content.trim();
    Some(match words {
        "" => content.into(),
        w if w.contains('\u{1}') || w.contains('\n') => format!("{content} <{address}>").into(),
        w if w == href => format!("<{address}>").into(),
        w => {
            let lead = if content.starts_with(char::is_whitespace) {
                " "
            } else {
                ""
            };
            let trail = if content.ends_with(char::is_whitespace) {
                " "
            } else {
                ""
            };
            format!("{lead}[{w}]({address}){trail}").into()
        }
    })
}

fn children<'a>(node: &'a Node<'a>, tags: &[&str], mut each: impl FnMut(&Node<'_>)) {
    for child in node.children().iter() {
        if child.tag_name().is_some_and(|t| tags.contains(&t)) {
            each(&child);
        }
    }
}

fn gather_rows(
    handlers: &dyn Handlers,
    node: &Node<'_>,
    element: &Element,
    rows: &mut Vec<Vec<String>>,
) {
    for child in node.children().iter() {
        match child.tag_name() {
            Some("thead" | "tbody" | "tfoot") => gather_rows(handlers, &child, element, rows),
            Some("tr") => {
                let mut row = Vec::new();
                children(&child, &["th", "td"], |cell| {
                    row.push(handlers.walk_children_content(cell, element.context))
                });
                rows.push(row);
            }
            _ => {}
        }
    }
}

/// Every table as a Markdown table, with or without a head. A table that only lays out a page
/// (one column, or a table inside it) is its contents, one after the other.
fn grid(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    let mut rows = Vec::new();
    gather_rows(handlers, element.node, element, &mut rows);
    let mut blocks = Vec::new();
    children(element.node, &["caption"], |caption| {
        blocks.push(
            handlers
                .walk_children_content(caption, element.context)
                .trim()
                .to_string(),
        )
    });
    let layout =
        rows.iter().all(|r| r.len() < 2) || rows.iter().flatten().any(|c| c.contains("\n|"));
    if layout {
        blocks.extend(rows.into_iter().flatten().map(|c| c.trim().to_string()));
    } else {
        // A cell holds one line: its pictures follow the table.
        let mut pictures = Vec::new();
        for cell in rows.iter_mut().flatten() {
            pictures.extend(PENDING.find_iter(cell).map(|m| m.as_str().to_string()));
            *cell = PENDING
                .replace_all(cell, "$2")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
        }
        blocks.push(table(&rows));
        blocks.extend(pictures);
    }
    Some(format!("\n\n{}\n\n", join(&blocks)).into())
}

fn converter() -> HtmlToMarkdown {
    HtmlToMarkdown::builder()
        .options(Options {
            bullet_list_marker: BulletListMarker::Dash,
            ul_bullet_spacing: 1,
            ol_number_spacing: 1,
            nesting_depth_limit: NestingDepthLimit::Omit(DEPTH),
            ..Options::default()
        })
        .scripting_enabled(false)
        .skip_tags(vec!["script", "style", "head", "template"])
        .add_handler(vec!["img", "image"], image)
        .add_handler(vec!["a"], link)
        .add_handler(vec!["table"], grid)
        .build()
}

/// XHTML closes these in place; an HTML reader would take the rest of the page for their inside.
static CLOSED: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)<(script|style|title|textarea|iframe)\b[^>]*/>"));

fn markdown(html: &str) -> Result<String> {
    converter()
        .convert(drawings(&CLOSED.replace_all(html, "")))
        .map(|md| md.replace('\u{a0}', " "))
        .map_err(|e| AppError::invalid(format!("This page could not be read: {e}")))
}

static DRAWING: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<svg\b[^>]*>.*?</svg>"));

/// Drawings written into a page as pictures of it. One without words or much to draw is an icon.
fn drawings(html: &str) -> String {
    let as_picture = |found: &regex::Captures| {
        let drawing = &found[0];
        let words = drawing.to_lowercase();
        // A frame around a picture, as books have for their covers: the picture is read.
        if words.contains("<image") {
            return drawing.to_string();
        }
        if drawing.len() < 1_500 && !words.contains("<text") {
            return String::new();
        }
        let whole = match words.contains("xmlns=") {
            true => drawing.to_string(),
            false => format!("<svg xmlns=\"http://www.w3.org/2000/svg\"{}", &drawing[4..]),
        };
        let body = base64::engine::general_purpose::STANDARD.encode(whole);
        format!("<img src=\"data:image/svg+xml;base64,{body}\">")
    };
    DRAWING.replace_all(html, as_picture).into_owned()
}

fn data_uri(address: &str) -> Option<Vec<u8>> {
    let (head, body) = address.strip_prefix("data:")?.split_once(',')?;
    if !head.ends_with(";base64") {
        return Some(percent(body).into_bytes());
    }
    let body: String = body.split_whitespace().collect();
    base64::engine::general_purpose::STANDARD.decode(body).ok()
}

/// A file named by a page or note, beside it or below it. Nothing outside its folder is opened.
pub fn beside(file: Option<&Path>, address: &str) -> Option<Vec<u8>> {
    if address.contains("://") || address.starts_with("//") {
        return None;
    }
    let folder = file?.parent()?.canonicalize().ok()?;
    let name = percent(address.split(['?', '#']).next()?);
    let target = folder.join(name).canonicalize().ok()?;
    let small = target.metadata().ok()?.len() < 64 * 1024 * 1024;
    (small && target.starts_with(&folder))
        .then(|| std::fs::read(target).ok())
        .flatten()
}

/// Puts the pictures that can be had on lines of their own; the address of another stays as a link.
pub fn place(
    md: &str,
    pictures: &mut Pictures,
    find: &mut dyn FnMut(&str) -> Option<Vec<u8>>,
) -> String {
    let placed = PENDING.replace_all(md, |found: &regex::Captures| {
        let (address, caption) = (&found[1], &found[2]);
        let bytes = data_uri(address).or_else(|| find(address));
        // Under this size it is a tracking dot.
        if bytes.as_ref().is_some_and(|b| b.len() < 100) {
            return caption.to_string();
        }
        match bytes.and_then(|b| pictures.line(b, caption)) {
            Some(line) => format!("\n\n{line}\n\n"),
            None if address.starts_with("data:") => caption.to_string(),
            None => format!("[picture: {}]({})", caption, address.replace(' ', "%20")),
        }
    });
    tidy(&placed)
}

/// One blank line at most between blocks; code is left as it is.
fn tidy(md: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut code = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        }
        if !code && line.trim().is_empty() {
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
        } else {
            // The escape before `&` guards against entities that are decoded already.
            out.push(match code {
                true => line.to_string(),
                false => line.replace("\\&", "&"),
            });
        }
    }
    out.join("\n").trim().to_string()
}

pub fn html(source: &str, file: Option<&Path>, stem: &str) -> Result<SourceDoc> {
    let mut pictures = Pictures::default();
    let md = place(&markdown(source)?, &mut pictures, &mut |a| beside(file, a));
    Ok(described(source, md, pictures, stem))
}

/// A page of the web: `body` is the part of it that is read. Its pictures are not fetched; one
/// with a caption stays as a link to where it is.
pub fn page(source: &str, body: &str, address: &reqwest::Url, stem: &str) -> Result<SourceDoc> {
    let md = markdown(body)?;
    let md = PENDING.replace_all(&md, |found: &regex::Captures| {
        let (src, caption) = (&found[1], found[2].trim());
        if src.starts_with("data:") {
            return found[0].to_string();
        }
        match address.join(src) {
            Ok(whole) if !caption.is_empty() => format!("\u{1}{whole}\u{2}{caption}\u{3}"),
            _ => caption.to_string(),
        }
    });
    let mut pictures = Pictures::default();
    let md = place(&md, &mut pictures, &mut |_| None);
    Ok(described(source, md, pictures, stem))
}

/// The text of a page with what its head says about it.
fn described(source: &str, md: String, pictures: Pictures, stem: &str) -> SourceDoc {
    // Words alone, without the escapes Markdown text would need.
    let plain = |s: &str| {
        let md = markdown(s).unwrap_or_default();
        ESCAPE.replace_all(md.trim(), "$1").into_owned()
    };
    let title = TITLE
        .captures(source)
        .map(|c| plain(&c[1]))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| stem.to_string());
    let meta = |wanted: &str| {
        META.find_iter(source).find_map(|tag| {
            let attrs: HashMap<String, String> = ATTR
                .captures_iter(tag.as_str())
                .map(|c| {
                    let value = c.get(2).or_else(|| c.get(3)).map_or("", |m| m.as_str());
                    (c[1].to_lowercase(), value.to_string())
                })
                .collect();
            let name = attrs.get("name").or_else(|| attrs.get("property"))?;
            (name.eq_ignore_ascii_case(wanted)).then(|| plain(attrs.get("content")?).into())?
        })
    };
    let md = match meta("description") {
        Some(about) if !about.is_empty() && !md.contains(&about) => join(&[about, md]),
        _ => md,
    };
    SourceDoc {
        kind: "article".into(),
        author: meta("author").filter(|a| !a.is_empty()),
        pictures: pictures.list,
        ..in_sections(&title, &md)
    }
}

/// The first heading as the title, and the text with its other headings below level 2.
fn chapter(md: &str) -> (Option<String>, String) {
    let mut title = None;
    let mut body = Vec::new();
    let mut code = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        }
        match HEADING.captures(line).filter(|_| !code) {
            Some(found) if title.is_none() => {
                title = Some(LINK.replace_all(&found[2], "$1").trim().to_string())
                    .filter(|t| !t.is_empty());
            }
            Some(found) => {
                let level = (found[1].len() + 1).clamp(3, 6);
                body.push(format!("{} {}", "#".repeat(level), &found[2]));
            }
            None => body.push(line.to_string()),
        }
    }
    (title, tidy(&body.join("\n")))
}

pub fn epub(mut pack: Pack, stem: &str) -> Result<SourceDoc> {
    let bad = |what: &str| AppError::invalid(format!("This EPUB could not be read: {what}."));
    let container = pack
        .text("META-INF/container.xml")
        .ok_or_else(|| bad("no container"))?;
    let xml = |text: &str| -> Result<()> {
        roxmltree::Document::parse(text)
            .map(drop)
            .map_err(|_| bad("its package file is damaged"))
    };
    xml(&container)?;
    let rootfile = roxmltree::Document::parse(&container)
        .ok()
        .and_then(|d| {
            d.descendants()
                .find_map(|n| n.attribute("full-path").map(String::from))
        })
        .ok_or_else(|| bad("no package file"))?;
    let opf = pack
        .text(&rootfile)
        .ok_or_else(|| bad("the package file is missing"))?;
    let package =
        roxmltree::Document::parse(&opf).map_err(|_| bad("its package file is damaged"))?;
    let named = |tag: &str| {
        package
            .descendants()
            .find(|n| n.tag_name().name() == tag)
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    };
    let manifest: HashMap<&str, &str> = package
        .descendants()
        .filter(|n| n.tag_name().name() == "item")
        .filter_map(|n| Some((n.attribute("id")?, n.attribute("href")?)))
        .collect();
    let pages: Vec<(String, String)> = package
        .descendants()
        .filter(|n| n.tag_name().name() == "itemref")
        .filter_map(|n| manifest.get(n.attribute("idref")?))
        .filter_map(|href| {
            let name = resolve(&rootfile, href);
            let html = pack.text(&name)?;
            Some((name, html))
        })
        .collect();
    let converted: Vec<Result<String>> = pages.par_iter().map(|(_, html)| markdown(html)).collect();

    let mut pictures = Pictures::default();
    let mut parts = Vec::new();
    for ((name, html), md) in pages.iter().zip(converted) {
        let md = place(&md?, &mut pictures, &mut |address| {
            pack.bytes(&resolve(name, address))
        });
        let (heading, body) = chapter(&md);
        if heading.is_none() && body.is_empty() {
            continue;
        }
        let title = heading
            .or_else(|| {
                let found = TITLE.captures(html)?;
                Some(found[1].trim().to_string()).filter(|t| !t.is_empty())
            })
            .unwrap_or_else(|| format!("Section {}", parts.len() + 1));
        // A page that is only a heading, as between the parts of a book, keeps it as its text.
        let body = if body.is_empty() { title.clone() } else { body };
        parts.push((title.chars().take(100).collect::<String>(), body));
    }
    if parts.is_empty() {
        return Err(bad("it contains no readable text"));
    }
    Ok(SourceDoc {
        author: named("creator"),
        pictures: pictures.list,
        ..from_sections(
            &named("title").unwrap_or_else(|| stem.to_string()),
            "book",
            parts,
        )
    })
}
