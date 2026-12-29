use super::*;
use std::io::{Cursor, Write};

const PARA: &str = "Attention is a finite resource and every switch between tasks leaves a residue that lowers the quality of the next stretch of work for some minutes afterwards.";

/// The smallest picture the readers keep: the signature of a PNG and bytes after it.
fn png() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    bytes.resize(200, 7);
    bytes
}

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, content) in files {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn read(name: &str, content: &[u8]) -> Vec<SourceDoc> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    std::fs::write(&path, content).unwrap();
    read_file(&path).unwrap()
}

fn one(name: &str, content: &[u8]) -> SourceDoc {
    let mut docs = read(name, content);
    assert_eq!(docs.len(), 1);
    docs.remove(0)
}

fn has(doc: &SourceDoc, parts: &[&str]) {
    for part in parts {
        assert!(doc.raw.contains(part), "missing {part:?} in:\n{}", doc.raw);
    }
}

fn titles(doc: &SourceDoc) -> Vec<&str> {
    doc.sections.iter().map(|s| s.title.as_str()).collect()
}

#[test]
fn reader_text_splits_on_headings_and_chapters() {
    let text = format!(
        "Intro words only.\n\n# One\n{PARA}\n\n````\n```\n# not a heading\n````\n\nChapter 2: The Second\n{PARA}\n\n## Tiny\nshort\n"
    );
    let doc = from_text("Book", &text);
    assert_eq!(titles(&doc), vec!["One", "Chapter 2: The Second"]);
    assert!(doc.sections[0].text.starts_with("Intro words only.\n\n"));
    assert!(doc.sections[1].text.ends_with("## Tiny\n\nshort"));
    assert!(doc.sections[0].text.contains("# not a heading"));
    let single = from_text("Plain", PARA);
    assert_eq!(titles(&single), vec!["Plain"]);
    assert_eq!(from_text("", "tiny").sections[0].title, "Untitled source");
}

#[test]
fn reader_refuses_no_type_and_reads_encodings() {
    assert_eq!(one("a.weird", PARA.as_bytes()).raw, PARA);
    let mut wide = vec![0xff, 0xfe];
    wide.extend("Grüße".encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(one("a.txt", &wide).raw, "Grüße");
    assert_eq!(
        one("a.txt", b"caf\xe9 \x93x\x94").raw,
        "caf\u{e9} \u{201c}x\u{201d}"
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.exe");
    std::fs::write(&path, b"MZ\x90\0\x03\0\0\0").unwrap();
    let error = read_file(&path).unwrap_err();
    assert!(error.message.contains("program"), "{}", error.message);
}

#[test]
fn reader_note_keeps_front_matter_and_pictures() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("in")).unwrap();
    std::fs::write(dir.path().join("in/p.png"), png()).unwrap();
    std::fs::write(dir.path().join("out.png"), png()).unwrap();
    let md = dir.path().join("in/n.md");
    std::fs::write(
        &md,
        format!("---\ntags: deep\n---\n{PARA}\n\n![A plot](p.png)\n\n![no](../out.png)"),
    )
    .unwrap();
    let doc = read_file(&md).unwrap().remove(0);
    assert!(doc.sections[0].text.starts_with("Attention"));
    has(
        &doc,
        &["![[1.png|A plot]]", "tags: deep", "![no](../out.png)"],
    );
    assert_eq!(doc.pictures.len(), 1);
}

#[test]
fn reader_code_and_config_are_whole() {
    let doc = one("a.py", b"# comment\ndef f():\n    return 1\n");
    assert_eq!(doc.raw, "```py\n# comment\ndef f():\n    return 1\n```");
    assert_eq!(doc.sections.len(), 1);
}

