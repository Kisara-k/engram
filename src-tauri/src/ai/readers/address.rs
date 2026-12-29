//! A page of the web as a source: which addresses may be opened, the one request that opens one,
//! and the readable part of what comes back. Only the window's own command starts a request
//! (`engine::page`); the Assistant and connected agents have no way to it.

use super::{SourceDoc, detect, pdf, re, web, word_count};
use crate::error::{AppError, Result};
use dom_smoothie::{Readability, dom_query::Document};
use encoding_rs::Encoding;
use regex::Regex;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, CONTENT_TYPE, LOCATION};
use reqwest::{Client, Response, StatusCode, Url, redirect};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::ops::Range;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

const LONGEST: usize = 2_000;
const REDIRECTS: usize = 5;
const MAX_BYTES: usize = 15 * 1024 * 1024;
const CONNECT: Duration = Duration::from_secs(10);
/// For the whole page, its redirects included.
const TOTAL: Duration = Duration::from_secs(30);
/// A page with fewer words than this has not given its text.
const ENOUGH: usize = 25;

const LOCAL: &str =
    "This address is on your own computer or network. Engram opens only public pages.";
const LOGIN: &str = "This page asks for a login or turns programs away. Open it in your browser, copy its text and paste it here.";
const NO_TEXT: &str = "This page gave no text. It may need a login, or build its text with scripts. Open it in your browser, copy its text and paste it here.";
const NOT_REACHED: &str = "The page could not be reached. Check the address and your connection.";

/// The address a person typed or pasted, when it is one Engram may open.
pub fn parse(text: &str) -> Result<Url> {
    let text = text.trim();
    let unfit = || AppError::invalid("This is not a web address.");
    if text.is_empty() || text.len() > LONGEST || text.contains(char::is_whitespace) {
        return Err(unfit());
    }
    let whole = match text.contains("://") {
        true => text.to_string(),
        false => format!("https://{text}"),
    };
    let mut url = Url::parse(&whole).map_err(|_| unfit())?;
    url.set_fragment(None);
    allowed(&url)?;
    Ok(url)
}

/// Asked of the address given and of every one it leads on to.
fn allowed(url: &Url) -> Result<()> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(AppError::invalid(
            "Only addresses that start with http or https can be added.",
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::invalid(
            "This address holds a name or password. Remove it from the address first.",
        ));
    }
    let host = url.host_str().unwrap_or_default().trim_end_matches('.');
    // An address in numbers, however it was written, has its usual form by now.
    if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
        return match is_public(ip) {
            true => Ok(()),
            false => Err(AppError::invalid(LOCAL)),
        };
    }
    let local = [
        "localhost",
        "local",
        "internal",
        "lan",
        "home",
        "corp",
        "home.arpa",
    ]
    .iter()
    .any(|end| host == *end || host.ends_with(&format!(".{end}")));
    if local || !host.contains('.') {
        return Err(AppError::invalid(LOCAL));
    }
    Ok(())
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_documentation()
        || a == 0
        || a >= 240
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19)))
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    let v4 = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        is_public_v4(Ipv4Addr::new(a, b, c, d))
    };
    if let Some(inner) = ip.to_ipv4_mapped() {
        return is_public_v4(inner);
    }
    match s[0] {
        // Ways to write an IPv4 address: the one inside counts.
        0x64 if s[1] == 0xff9b && s[2..6] == [0; 4] => v4(s[6], s[7]),
        0x2002 => v4(s[1], s[2]),
        // Tunnels and other special uses, and the range for documentation.
        0x2001 => s[1] >= 0x200 && s[1] != 0xdb8,
        // Everything else public lies in 2000::/3.
        first => first & 0xe000 == 0x2000,
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

#[derive(Debug)]
struct LocalNetwork;

impl std::fmt::Display for LocalNetwork {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(LOCAL)
    }
}

impl std::error::Error for LocalNetwork {}

