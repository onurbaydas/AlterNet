//! Serves `alter://` pages to the sandboxed frame.
//!
//! Every response carries a content security policy that confines the page to
//! its own site, so a page can neither load anything from the ordinary web nor
//! find out whether other sites are reachable from here.

use crate::state::State;
use alternet_core::client::Page;
use alternet_core::names::{percent_decode, percent_encode};
use alternet_core::types::DirEntry;
use alternet_core::{AlterNetError, Author, util};
use std::sync::atomic::Ordering;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager};

/// Files larger than this are refused; the complete site can be downloaded instead.
const MAX_FILE: u64 = 64 * 1024 * 1024;

/// Tells the browser window about navigation and links leaving the site.
const BRIDGE: &str = include_str!("bridge.js");

/// Address of a page as the web view expects it.
pub fn frame_url(author: &Author, path: &str) -> String {
    let path = percent_encode(path.trim_start_matches('/'), b"/");
    format!("{}/{path}", origin(author))
}

fn origin(author: &Author) -> String {
    // The Windows web view knows no custom schemes; there they become host names.
    if cfg!(windows) {
        format!("http://alter.{}", author.host())
    } else {
        format!("alter://{}", author.host())
    }
}

pub async fn respond(app: &AppHandle, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let state = app.state::<State>();
    let scripts = state.scripts.load(Ordering::Relaxed);
    let uri = request.uri();
    let Some(author) = uri.host().and_then(|h| h.parse::<Author>().ok()) else {
        return build(StatusCode::BAD_REQUEST, "text/plain", None, Vec::new());
    };
    let page = Policy::new(&author, scripts);
    if request.method() != "GET" {
        return page.message(StatusCode::METHOD_NOT_ALLOWED, "Only reading is possible");
    }
    let Some(path) = percent_decode(uri.path()) else {
        return page.message(StatusCode::BAD_REQUEST, "Invalid address");
    };
    let client = match state.client() {
        Ok(client) => client,
        Err(_) => return page.message(StatusCode::SERVICE_UNAVAILABLE, "Not connected yet"),
    };
    match client.read(author, &path, MAX_FILE).await {
        // Without the slash, relative links would lead one level too high.
        Ok(Page::File { name, .. })
            if name == "index.html" && !path.ends_with('/') && !path.ends_with("index.html") =>
        {
            redirect(&frame_url(&author, &format!("{path}/")))
        }
        Ok(Page::Directory(_)) if !path.ends_with('/') => {
            redirect(&frame_url(&author, &format!("{path}/")))
        }
        Ok(Page::File {
            media_type, data, ..
        }) => page.file(media_type, data),
        Ok(Page::Directory(entries)) => page.html(StatusCode::OK, &listing(&path, &entries)),
        Err(e) => {
            let status = match e {
                AlterNetError::NotFound(_) => StatusCode::NOT_FOUND,
                AlterNetError::PassphraseRequired => StatusCode::UNAUTHORIZED,
                _ => StatusCode::BAD_GATEWAY,
            };
            page.message(status, &e.to_string())
        }
    }
}

struct Policy {
    header: String,
    nonce: Option<String>,
}

impl Policy {
    fn new(author: &Author, scripts: bool) -> Self {
        let origin = origin(author);
        // With scripts switched off only the bridge runs, identified by a nonce
        // the page cannot guess.
        let nonce = (!scripts).then(|| {
            util::os_random::<16>()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        });
        let script_src = match &nonce {
            Some(nonce) => format!("'nonce-{nonce}'"),
            None => format!("{origin} 'unsafe-inline' 'unsafe-eval' blob: data:"),
        };
        Self {
            header: format!(
                "default-src {origin} data: blob:; script-src {script_src}; \
                 style-src {origin} 'unsafe-inline' data:; object-src 'none'; \
                 base-uri {origin}; form-action {origin}; webrtc 'block'; \
                 sandbox allow-scripts allow-forms"
            ),
            nonce,
        }
    }

    fn file(&self, media_type: &str, data: Vec<u8>) -> Response<Vec<u8>> {
        let data = if media_type.starts_with("text/html") {
            self.with_bridge(data)
        } else {
            data
        };
        build(StatusCode::OK, media_type, Some(&self.header), data)
    }

    fn html(&self, status: StatusCode, body: &str) -> Response<Vec<u8>> {
        let page = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\">\
             <meta name=\"color-scheme\" content=\"light dark\"><style>\
             body{{font:16px/1.6 system-ui,sans-serif;max-width:44rem;margin:3rem auto;padding:0 1rem}}\
             table{{width:100%;border-collapse:collapse}}td{{padding:.3rem 0}}\
             td:last-child{{text-align:right;opacity:.7}}</style></head><body>{body}</body></html>"
        );
        let data = self.with_bridge(page.into_bytes());
        build(status, "text/html; charset=utf-8", Some(&self.header), data)
    }

    fn message(&self, status: StatusCode, text: &str) -> Response<Vec<u8>> {
        let title = status.canonical_reason().unwrap_or("Error");
        self.html(
            status,
            &format!(
                "<title>{title}</title><h1>{title}</h1><p>{}</p>",
                escape(text)
            ),
        )
    }

    fn with_bridge(&self, html: Vec<u8>) -> Vec<u8> {
        let nonce = self
            .nonce
            .as_ref()
            .map_or(String::new(), |n| format!(" nonce=\"{n}\""));
        let script = format!("<script{nonce}>{BRIDGE}</script>");
        let at = insertion_point(&html);
        [&html[..at], script.as_bytes(), &html[at..]].concat()
    }
}

