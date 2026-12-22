//! The `vault` URI scheme: the bytes of an image inside the open vault, for the webview. The UI
//! addresses one with `convertFileSrc(path, "vault")`, `path` being vault-relative; on Windows that
//! is `http://vault.localhost/<percent-encoded path>`. Nothing but images is ever served.

use crate::engine::Engine;
use crate::vault::{self, Vault};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

pub const SCHEME: &str = "vault";

/// An SVG opened as a page of its own must not run anything.
const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

pub fn protocol<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let engine = context
        .app_handle()
        .try_state::<Engine>()
        .map(|engine| engine.inner().clone());
    let path = request.uri().path().to_string();
    // Reading a large picture must not hold up the window.
    tauri::async_runtime::spawn_blocking(move || {
        let vault = engine.and_then(|engine| engine.vault_files().ok());
        responder.respond(serve(vault.as_ref(), &path));
    });
}

/// Answers the path of a request. Every refusal is the same "not found".
fn serve(vault: Option<&Vault>, uri_path: &str) -> Response<Vec<u8>> {
    let found = vault.and_then(|vault| image(vault, uri_path));
    let mut response = Response::builder().header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    let body = match found {
        Some((bytes, mime)) => {
            response = response
                .header(header::CONTENT_TYPE, mime)
                .header(header::CONTENT_SECURITY_POLICY, POLICY)
                .header(header::CACHE_CONTROL, "no-cache");
            bytes
        }
        None => {
            response = response.status(StatusCode::NOT_FOUND);
            Vec::new()
        }
    };
    response.body(body).expect("the headers are fixed text")
}

fn image(vault: &Vault, uri_path: &str) -> Option<(Vec<u8>, &'static str)> {
    let rel = vault::normalize_rel(&decode(uri_path.strip_prefix('/')?)?).ok()?;
    let mime = image_type(&rel)?;
    // `abs` refuses what leads outside the vault, also through a junction or link.
    let bytes = std::fs::read(vault.abs(&rel).ok()?).ok()?;
    Some((bytes, mime))
}

fn image_type(rel: &str) -> Option<&'static str> {
    let (_, ext) = rel.rsplit_once('.')?;
    Some(match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// Percent-decoding, once. `None` for a broken escape or bytes that are not UTF-8.
fn decode(path: &str) -> Option<String> {
    let mut out = Vec::with_capacity(path.len());
    let mut bytes = path.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let hex = |b: Option<u8>| char::from(b?).to_digit(16);
            let (high, low) = (hex(bytes.next())?, hex(bytes.next())?);
            out.push((high * 16 + low) as u8);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn assets_serve_only_images_inside_the_vault() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Brain");
        fs::create_dir_all(root.join("Attachments")).unwrap();
        fs::write(root.join("Attachments/a map.PNG"), b"png").unwrap();
        fs::write(root.join("Attachments/é.svg"), b"<svg/>").unwrap();
        fs::write(root.join("Note.md"), "text").unwrap();
        fs::write(dir.path().join("outside.png"), b"no").unwrap();
        let vault = Vault::open(&root).unwrap();
        let get = |path: &str| serve(Some(&vault), path);

        // As `convertFileSrc` writes it: the whole path is one encoded segment.
        let found = get("/Attachments%2Fa%20map.PNG");
        assert_eq!(found.status(), StatusCode::OK);
        assert_eq!(found.body(), b"png");
        assert_eq!(found.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(found.headers()[header::CONTENT_SECURITY_POLICY], POLICY);
        assert_eq!(
            get("/Attachments/%C3%A9.svg").headers()[header::CONTENT_TYPE],
            "image/svg+xml"
        );

        let outside = dir.path().join("outside.png").display().to_string();
        let absolute = format!("/{}", outside.replace('\\', "%5C").replace(':', "%3A"));
        for refused in [
            "/Note.md",
            "/..%2Foutside.png",
            "/../outside.png",
            "/Attachments%2F..%2F..%2Foutside.png",
            "/%2E%2E%5Coutside.png",
            "/%252E%252E%252Foutside.png",
            "/%2Foutside.png",
            absolute.as_str(),
            "/Attachments",
            "/missing.png",
            "/bad%2.png",
            "/",
        ] {
            let response = get(refused);
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{refused}");
            assert!(response.body().is_empty(), "{refused}");
        }
        assert_eq!(serve(None, "/x.png").status(), StatusCode::NOT_FOUND);
    }

    #[cfg(windows)]
    #[test]
    fn assets_refuse_a_junction_that_leads_outside() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Brain");
        let out = dir.path().join("out");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(out.join("x.png"), b"no").unwrap();
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([root.join("j"), out])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        let vault = Vault::open(&root).unwrap();
        assert_eq!(
            serve(Some(&vault), "/j%2Fx.png").status(),
            StatusCode::NOT_FOUND
        );
    }
}