/// Looks names up and passes on only public addresses. The connection goes to exactly these, so a
/// name cannot turn into a local address between the check and the request.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|a| is_public(a.ip()))
                .collect();
            if found.is_empty() {
                return Err(Box::new(LocalNetwork) as Box<dyn std::error::Error + Send + Sync>);
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// Without a proxy, which would look names up itself; without cookies, which this build of the
/// library does not have; redirects are followed by hand so that each is checked.
fn client() -> reqwest::ClientBuilder {
    Client::builder()
        .user_agent("Mozilla/5.0 (compatible; Engram)")
        .no_proxy()
        .referer(false)
        .redirect(redirect::Policy::none())
        .connect_timeout(CONNECT)
}

fn plain(e: reqwest::Error) -> AppError {
    let mut cause: Option<&dyn std::error::Error> = Some(&e);
    while let Some(now) = cause {
        if now.is::<LocalNetwork>() {
            return AppError::invalid(LOCAL);
        }
        cause = now.source();
    }
    AppError::invalid(match e.is_timeout() {
        true => "The page took too long to answer.",
        false => NOT_REACHED,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Html,
    Pdf,
    Text,
}

/// What an address gave, as it was.
#[derive(Debug)]
pub struct Page {
    address: Url,
    kind: Kind,
    bytes: Vec<u8>,
}

/// Opens a page once.
pub async fn fetch(address: &str) -> Result<Page> {
    let url = parse(address)?;
    let client = client()
        .dns_resolver(Arc::new(PublicOnly))
        .build()
        .map_err(plain)?;
    in_time(follow(&client, url, allowed)).await
}

async fn in_time(work: impl Future<Output = Result<Page>>) -> Result<Page> {
    tokio::time::timeout(TOTAL, work)
        .await
        .unwrap_or_else(|_| Err(AppError::invalid("The page took too long to answer.")))
}

async fn follow(client: &Client, mut url: Url, may: fn(&Url) -> Result<()>) -> Result<Page> {
    for _ in 0..=REDIRECTS {
        may(&url)?;
        let answer = client
            .get(url.clone())
            .header(
                ACCEPT,
                "text/html,application/xhtml+xml,application/pdf;q=0.9,text/plain;q=0.8",
            )
            .send()
            .await
            .map_err(plain)?;
        if !answer.status().is_redirection() {
            return take(answer, url).await;
        }
        let next = answer.headers().get(LOCATION).and_then(|l| l.to_str().ok());
        url = next
            .and_then(|l| url.join(l).ok())
            .ok_or_else(|| AppError::invalid(NOT_REACHED))?;
        url.set_fragment(None);
    }
    Err(AppError::invalid(
        "This address leads on to too many others.",
    ))
}

async fn take(mut answer: Response, address: Url) -> Result<Page> {
    match answer.status() {
        s if s.is_success() => {}
        StatusCode::NOT_FOUND | StatusCode::GONE => {
            return Err(AppError::invalid("There is no page at this address."));
        }
        s if s.is_client_error() => return Err(AppError::invalid(LOGIN)),
        _ => {
            return Err(AppError::invalid(
                "The site has a problem and gave no page. Try again later.",
            ));
        }
    }
    let told = answer
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_ascii_lowercase();
    let kind = kind_of(&told).ok_or_else(|| {
        AppError::invalid(
            "This address gives a file and no page. Download the file and add it instead.",
        )
    })?;
    let too_large = || AppError::invalid("This page is larger than 15 MB.");
    if answer
        .content_length()
        .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(plain)? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }
    if kind != Kind::Pdf
        && let Some(encoding) = charset(&told)
    {
        bytes = encoding.decode(&bytes).0.into_owned().into_bytes();
    }
    Ok(Page {
        address,
        kind,
        bytes,
    })
}

fn kind_of(told: &str) -> Option<Kind> {
    match told.split(';').next().unwrap_or_default().trim() {
        "text/html" | "application/xhtml+xml" => Some(Kind::Html),
        "application/pdf" => Some(Kind::Pdf),
        "text/plain" | "text/markdown" => Some(Kind::Text),
        _ => None,
    }
}

fn charset(told: &str) -> Option<&'static Encoding> {
    let named = told.split_once("charset=")?.1;
    let named = named.split(';').next()?.trim().trim_matches(['"', '\'']);
    Encoding::for_label(named.as_bytes())
}

/// What a kept page starts with, before a line saying where it is from and what it is.
const MARK: &[u8] = b"engram-page ";

#[derive(Serialize, Deserialize)]
struct Head {
    address: String,
    kind: Kind,
}

impl Page {
    /// The page as a file, so that what is added is what was shown and nothing is opened twice.
    pub fn kept(&self) -> Vec<u8> {
        let head = Head {
            address: self.address.to_string(),
            kind: self.kind,
        };
        let head = serde_json::to_vec(&head).unwrap_or_default();
        [MARK, &head, b"\n", &self.bytes].concat()
    }

    /// The page such a file holds; `None` for any other file.
    pub fn reopen(file: &[u8]) -> Option<Page> {
        let rest = file.strip_prefix(MARK)?;
        let line = rest.iter().position(|b| *b == b'\n')?;
        let head: Head = serde_json::from_slice(&rest[..line]).ok()?;
        Some(Page {
            address: Url::parse(&head.address).ok()?,
            kind: head.kind,
            bytes: rest[line + 1..].to_vec(),
        })
    }

    pub fn read(&self) -> Result<SourceDoc> {
        let stem = self.address.host_str().unwrap_or("Page").to_string();
        let mut doc = match self.kind {
            Kind::Pdf => pdf::read(self.bytes.clone(), &stem)?,
            Kind::Html => {
                let source =
                    super::text::decode(&self.bytes).ok_or_else(|| AppError::invalid(NO_TEXT))?;
                let (title, body) = main_text(&source, &self.address);
                let mut doc = web::page(&source, &body, &self.address, &stem)?;
                doc.title = title.unwrap_or(doc.title);
                if word_count(&doc.raw) < ENOUGH {
                    return Err(AppError::invalid(match PASSWORD.is_match(&source) {
                        true => LOGIN,
                        false => NO_TEXT,
                    }));
                }
                doc
            }
            Kind::Text => {
                let file = detect::File {
                    stem: &stem,
                    extension: "txt",
                    path: None,
                };
                detect::read(&file, self.bytes.clone())?
                    .into_iter()
                    .next()
                    .ok_or_else(|| AppError::invalid(NO_TEXT))?
            }
        };
        doc.address = Some(self.address.to_string());
        Ok(doc)
    }
}

static PASSWORD: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?i)<input\b[^>]*type\s*=\s*["']?password"#));
/// What never holds text of the page, and may hold marks that look like elements.
static UNSEEN: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?is)<!--.*?-->|<script\b.*?</script\s*>|<style\b.*?</style\s*>|<noscript\b.*?</noscript\s*>|<template\b.*?</template\s*>",
    )
});
static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<[^>]*>"));