/// Position right after `<head>`, `<html>` or the doctype, whichever comes
/// first in this order. The doctype must stay in front.
fn insertion_point(html: &[u8]) -> usize {
    let start = &html[..html.len().min(16 * 1024)];
    let lower = start.to_ascii_lowercase();
    for tag in [&b"<head"[..], b"<html", b"<!doctype"] {
        let mut from = 0;
        while let Some(i) = find(&lower[from..], tag).map(|i| i + from) {
            let after = i + tag.len();
            // `<header>` is not `<head>`.
            if lower
                .get(after)
                .is_some_and(|b| *b == b'>' || b.is_ascii_whitespace())
                && let Some(end) = find(&lower[after..], b">")
            {
                return after + end + 1;
            }
            from = after;
        }
    }
    0
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn build(
    status: StatusCode,
    media_type: &str,
    policy: Option<&str>,
    body: Vec<u8>,
) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, media_type)
        .header(
            header::CONTENT_SECURITY_POLICY,
            policy.unwrap_or("default-src 'none'; sandbox"),
        )
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::REFERRER_POLICY, "no-referrer")
        .header(header::CACHE_CONTROL, "no-store")
        .header(
            "Permissions-Policy",
            "camera=(), microphone=(), geolocation=(), display-capture=(), usb=(), serial=(), \
             bluetooth=(), hid=(), clipboard-read=()",
        )
        // Sandboxed pages have no origin of their own, so fonts and modules of the
        // same site need this. Other sites are kept out by their policy.
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(body)
        .expect("all headers are valid")
}

fn redirect(target: &str) -> Response<Vec<u8>> {
    // Redirects are not supported for custom schemes everywhere, a refresh is.
    let target = escape(target);
    build(
        StatusCode::OK,
        "text/html; charset=utf-8",
        None,
        format!("<!doctype html><meta http-equiv=\"refresh\" content=\"0;url={target}\">")
            .into_bytes(),
    )
}

fn listing(path: &str, entries: &[DirEntry]) -> String {
    let title = escape(path);
    let mut html = format!("<title>{title}</title><h1>{title}</h1><table>");
    if path != "/" {
        html.push_str("<tr><td><a href=\"../\">../</a></td><td></td></tr>");
    }
    for entry in entries {
        let slash = if entry.is_dir { "/" } else { "" };
        html.push_str(&format!(
            "<tr><td><a href=\"./{}{slash}\">{}{slash}</a></td><td>{}</td></tr>",
            percent_encode(&entry.name, b""),
            escape(&entry.name),
            size(entry.size)
        ));
    }
    html.push_str("</table>");
    html
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KiB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MiB", bytes as f64 / 1_048_576.0),
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use alternet_core::libp2p::identity::Keypair;

    fn author() -> Author {
        Author::from_keypair(&Keypair::generate_ed25519())
    }

    #[test]
    fn bridge_goes_into_the_head() {
        let cases = [
            ("<!DOCTYPE html><html lang=en><HEAD>x", "<HEAD>"),
            ("<!doctype html><header>x</header>", "<!doctype html>"),
            ("<html><body>", "<html>"),
        ];
        for (html, before) in cases {
            let at = insertion_point(html.as_bytes());
            assert!(html[..at].ends_with(before), "{html}");
        }
        assert_eq!(insertion_point(b"plain"), 0);
        assert_eq!(insertion_point(b""), 0);
    }

    #[test]
    fn scripts_off_allows_only_the_bridge() {
        let policy = Policy::new(&author(), false);
        assert!(!policy.header.contains("script-src alter"));
        assert!(!policy.header.contains("unsafe-eval"));
        let nonce = policy.nonce.clone().unwrap();
        let page = policy.with_bridge(b"<script>evil()</script>".to_vec());
        let page = String::from_utf8(page).unwrap();
        assert_eq!(page.matches(&nonce).count(), 1);
        assert!(Policy::new(&author(), true).nonce.is_none());
    }

    #[test]
    fn listings_escape_names() {
        let entry = DirEntry {
            name: "a\"><script>.txt".into(),
            cid: alternet_core::types::Cid([0; 32]),
            size: 1,
            is_dir: false,
        };
        let html = listing("/<b>/", &[entry]);
        assert!(!html.contains("<script>") && !html.contains("<b>"));
    }

    #[test]
    fn frame_urls_encode_the_path() {
        let author = author();
        let url = frame_url(&author, "/a b/ü?.html");
        assert!(url.ends_with("/a%20b/%C3%BC%3F.html"), "{url}");
    }
}