#[test]
fn reader_subtitles_keep_time_marks() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\n<i>Hello there</i>\n\n2\n00:00:03,000 --> 00:00:05,000\nHello there\n\n3\n00:00:05,000 --> 00:00:07,000\ngeneral &amp; friends.\n\n4\n00:00:08,000 --> 00:00:09,000\n42\n";
    let doc = one("a.srt", srt.as_bytes());
    assert_eq!(doc.kind, "transcript");
    assert_eq!(doc.raw, "[0:01] Hello there general & friends. 42");
    let vtt = "WEBVTT\nKind: captions\nLanguage: en\n\n00:01.000 --> 00:02.000 align:start\nFirst <c>line</c>\n";
    assert_eq!(one("a.vtt", vtt.as_bytes()).raw, "[0:01] First line");
}

#[test]
fn reader_html_keeps_structure_links_and_pictures() {
    use base64::Engine as _;
    let data = base64::engine::general_purpose::STANDARD.encode(png());
    let html = format!(
        "<html><head><title>T &amp; U</title><style>p{{}}</style><meta name=\"author\" content=\"Ann\"></head><body><script>x()</script><h1>Big &amp; Bold</h1><p>See <a href=\"https://example.com/a\">the page</a>.</p><ul><li>item</li></ul><table><tr><td>a</td><td>b|c</td></tr><tr><td>1</td><td><img src=\"data:image/png;base64,{data}\" alt=\"dot\"></td></tr></table><pre><code>let x = 1;</code></pre><img src=\"https://example.com/far.png\" alt=\"far\"></body></html>"
    );
    let doc = one("a.html", html.as_bytes());
    assert_eq!(
        (doc.title.as_str(), doc.author.as_deref()),
        ("T & U", Some("Ann"))
    );
    has(
        &doc,
        &[
            "# Big & Bold",
            "[the page](https://example.com/a)",
            "- item",
            "| a | b\\|c |",
            "![[1.png|dot]]",
            "let x = 1;",
            "[picture: far](https://example.com/far.png)",
        ],
    );
    assert!(!doc.raw.contains("x()"));
    assert_eq!(doc.pictures.len(), 1);
}

#[test]
fn reader_epub_keeps_every_page_and_inner_headings() {
    let chapter = |title: &str| {
        format!(
            "<html><head><title>x</title></head><body><h1>{title}</h1><p>{}</p><h2>Inner</h2><p>More.</p><img src=\"../img/p.png\"/></body></html>",
            [PARA; 4].join(" ")
        )
    };
    let (c1, c2, picture) = (chapter("First Things"), chapter("Second Things"), png());
    let book = zipped(&[
        ("META-INF/container.xml", b"<container><rootfiles><rootfile full-path=\"OEBPS/content.opf\"/></rootfiles></container>"),
        ("OEBPS/content.opf", b"<package xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><metadata><dc:title>The Test Book</dc:title><dc:creator>A. Writer</dc:creator></metadata><manifest><item href=\"t/ch2.xhtml\" id=\"c2\"/><item id=\"c1\" href=\"t/ch1.xhtml\"/><item id=\"cover\" href=\"t/cover.xhtml\"/></manifest><spine><itemref idref=\"cover\"/><itemref idref=\"c1\"/><itemref idref=\"c2\"/></spine></package>"),
        ("OEBPS/t/cover.xhtml", b"<html><body><p>Cover words</p></body></html>"),
        ("OEBPS/t/ch1.xhtml", c1.as_bytes()),
        ("OEBPS/t/ch2.xhtml", c2.as_bytes()),
        ("OEBPS/img/p.png", &picture),
    ]);
    let doc = one("book.epub", &book);
    assert_eq!(doc.title, "The Test Book");
    assert_eq!(doc.author.as_deref(), Some("A. Writer"));
    assert_eq!(titles(&doc), vec!["First Things", "Second Things"]);
    assert!(doc.sections[0].text.contains("Cover words"));
    has(&doc, &["### Inner", "More.", "![[1.png]]"]);
    assert_eq!(doc.pictures.len(), 1);
}

