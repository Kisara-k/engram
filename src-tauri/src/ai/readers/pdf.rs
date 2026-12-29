//! PDF to Markdown: the text of every page after its mark, pictures and drawings on their page, and
//! pages without a text layer as pictures with the words Windows reads in them.

use super::winrt::{self, Shot};
use super::{Pictures, SourceDoc, in_sections, re, word_count};
use crate::error::{AppError, Result};
use crate::library::page_mark;
use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId};
use pdf_extract::{MediaBox, OutputDev, OutputError, Transform};
use rayon::prelude::*;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// A page with fewer words is taken for a picture of a page.
const BARE_WORDS: usize = 5;
/// A page with this many words whose picture covers it is a scan that has its text already.
const COVERED_WORDS: usize = 120;
/// Points; a smaller picture is decoration.
const SMALL: f32 = 48.0;

static CAPTION: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(Figure|Fig\.|Diagram|Chart|Exhibit|Illustration)\s*[0-9IVX]"));

type Matrix = [f32; 6];
/// Left, bottom, right, top in points.
type Area = [f32; 4];

fn times(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn at(m: Matrix, x: f32, y: f32) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn widen(area: &mut Option<Area>, (x, y): (f32, f32)) {
    let a = area.get_or_insert([x, y, x, y]);
    *a = [a[0].min(x), a[1].min(y), a[2].max(x), a[3].max(y)];
}

fn number(object: &Object) -> f32 {
    match object {
        Object::Integer(n) => *n as f32,
        Object::Real(n) => *n,
        _ => 0.0,
    }
}

fn numbers(list: &[Object]) -> Vec<f32> {
    list.iter().map(number).collect()
}

fn follow<'a>(doc: &'a Document, object: &'a Object) -> &'a Object {
    doc.dereference(object).map_or(object, |(_, o)| o)
}

fn entry<'a>(doc: &'a Document, dictionary: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    Some(follow(doc, dictionary.get(key).ok()?))
}

/// A value of a page that it may get from the pages above it.
fn inherited<'a>(doc: &'a Document, page: ObjectId, key: &[u8]) -> Option<&'a Object> {
    let mut dictionary = doc.get_dictionary(page).ok()?;
    for _ in 0..32 {
        if let Some(found) = entry(doc, dictionary, key) {
            return Some(found);
        }
        let parent = dictionary.get(b"Parent").ok()?.as_reference().ok()?;
        dictionary = doc.get_dictionary(parent).ok()?;
    }
    None
}

struct Placed {
    id: ObjectId,
    area: Area,
    /// Not turned or mirrored.
    upright: bool,
}

#[derive(Default)]
struct Drawn {
    images: Vec<Placed>,
    /// Where paths that show are, and how many lines, curves and rectangles they have.
    area: Option<Area>,
    segments: usize,
    curves: usize,
    operations: usize,
}

struct Walk<'a> {
    doc: &'a Document,
    page: Area,
    drawn: Drawn,
    seen: Vec<ObjectId>,
}