/// Where the elements of a name are, the outermost of each.
fn elements(html: &str, name: &str) -> Vec<Range<usize>> {
    let tags = re(&format!(r"(?is)<(/?){name}(?:\s[^>]*)?>"));
    let mut found = Vec::new();
    let (mut depth, mut start) = (0, 0);
    for tag in tags.captures_iter(html) {
        let whole = tag.get(0).expect("the match itself");
        if tag[1].is_empty() {
            if depth == 0 {
                start = whole.start();
            }
            depth += 1;
        } else if depth > 0 {
            depth -= 1;
            if depth == 0 {
                found.push(start..whole.end());
            }
        }
    }
    found
}

fn words(html: &str) -> usize {
    word_count(&TAG.replace_all(html, " "))
}

/// What stands in the text of a page and is not part of it: ways around the site, buttons, and the
/// marks and lists of references.
const CLUTTER: &str = "script, style, noscript, template, nav, aside, footer, button, dialog, form, \
    [role=navigation], [role=menu], [role=search], [hidden], .noprint, .ambox, .navbox, .mw-editsection, \
    .mw-jump-link, .interlanguage-link, .hatnote, sup.reference, .reflist, .references, .refbegin, \
    .mw-references-wrap";

/// The title and the text of a page, without what surrounds it.
fn main_text(source: &str, address: &Url) -> (Option<String>, String) {
    let marked = main_part(source);
    let document = Document::from(source);
    document.select(CLUTTER).remove();
    // A picture that leads somewhere is a picture.
    for link in document.select("a:has(img)").iter() {
        link.replace_with_html(link.inner_html());
    }
    let article = Readability::with_document(document, Some(address.as_str()), None)
        .and_then(|mut page| page.parse())
        .ok();
    match article {
        // What finds the article can also take a small part of the page for it.
        Some(found) if words(&found.content) * 3 >= words(&marked).max(ENOUGH) => {
            let title = found.title.trim().to_string();
            (
                Some(title).filter(|t| !t.is_empty()),
                found.content.to_string(),
            )
        }
        _ => (None, marked),
    }
}