#[test]
fn reader_docx_keeps_headings_lists_tables_and_notes() {
    let w = "xmlns:w=\"w\" xmlns:r=\"r\" xmlns:a=\"a\"";
    let p = |style: &str, text: &str| {
        format!("<w:p><w:pPr>{style}</w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>")
    };
    let body = format!(
        "<w:document {w}><w:body>{}{}<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl><w:p><w:hyperlink r:id=\"l\"><w:r><w:t>link</w:t></w:r></w:hyperlink><w:r><w:footnoteReference w:id=\"1\"/></w:r><w:r><w:drawing><a:blip r:embed=\"i\"/></w:drawing></w:r></w:p></w:body></w:document>",
        p("<w:pStyle w:val=\"Heading1\"/>", "Title here"),
        p(
            "<w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"3\"/></w:numPr>",
            "an item"
        ),
        p("", "left"),
        p("", "right"),
    );
    let styles = format!(
        "<w:styles {w}><w:style w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/></w:style></w:styles>"
    );
    let notes = format!(
        "<w:footnotes {w}><w:footnote w:id=\"1\">{}</w:footnote></w:footnotes>",
        p("", "the note")
    );
    let rels = "<Relationships><Relationship Id=\"l\" Type=\"x/hyperlink\" Target=\"https://e.com\" TargetMode=\"External\"/><Relationship Id=\"i\" Type=\"x/image\" Target=\"media/p.png\"/></Relationships>";
    let picture = png();
    let doc = one(
        "a.docx",
        &zipped(&[
            ("word/document.xml", body.as_bytes()),
            ("word/styles.xml", styles.as_bytes()),
            ("word/footnotes.xml", notes.as_bytes()),
            ("word/_rels/document.xml.rels", rels.as_bytes()),
            ("word/media/p.png", &picture),
        ]),
    );
    has(
        &doc,
        &[
            "# Title here",
            "- an item",
            "| left | right |",
            "[link](https://e.com)[^1]",
            "[^1]: the note",
            "![[1.png]]",
        ],
    );
}

#[test]
fn reader_pptx_and_odt() {
    let ns = "xmlns:p=\"p\" xmlns:a=\"a\" xmlns:r=\"r\"";
    let slide = format!(
        "<p:sld {ns}><p:sp><p:nvPr><p:ph type=\"title\"/></p:nvPr><a:p><a:r><a:t>Plan</a:t></a:r></a:p></p:sp><p:sp><a:p><a:r><a:t>First point</a:t></a:r></a:p></p:sp></p:sld>"
    );
    let notes = format!("<p:notes {ns}><p:sp><a:p><a:t>Say this</a:t></a:p></p:sp></p:notes>");
    let doc = one("a.pptx", &zipped(&[
        ("ppt/presentation.xml", format!("<p:presentation {ns}><p:sldIdLst><p:sldId id=\"256\" r:id=\"s\"/></p:sldIdLst></p:presentation>").as_bytes()),
        ("ppt/_rels/presentation.xml.rels", b"<Relationships><Relationship Id=\"s\" Type=\"x/slide\" Target=\"slides/slide1.xml\"/></Relationships>"),
        ("ppt/slides/slide1.xml", slide.as_bytes()),
        ("ppt/slides/_rels/slide1.xml.rels", b"<Relationships><Relationship Id=\"n\" Type=\"x/notesSlide\" Target=\"../notesSlides/n.xml\"/></Relationships>"),
        ("ppt/notesSlides/n.xml", notes.as_bytes()),
    ]));
    has(
        &doc,
        &["## Slide 1: Plan", "- First point", "**Notes:** Say this"],
    );

    let content = "<office:document-content xmlns:office=\"o\" xmlns:text=\"t\" xmlns:table=\"b\"><office:body><office:text><text:h text:outline-level=\"2\">Head</text:h><text:p>Some <text:span>words</text:span></text:p><text:list><text:list-item><text:p>item</text:p></text:list-item></text:list><table:table><table:table-row><table:table-cell><text:p>c</text:p></table:table-cell></table:table-row></table:table></office:text></office:body></office:document-content>";
    let doc = one(
        "a.odt",
        &zipped(&[
            ("mimetype", b"application/vnd.oasis.opendocument.text"),
            ("content.xml", content.as_bytes()),
        ]),
    );
    has(&doc, &["## Head", "Some words", "- item", "| c |"]);
}