impl<'a> Walk<'a> {
    fn run(&mut self, content: &[u8], resources: &[&'a Dictionary], mut m: Matrix) {
        let Ok(content) = Content::decode(content) else {
            return;
        };
        let mut stack = Vec::new();
        let mut path: Option<Area> = None;
        let (mut segments, mut curves) = (0, 0);
        for operation in &content.operations {
            self.drawn.operations += 1;
            if self.drawn.operations > 400_000 {
                return;
            }
            let n = numbers(&operation.operands);
            match operation.operator.as_str() {
                "q" => stack.push(m),
                "Q" => m = stack.pop().unwrap_or(m),
                "cm" if n.len() == 6 => m = times([n[0], n[1], n[2], n[3], n[4], n[5]], m),
                "m" if n.len() == 2 => widen(&mut path, at(m, n[0], n[1])),
                "l" if n.len() == 2 => {
                    widen(&mut path, at(m, n[0], n[1]));
                    segments += 1;
                }
                "c" | "v" | "y" => {
                    for pair in n.as_chunks::<2>().0 {
                        widen(&mut path, at(m, pair[0], pair[1]));
                    }
                    curves += 1;
                }
                "re" if n.len() == 4 => {
                    widen(&mut path, at(m, n[0], n[1]));
                    widen(&mut path, at(m, n[0] + n[2], n[1] + n[3]));
                    segments += 1;
                }
                "S" | "s" | "f" | "F" | "f*" | "B" | "B*" | "b" | "b*" => {
                    if let Some(a) = path.take() {
                        // A sheet of colour behind the page is no drawing.
                        let sheet = a[2] - a[0] > 0.95 * (self.page[2] - self.page[0])
                            && a[3] - a[1] > 0.95 * (self.page[3] - self.page[1]);
                        if !sheet {
                            widen(&mut self.drawn.area, (a[0], a[1]));
                            widen(&mut self.drawn.area, (a[2], a[3]));
                            self.drawn.segments += segments;
                            self.drawn.curves += curves;
                        }
                    }
                    (segments, curves) = (0, 0);
                }
                "n" => {
                    path = None;
                    (segments, curves) = (0, 0);
                }
                "Do" => {
                    if let Some(name) = operation.operands.first().and_then(|o| o.as_name().ok()) {
                        self.object(name, resources, m);
                    }
                }
                _ => {}
            }
        }
    }

    fn object(&mut self, name: &[u8], resources: &[&'a Dictionary], m: Matrix) {
        let doc = self.doc;
        let found = resources.iter().find_map(|r| {
            let objects = entry(doc, r, b"XObject")?.as_dict().ok()?;
            objects.get(name).ok()?.as_reference().ok()
        });
        let Some(id) = found else { return };
        let Ok(stream) = doc.get_object(id).and_then(Object::as_stream) else {
            return;
        };
        match stream.dict.get(b"Subtype").and_then(Object::as_name) {
            Ok(b"Image") => {
                let mut area = None;
                for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    widen(&mut area, at(m, x, y));
                }
                if let Some(area) = area {
                    self.drawn.images.push(Placed {
                        id,
                        area,
                        upright: m[0] > 0.0 && m[3] > 0.0 && m[1] == 0.0 && m[2] == 0.0,
                    });
                }
            }
            Ok(b"Form") if self.seen.len() < 8 && !self.seen.contains(&id) => {
                let own = entry(doc, &stream.dict, b"Resources").and_then(|o| o.as_dict().ok());
                let inner: Vec<&Dictionary> =
                    own.into_iter().chain(resources.iter().copied()).collect();
                let matrix = entry(doc, &stream.dict, b"Matrix")
                    .and_then(|o| o.as_array().ok())
                    .map(|a| numbers(a))
                    .filter(|n| n.len() == 6)
                    .map_or(m, |n| times([n[0], n[1], n[2], n[3], n[4], n[5]], m));
                let content = stream
                    .decompressed_content()
                    .unwrap_or_else(|_| stream.content.clone());
                self.seen.push(id);
                self.run(&content, &inner, matrix);
                self.seen.pop();
            }
            _ => {}
        }
    }
}

/// The text of a page from where its letters stand. A space is added where there is a gap and no
/// space letter, a line break where the writing moves down.
#[derive(Default)]
struct Reading {
    out: String,
    flip: f64,
    /// Where the letter before ended, and its line.
    end: f64,
    y: f64,
    known_width: bool,
    word_start: bool,
}

impl OutputDev for Reading {
    fn begin_page(
        &mut self,
        _: u32,
        media: &MediaBox,
        _: Option<(f64, f64, f64, f64)>,
    ) -> std::result::Result<(), OutputError> {
        self.flip = media.ury - media.lly;
        self.end = f64::MAX;
        Ok(())
    }

    fn end_page(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }

    fn output_character(
        &mut self,
        trm: &Transform,
        width: f64,
        spacing: f64,
        font_size: f64,
        letter: &str,
    ) -> std::result::Result<(), OutputError> {
        let (x, y) = (trm.m31, self.flip - trm.m32);
        let grown = |v: f64, w: f64| {
            let (a, b) = (v * trm.m11 + w * trm.m21, v * trm.m12 + w * trm.m22);
            (a.abs() * b.abs()).sqrt()
        };
        let size = grown(font_size, font_size).max(0.01);
        if self.word_start && !self.out.is_empty() {
            let moved = (y - self.y).abs();
            if moved > size * 1.5 {
                self.out.push('\n');
            }
            if x < self.end && moved > size * 0.5 {
                self.out.push('\n');
            }
            // Some fonts do not say how wide their letters are. Then only a gap wider than any
            // letter counts.
            let gap = if self.known_width { 0.1 } else { 1.2 };
            if x > self.end + size * gap && !self.out.ends_with([' ', '\n']) && letter != " " {
                self.out.push(' ');
            }
        }
        // A letter the font gives no character for is marked, not dropped: often two joined ones.
        if letter.is_empty() {
            self.out.push('\u{fffd}');
        }
        for c in letter.chars() {
            match c {
                // Joined letters are written apart.
                '\u{fb00}'..='\u{fb06}' => self.out.extend(std::iter::once(c).nfkc()),
                '\0' => self.out.push('\u{fffd}'),
                c => self.out.push(c),
            }
        }
        self.word_start = false;
        self.y = y;
        self.known_width = width > 0.0;
        // Space added between all letters is not a gap between words.
        self.end = x + width * size + spacing * size / font_size.abs().max(0.01);
        Ok(())
    }