/// The part of a page that is its text: the article or main element when the page marks one that
/// holds most of it, without menus and the like. A page that marks nothing is read whole.
fn main_part(source: &str) -> String {
    let seen = UNSEEN.replace_all(source, "").into_owned();
    let mut rest = seen.clone();
    for name in ["nav", "aside", "footer", "button", "dialog"] {
        for at in elements(&rest, name).into_iter().rev() {
            rest.replace_range(at, "");
        }
    }
    let all = words(&rest);
    // Some pages put everything into one of those.
    if all < ENOUGH {
        return seen;
    }
    for name in ["article", "main"] {
        let longest = elements(&rest, name)
            .into_iter()
            .map(|at| &rest[at])
            .max_by_key(|part| words(part));
        if let Some(part) = longest
            && words(part) >= ENOUGH
            && words(part) * 3 >= all
        {
            return part.to_string();
        }
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    const PARA: &str = "Attention is a finite resource and every switch between tasks leaves a residue that lowers the quality of the next stretch of work for some minutes afterwards, as studies show.";

    fn page(html: &str) -> Page {
        Page {
            address: Url::parse("https://example.org/posts/focus").unwrap(),
            kind: Kind::Html,
            bytes: html.as_bytes().to_vec(),
        }
    }

    #[test]
    fn address_takes_public_web_addresses_only() {
        assert_eq!(
            parse(" https://example.org/a?b=1#part ").unwrap().as_str(),
            "https://example.org/a?b=1"
        );
        assert_eq!(
            parse("example.org/a").unwrap().as_str(),
            "https://example.org/a"
        );
        assert!(parse("http://93.184.216.34/").is_ok());
        for refused in [
            "",
            "two words",
            "file:///C:/secret.txt",
            "ftp://example.org/a",
            "javascript://example.org/%0aalert(1)",
            "https://user:secret@example.org/",
            "mailto:someone@example.org",
            "http://localhost:8080/",
            "localhost",
            "http://app.localhost./",
            "http://printer/",
            "http://nas.local/",
            "http://router.home.arpa/",
            "http://127.0.0.1/",
            // The same address in other writings.
            "http://2130706433/",
            "http://0x7f.1/",
            "http://0177.0.0.1/",
            "http://[::1]/",
            "http://[::ffff:192.168.1.1]/",
            "http://169.254.169.254/latest/meta-data",
        ] {
            assert!(parse(refused).is_err(), "{refused}");
        }
    }

    #[test]
    fn address_knows_local_networks() {
        for local in [
            "0.0.0.0",
            "10.1.2.3",
            "100.64.0.1",
            "172.16.0.1",
            "192.168.0.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12::1",
            "ff02::1",
            "2001:db8::1",
            "2001::1",
            "2002:c0a8:0101::1",
            "64:ff9b::a00:1",
            "::ffff:10.0.0.1",
        ] {
            assert!(!is_public(local.parse().unwrap()), "{local}");
        }
        for public in [
            "1.1.1.1",
            "172.32.0.1",
            "100.128.0.1",
            "2606:4700::1111",
            "2001:4860:4860::8888",
            "64:ff9b::101:101",
        ] {
            assert!(is_public(public.parse().unwrap()), "{public}");
        }
    }

    #[tokio::test]
    async fn address_a_name_that_leads_home_is_refused() {
        let client = client().dns_resolver(Arc::new(PublicOnly)).build().unwrap();
        // Past the check of the name, as a public name with a local address would be.
        let url = Url::parse("http://localhost:9/").unwrap();
        let error = follow(&client, url, |_| Ok(())).await.unwrap_err();
        assert_eq!(error.message, LOCAL);
    }

    /// Answers each request with the next of the given answers.
    async fn site(answers: Vec<String>) -> Url {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async move {
            for answer in answers {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut asked = [0; 4096];
                let read = stream.read(&mut asked).await.unwrap();
                let asked = String::from_utf8_lossy(&asked[..read]).to_lowercase();
                assert!(!asked.contains("cookie:") && !asked.contains("referer:"));
                let _ = stream.write_all(answer.as_bytes()).await;
            }
        });
        Url::parse(&url).unwrap()
    }

    fn answer(status: &str, head: &str, body: &str) -> String {
        format!(
            "HTTP/1.1 {status}\r\n{head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[tokio::test]
    async fn address_follows_and_checks_redirects() {
        let client = client().build().unwrap();
        let anywhere: fn(&Url) -> Result<()> = |_| Ok(());
        let on = |to: &str| {
            let head = format!("Set-Cookie: a=b\r\nLocation: {to}");
            answer("302 Found", &head, "")
        };
        let text = answer("200 OK", "Content-Type: text/plain; charset=utf-8", PARA);
        let url = site(vec![on("/next"), text]).await;
        let page = follow(&client, url.clone(), anywhere).await.unwrap();
        assert_eq!(page.address.path(), "/next");
        assert_eq!(page.read().unwrap().raw, PARA);

        // A page may not lead to an address that could not have been given.
        let url = site(vec![on("http://192.168.0.1/admin")]).await;
        let only_first: fn(&Url) -> Result<()> = |url| match url.path() {
            "/" => Ok(()),
            _ => allowed(url),
        };
        let error = follow(&client, url, only_first).await.unwrap_err();
        assert_eq!(error.message, LOCAL);

        let url = site(vec![on("/again"); REDIRECTS + 1]).await;
        let error = follow(&client, url, anywhere).await.unwrap_err();
        assert!(error.message.contains("too many"));
    }

    #[tokio::test]
    async fn address_says_plainly_why_there_is_no_page() {
        let client = client().build().unwrap();
        for (status, head, says) in [
            ("404 Not Found", "Content-Type: text/html", "no page"),
            ("403 Forbidden", "Content-Type: text/html", "login"),
            ("500 Oops", "Content-Type: text/html", "problem"),
            ("200 OK", "Content-Type: application/zip", "Download"),
        ] {
            let url = site(vec![answer(status, head, "x")]).await;
            let error = follow(&client, url, |_| Ok(())).await.unwrap_err();
            assert!(error.message.contains(says), "{}", error.message);
        }
        let large = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n",
            MAX_BYTES + 1
        );
        let url = site(vec![large]).await;
        let error = follow(&client, url, |_| Ok(())).await.unwrap_err();
        assert!(error.message.contains("15 MB"));
    }

    #[test]
    fn address_page_is_its_article_with_whole_addresses() {
        let html = format!(
            "<html><head><title>Focus</title><meta name='author' content='Ada'></head><body>\
             <script>var a = '<article>';</script>\
             <nav><a href='/'>Home</a> Subscribe now</nav>\
             <article><h1>Focus</h1><p>{PARA}</p>\
             <figure><img src='/p.png' alt='A plot'><img src='/dot.gif'></figure>\
             <aside>Related posts</aside><p>See <a href='https://example.net/x'>this</a>.</p></article>\
             <article>Another teaser</article><footer>Imprint</footer></body></html>"
        );
        let kept = page(&html).kept();
        let doc = Page::reopen(&kept).unwrap().read().unwrap();
        assert_eq!(doc.title, "Focus");
        assert_eq!(doc.author.as_deref(), Some("Ada"));
        assert_eq!(doc.kind, "article");
        assert_eq!(
            doc.address.as_deref(),
            Some("https://example.org/posts/focus")
        );
        for part in [
            PARA,
            "[picture: A plot](https://example.org/p.png)",
            "[this](https://example.net/x)",
        ] {
            assert!(doc.raw.contains(part), "missing {part} in {}", doc.raw);
        }
        for part in ["Subscribe", "Related", "teaser", "Imprint", "dot.gif"] {
            assert!(!doc.raw.contains(part), "{part} in {}", doc.raw);
        }
        assert!(Page::reopen(b"# A note").is_none());
    }

    #[test]
    fn address_page_without_marks_is_read_whole() {
        let doc = page(&format!("<div>{PARA}</div>")).read().unwrap();
        assert!(doc.raw.contains(PARA));
        // A small article beside a long text is not the page.
        let html = format!("<article>{PARA}</article><p>{}</p>", [PARA; 5].join(" "));
        assert_eq!(page(&html).read().unwrap().raw.matches(PARA).count(), 6);
    }

    #[test]
    fn address_page_leaves_out_what_surrounds_its_text() {
        let html = format!(
            "<html><head><title>Focus - Wikipedia</title></head><body><div id=content><h1>Focus</h1>\
            <div class=lang><ul><li class=interlanguage-link><a href=/de>Deutsch</a></li></ul></div>\
            <p>{PARA}<sup class=reference>[1]</sup></p><h2>History<span class=mw-editsection>[edit]</span></h2>\
            <p>{PARA}</p><p>{PARA}</p><h2>References</h2><ol class=references><li>Lovelace, 1843</li></ol>\
            </div></body></html>"
        );
        let doc = page(&html).read().unwrap();
        assert!(doc.title.starts_with("Focus"));
        assert_eq!(doc.raw.matches(PARA).count(), 3, "{}", doc.raw);
        assert!(doc.raw.contains("History"));
        for part in ["Deutsch", "[1]", "[edit]", "Lovelace"] {
            assert!(!doc.raw.contains(part), "{part} in {}", doc.raw);
        }
    }

    #[test]
    fn address_page_without_text_says_what_to_do() {
        let login = page("<body><form>Sign in <input type='password'></form></body>");
        assert_eq!(login.read().unwrap_err().message, LOGIN);
        let empty = page("<body><noscript>Turn on scripts</noscript><div id=app></div></body>");
        assert_eq!(empty.read().unwrap_err().message, NO_TEXT);
    }

    #[test]
    fn address_is_out_of_reach_for_agents_and_the_assistant() {
        for code in [
            include_str!("../../link/functions.rs"),
            include_str!("../../link/mod.rs"),
            include_str!("../assistant.rs"),
        ] {
            assert!(!code.contains("page_fetch") && !code.contains("readers::address"));
        }
    }
}