#[test]
fn reader_spreadsheets_and_databases() {
    let doc = one("a.csv", b"name;n\n\"a;b\";2\n");
    assert_eq!(doc.raw, "| name | n |\n| --- | --- |\n| a;b | 2 |");

    let cell = |r: &str, v: &str| format!("<c r=\"{r}\" t=\"inlineStr\"><is><t>{v}</t></is></c>");
    let sheet = format!(
        "<worksheet><sheetData><row r=\"1\">{}{}</row></sheetData></worksheet>",
        cell("A1", "left"),
        cell("B1", "right")
    );
    let doc = one("a.xlsx", &zipped(&[
        ("[Content_Types].xml", b"<Types/>"),
        ("_rels/.rels", b"<Relationships><Relationship Id=\"r\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"),
        ("xl/workbook.xml", b"<workbook xmlns:r=\"r\"><sheets><sheet name=\"Costs\" sheetId=\"1\" r:id=\"a\"/></sheets></workbook>"),
        ("xl/_rels/workbook.xml.rels", b"<Relationships><Relationship Id=\"a\" Type=\"x/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>"),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
    ]));
    has(&doc, &["## Costs", "| left | right |"]);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE t(a, b); INSERT INTO t VALUES (1, 'x')")
        .unwrap();
    drop(db);
    has(
        &read_file(&path).unwrap()[0],
        &["## t", "| a | b |", "| 1 | x |"],
    );
}

#[test]
fn reader_chat_exports_give_one_source_per_conversation() {
    let gpt = r#"[{"title":"Plants","current_node":"c","mapping":{
        "r":{"parent":null,"message":null},
        "a":{"parent":"r","message":{"author":{"role":"user"},"content":{"content_type":"text","parts":["How often?"]}}},
        "old":{"parent":"a","message":{"author":{"role":"assistant"},"content":{"parts":["Dropped answer"]}}},
        "c":{"parent":"a","message":{"author":{"role":"assistant"},"content":{"parts":["Weekly.\n\n# Care\nLight."]}}}}},
      {"name":"Bread","chat_messages":[{"sender":"human","text":"Why rise?"},{"sender":"assistant","text":"Yeast."}]}]"#;
    let docs = read("conversations.json", gpt.as_bytes());
    assert_eq!(docs.len(), 2);
    assert_eq!(docs[0].title, "Plants");
    assert_eq!(docs[0].sections.len(), 1);
    assert!(!docs[0].raw.contains("Dropped"));
    let turns = crate::ai::kinds::turns(&docs[0].raw).unwrap();
    assert_eq!(turns.len(), 2);
    assert!(turns[0].own && turns[1].speaker == "ChatGPT");
    assert_eq!(
        crate::ai::kinds::turns(&docs[1].raw).unwrap()[1].speaker,
        "Claude"
    );
    // The same from the zip the export comes as.
    let zip = zipped(&[
        ("conversations.json", gpt.as_bytes()),
        ("chat.html", b"<html/>"),
    ]);
    assert_eq!(read("export.zip", &zip).len(), 2);
}