    fn begin_word(&mut self) -> std::result::Result<(), OutputError> {
        self.word_start = true;
        Ok(())
    }

    fn end_word(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }

    fn end_line(&mut self) -> std::result::Result<(), OutputError> {
        Ok(())
    }
}

struct Page {
    number: u32,
    /// `None` when its text could not be taken out.
    text: Option<String>,
    frame: Area,
    turned: bool,
    drawn: Drawn,
}

fn page(doc: &Document, number: u32, id: ObjectId) -> Page {
    // The text reader panics on fonts and marks it does not expect.
    let text = catch_unwind(AssertUnwindSafe(|| {
        let mut reading = Reading::default();
        pdf_extract::output_doc_page(doc, &mut reading, number)
            .ok()
            .map(|()| reading.out)
    }))
    .ok()
    .flatten();
    let frame = [b"CropBox".as_slice(), b"MediaBox"]
        .iter()
        .find_map(|key| {
            let n = numbers(inherited(doc, id, key)?.as_array().ok()?);
            (n.len() == 4).then(|| {
                [
                    n[0].min(n[2]),
                    n[1].min(n[3]),
                    n[0].max(n[2]),
                    n[1].max(n[3]),
                ]
            })
        })
        .unwrap_or([0.0, 0.0, 612.0, 792.0]);
    let turned = inherited(doc, id, b"Rotate").is_some_and(|r| self::number(r) as i32 % 360 != 0);
    let drawn = catch_unwind(AssertUnwindSafe(|| {
        let mut resources = Vec::new();
        if let Ok((own, others)) = doc.get_page_resources(id) {
            resources.extend(own);
            resources.extend(others.iter().filter_map(|id| doc.get_dictionary(*id).ok()));
        }
        let mut walk = Walk {
            doc,
            page: frame,
            drawn: Drawn::default(),
            seen: Vec::new(),
        };
        if let Ok(content) = doc.get_page_content(id) {
            walk.run(&content, &resources, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        }
        walk.drawn
    }))
    .unwrap_or_default();
    Page {
        number,
        text,
        frame,
        turned,
        drawn,
    }
}

/// The bytes of a picture that is a JPEG file as it is stored.
fn jpeg(doc: &Document, id: ObjectId) -> Option<Vec<u8>> {
    let stream = doc.get_object(id).ok()?.as_stream().ok()?;
    let plain = stream.filters().ok()? == [b"DCTDecode".as_slice()]
        && ![b"SMask".as_slice(), b"Mask", b"Decode"]
            .iter()
            .any(|key| stream.dict.has(key));
    let colours = entry(doc, &stream.dict, b"ColorSpace")?;
    let usual = match colours {
        Object::Name(name) => name == b"DeviceRGB" || name == b"DeviceGray",
        Object::Array(list) => {
            let profile = list.get(1).map(|o| follow(doc, o));
            list.first().and_then(|o| o.as_name().ok()) == Some(b"ICCBased")
                && profile
                    .and_then(|p| p.as_stream().ok())
                    .and_then(|p| p.dict.get(b"N").ok())
                    .is_some_and(|n| matches!(number(n) as i32, 1 | 3))
        }
        _ => false,
    };
    (plain && usual).then(|| stream.content.clone())
}

/// What tells one stored picture from another, however often it is stored.
fn fingerprint(doc: &Document, id: ObjectId) -> Option<[u8; 32]> {
    let stream = doc.get_object(id).ok()?.as_stream().ok()?;
    Some(Sha256::digest(&stream.content).into())
}

fn size(a: Area) -> (f32, f32) {
    (a[2] - a[0], a[3] - a[1])
}

fn within(inner: Area, outer: Area) -> bool {
    inner[0] >= outer[0] - 2.0
        && inner[1] >= outer[1] - 2.0
        && inner[2] <= outer[2] + 2.0
        && inner[3] <= outer[3] + 2.0
}

enum From {
    Stored(Vec<u8>),
    /// A position in the list of shots.
    Shot(usize),
}

struct Wanted {
    from: From,
    /// Where on the page its middle is, from the top, as a part of it.
    height: f32,
    scan: bool,
}

/// The drawing of a page, if it has one worth a picture.
fn drawing(page: &Page) -> Option<Area> {
    let d = &page.drawn;
    let a = d.area?;
    let (w, h) = size(a);
    // A page that names a figure shows it, however simple: a few boxes and lines. Elsewhere a few
    // lines are the rules of a table or a frame.
    let named = page
        .text
        .as_deref()
        .is_some_and(|text| text.lines().any(|line| CAPTION.is_match(line.trim_start())));
    let least = if named { 3 } else { 16 };
    let many = d.curves >= 8 || d.segments + d.curves >= least;
    (many && w >= 72.0 && h >= 36.0).then_some(a)
}

/// A drawing repeated on many pages is page decoration.
fn shape(page: &Page) -> Option<(i32, i32, i32, i32, usize)> {
    let a = drawing(page)?;
    let r = |v: f32| (v / 4.0).round() as i32;
    Some((r(a[0]), r(a[1]), r(a[2]), r(a[3]), page.drawn.segments))
}

/// The pictures to take of every page.
fn choose(doc: &Document, pages: &[Page], shots: &mut Vec<Shot>) -> Vec<Vec<Wanted>> {
    let mut used: HashMap<[u8; 32], usize> = HashMap::new();
    let mut shapes = HashMap::new();
    for page in pages {
        let here: HashSet<[u8; 32]> = page
            .drawn
            .images
            .iter()
            .filter_map(|i| fingerprint(doc, i.id))
            .collect();
        for key in here {
            *used.entry(key).or_default() += 1;
        }
        if let Some(key) = shape(page) {
            *shapes.entry(key).or_insert(0usize) += 1;
        }
    }
    let often = (pages.len() / 4).max(3);
    pages
        .iter()
        .map(|page| {
            let words = page.text.as_deref().map_or(0, word_count);
            let frame = page.frame;
            let (wide, high) = size(frame);
            let index = page.number - 1;
            let anything = !page.drawn.images.is_empty() || page.drawn.area.is_some();
            if words < BARE_WORDS {
                if page.text.is_some() && !anything {
                    return Vec::new();
                }
                shots.push(Shot {
                    page: index,
                    region: None,
                    jpeg: true,
                });
                return vec![Wanted {
                    from: From::Shot(shots.len() - 1),
                    height: 1.0,
                    scan: true,
                }];
            }
            let mut wanted = Vec::new();
            let mut take = |area: Area, stored: Option<Vec<u8>>, shots: &mut Vec<Shot>| {
                let height = (frame[3] - (area[1] + area[3]) / 2.0) / high.max(1.0);
                let from = match stored {
                    Some(bytes) => From::Stored(bytes),
                    None => {
                        let part = |v: f32| v.clamp(0.0, 1.0);
                        let (left, top) = (
                            part((area[0] - frame[0]) / wide),
                            part((frame[3] - area[3]) / high),
                        );
                        let region = [
                            left,
                            top,
                            part((area[2] - frame[0]) / wide) - left,
                            part((frame[3] - area[1]) / high) - top,
                        ];
                        if !page.turned && (region[2] <= 0.0 || region[3] <= 0.0) {
                            return;
                        }
                        shots.push(Shot {
                            page: index,
                            region: (!page.turned).then_some(region),
                            jpeg: false,
                        });
                        From::Shot(shots.len() - 1)
                    }
                };
                wanted.push(Wanted {
                    from,
                    height,
                    scan: false,
                });
            };
            let drawing = drawing(page)
                .filter(|_| shape(page).is_none_or(|k| shapes[&k] <= often))
                // Room for the labels around it.
                .map(|a| [a[0] - 18.0, a[1] - 18.0, a[2] + 18.0, a[3] + 18.0]);
            if let Some(area) = drawing {
                take(area, None, shots);
            }
            for image in &page.drawn.images {
                let (w, h) = size(image.area);
                let covers = w > 0.85 * wide && h > 0.85 * high;
                let repeated = fingerprint(doc, image.id).is_some_and(|k| used[&k] > often);
                if w < SMALL
                    || h < SMALL
                    || repeated
                    || covers && words >= COVERED_WORDS
                    || drawing.is_some_and(|d| within(image.area, d))
                {
                    continue;
                }
                let stored = (image.upright && !page.turned)
                    .then(|| jpeg(doc, image.id))
                    .flatten();
                take(image.area, stored, shots);
            }
            wanted.sort_by(|a, b| a.height.total_cmp(&b.height));
            wanted
        })
        .collect()
}

/// The paragraphs of a page. Lines broken by the page layout are joined.
fn paragraphs(page: &str) -> Vec<String> {
    page.replace('\u{c}', "\n\n")
        .split("\n\n")
        .filter_map(|para| {
            let lines: Vec<&str> = para
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            (!lines.is_empty()).then(|| lines.join(" "))
        })
        .collect()
}

/// A page's paragraphs with its pictures: before their captions where it has them, else above or
/// below the text as they stand on the page.
fn lay_out(mut text: Vec<String>, pictures: Vec<(f32, String)>) -> Vec<String> {
    let captions: Vec<usize> = (0..text.len())
        .filter(|i| CAPTION.is_match(&text[*i]))
        .collect();
    let mut before: Vec<(usize, String)> = Vec::new();
    let mut top = Vec::new();
    let mut bottom = Vec::new();
    for (i, (height, line)) in pictures.into_iter().enumerate() {
        match captions.get(i) {
            Some(&at) => before.push((at, line)),
            None if height < 0.3 => top.push(line),
            None => bottom.push(line),
        }
    }
    for (at, line) in before.into_iter().rev() {
        text.insert(at, line);
    }
    top.append(&mut text);
    top.append(&mut bottom);
    top
}

pub fn read(bytes: Vec<u8>, stem: &str) -> Result<SourceDoc> {
    let bad = |what: String| AppError::invalid(format!("This PDF could not be read: {what}."));
    let loaded = catch_unwind(AssertUnwindSafe(|| {
        let mut doc = Document::load_mem(&bytes)?;
        if doc.is_encrypted() {
            doc.decrypt("")?;
        }
        Ok::<_, lopdf::Error>(doc)
    }));
    let doc = match loaded {
        Ok(Ok(doc)) => doc,
        Ok(Err(lopdf::Error::Decryption(_) | lopdf::Error::InvalidPassword)) => {
            return Err(AppError::invalid(
                "This PDF is locked with a password. Save a copy without one and add that.",
            ));
        }
        Ok(Err(error)) => return Err(bad(error.to_string())),
        Err(_) => return Err(bad("it is damaged".into())),
    };
    let list: Vec<(u32, ObjectId)> = doc.get_pages().into_iter().collect();
    if list.is_empty() {
        return Err(bad("it has no pages".into()));
    }
    let pages: Vec<Page> = list
        .par_iter()
        .map(|(number, id)| page(&doc, *number, *id))
        .collect();
    let mut shots = Vec::new();
    let wanted = choose(&doc, &pages, &mut shots);
    let mut taken = winrt::render(&bytes, &shots);
    // Reading the words of scans is the slow part, so the pages are read side by side.
    let scans: HashMap<usize, String> = wanted
        .iter()
        .flatten()
        .filter_map(|w| match w.from {
            From::Shot(at) if w.scan => Some(at),
            _ => None,
        })
        .collect::<Vec<_>>()
        .par_iter()
        .filter_map(|&at| Some((at, winrt::ocr(taken[at].as_deref()?)?)))
        .collect();

    let mut pictures = Pictures::default();
    let mut out = Vec::new();
    for (page, wanted) in pages.iter().zip(wanted) {
        let mut text = paragraphs(page.text.as_deref().unwrap_or_default());
        let mut shown = Vec::new();
        for want in wanted {
            let bytes = match want.from {
                From::Stored(bytes) => Some(bytes),
                From::Shot(at) => {
                    if want.scan
                        && let Some(words) = scans.get(&at)
                        && word_count(words) > text.iter().map(|p| word_count(p)).sum()
                    {
                        text = paragraphs(words);
                    }
                    taken[at].take()
                }
            };
            match bytes.and_then(|b| pictures.line(b, "")) {
                Some(line) => shown.push((want.height, line)),
                None => shown.push((
                    want.height,
                    "(A picture on this page could not be taken out.)".into(),
                )),
            }
        }
        if page.text.is_none() && text.is_empty() {
            text.push("(The text of this page could not be read.)".into());
        }
        let blocks = lay_out(text, shown);
        if !blocks.is_empty() {
            out.push(page_mark(page.number));
            out.extend(blocks);
        }
    }
    if out.is_empty() {
        return Err(bad("it has neither text nor pictures".into()));
    }
    let author = doc
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|i| follow(&doc, i).as_dict().ok())
        .and_then(|i| entry(&doc, i, b"Author"))
        .and_then(|a| lopdf::decode_text_string(a).ok())
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty());
    Ok(SourceDoc {
        kind: "book".into(),
        author,
        pictures: pictures.list,
        ..in_sections(stem, &format!("{}\n", out.join("\n\n")))
    })
}
