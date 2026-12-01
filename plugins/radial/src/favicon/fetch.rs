//! HTTP for favicons: read the page, try its icon links best first, then `/favicon.ico`.
//! Blocking (`ureq`), on the favicon thread only. Bounded: 10 s per request, 512 KiB of
//! page, 1 MiB per icon.

use std::io::Read;
use std::time::Duration;

use ureq::ResponseExt;

use super::html;

const TIMEOUT: Duration = Duration::from_secs(10);
const PAGE_LIMIT: u64 = 512 * 1024;
const ICON_LIMIT: u64 = 1024 * 1024;
/// A browser-like agent (some sites only send their full `<head>` to browsers); names the
/// program, nothing about the user.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) detent-radial";

pub(super) enum Outcome {
    /// Image bytes and the extension of their format.
    Icon(Vec<u8>, &'static str),
    /// The site answered; no usable icon.
    NoIcon,
    /// The page couldn't be reached (offline, DNS, timeout): try again later.
    Unreachable(String),
}

pub(super) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .build()
        .into()
}

/// The format of an image file from its first bytes (`None`: not an image GPUI can draw,
/// e.g. an HTML error page).
pub(super) fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if b.starts_with(&[0, 0, 1, 0]) && b.len() > 6 {
        Some("ico")
    } else if b.starts_with(b"GIF8") {
        Some("gif")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        let head = String::from_utf8_lossy(&b[..b.len().min(4096)]).to_ascii_lowercase();
        let t = head.trim_start_matches('\u{feff}').trim_start();
        (t.starts_with('<') && head.contains("<svg") && !head.contains("<html")).then_some("svg")
    }
}

fn read(resp: &mut ureq::http::Response<ureq::Body>, limit: u64) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = resp
        .body_mut()
        .as_reader()
        .take(limit)
        .read_to_end(&mut buf);
    buf
}

fn icon(agent: &ureq::Agent, url: &str) -> Option<(Vec<u8>, &'static str)> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "image/svg+xml,image/png,image/*;q=0.8,*/*;q=0.5")
        .call()
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = read(&mut resp, ICON_LIMIT + 1);
    if bytes.len() as u64 > ICON_LIMIT {
        return None;
    }
    let ext = sniff(&bytes)?;
    Some((bytes, ext))
}

/// The favicon of the page at `url`.
pub(super) fn favicon(agent: &ureq::Agent, url: &str) -> Outcome {
    let page = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.5")
        .call();
    let (base, list) = match page {
        Err(e) => return Outcome::Unreachable(e.to_string()),
        Ok(mut resp) => {
            let base = resp.get_uri().to_string();
            let is_html = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .is_none_or(|t| t.contains("html"));
            let list = if resp.status().is_success() && is_html {
                let body = read(&mut resp, PAGE_LIMIT);
                html::candidates(&String::from_utf8_lossy(&body), &base)
            } else {
                Vec::new()
            };
            (base, list)
        }
    };
    try_order(url, &base, list)
        .iter()
        .find_map(|u| icon(agent, u))
        .map_or(Outcome::NoIcon, |(b, ext)| Outcome::Icon(b, ext))
}

/// Which icon URLs to try, in order. `page_links` are the icons of the page we ended on
/// (`base`, after redirects). Redirected to another host usually means a sign-in page
/// (Google, an SSO provider): its icon is the provider's, so the original site's own
/// `/favicon.ico` goes first. `/favicon.ico` (browsers' fallback) closes the list.
pub(super) fn try_order(url: &str, base: &str, page_links: Vec<String>) -> Vec<String> {
    let ico = |u: &str| super::origin(u).map(|o| format!("{o}/favicon.ico"));
    let moved = super::host(url).map(str::to_ascii_lowercase)
        != super::host(base).map(str::to_ascii_lowercase);
    let mut out = Vec::new();
    let first = if moved { ico(url) } else { None };
    let last = [ico(base), ico(url)];
    for u in first
        .into_iter()
        .chain(page_links)
        .chain(last.into_iter().flatten())
    {
        if !out.contains(&u) {
            out.push(u);
        }
    }
    out
}