#[test]
fn reader_json_books_by_chapter_and_anything_else_whole() {
    let long = [PARA; 4].join(" ");
    let book = serde_json::json!({"title": "Deep", "author": "Bo", "year": 2020, "chapters": [
        {"title": "Start", "content": long}, {"title": "End", "content": long, "note": "n"}]});
    let doc = one("b.json", book.to_string().as_bytes());
    assert_eq!((doc.title.as_str(), doc.kind.as_str()), ("Deep", "book"));
    assert_eq!(titles(&doc), vec!["Start", "End"]);
    has(&doc, &["- year: 2020", "- note: n"]);

    let data = br#"{"settings":{"on":true,"names":["a","b"]},"users":[{"id":1,"n":"x"},{"id":2,"n":"y"}]}"#;
    let doc = one("d.json", data);
    has(
        &doc,
        &[
            "## settings",
            "- on: true",
            "### names",
            "- a\n- b",
            "| id | n |",
            "| 2 | y |",
        ],
    );
    let lines = one("d.jsonl", b"{\"a\":1}\n{\"a\":2}\n");
    has(&lines, &["| a |", "| 2 |"]);
}

#[test]
fn reader_archive_reads_each_file_and_names_the_rest() {
    let docs = read(
        "a.zip",
        &zipped(&[
            ("one.txt", PARA.as_bytes()),
            ("x/two.md", b"Two words"),
            ("p.exe", b"MZ\0\0"),
        ]),
    );
    assert_eq!(docs.len(), 2);
    assert!(docs[0].raw.contains("p.exe"));
}

#[test]
fn reader_rtf_text() {
    let doc = one(
        "a.rtf",
        br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}\f0 Caf\'e9 \u8212? done\par Next {\b bold}}",
    );
    assert_eq!(doc.raw, "Caf\u{e9} \u{2014} done\n\nNext bold");
}

/// A PDF of one page per content stream, each with a font and one small grey picture.
fn pdf(pages: &[&str]) -> Vec<u8> {
    use lopdf::{Document, Object, Stream, dictionary};
    let mut doc = Document::with_version("1.5");
    let tree = doc.new_object_id();
    let font = doc.add_object(
        dictionary! {"Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica"},
    );
    let image = doc.add_object(Stream::new(
        dictionary! {"Type" => "XObject", "Subtype" => "Image", "Width" => 100, "Height" => 100, "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8},
        vec![128; 10_000],
    ));
    let kids: Vec<Object> = pages
        .iter()
        .map(|content| {
            let content = doc.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
            doc.add_object(dictionary! {
                "Type" => "Page", "Parent" => tree, "Contents" => content,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Resources" => dictionary! {"Font" => dictionary! {"F1" => font}, "XObject" => dictionary! {"Im" => image}},
            })
            .into()
        })
        .collect();
    let count = kids.len() as i64;
    doc.objects.insert(
        tree,
        Object::Dictionary(dictionary! {"Type" => "Pages", "Kids" => kids, "Count" => count}),
    );
    let root = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => tree});
    doc.trailer.set("Root", root);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn reader_pdf_has_text_pictures_drawings_and_scans() {
    let words = "BT /F1 12 Tf 72 720 Td (These are the words of the first page here) Tj ET";
    let caption = "BT /F1 12 Tf 72 300 Td (Figure 1 shows the grey square below these words) Tj ET q 200 0 0 200 72 400 cm /Im Do Q";
    let lines: String = (0..30)
        .map(|i| format!("72 {} m 400 {} l S ", 200 + i * 8, 200 + i * 8))
        .collect();
    let drawing = format!("{words} {lines}");
    let scan = "q 612 0 0 792 0 0 cm /Im Do Q";
    let doc = one("a.pdf", &pdf(&[words, caption, &drawing, scan]));
    has(
        &doc,
        &[
            "%%p. 1%%",
            "first page",
            "%%p. 2%%",
            "![[1.png]]\n\nFigure 1",
            "%%p. 3%%",
            "![[2.png]]",
            "%%p. 4%%",
            "![[3.jpg]]",
        ],
    );
    assert_eq!(doc.pictures.len(), 3);
    assert!(
        doc.pictures
            .iter()
            .all(|p| image_extension(&p.bytes).is_some())
    );
}
