//! Finding a page's icons: `<link rel="icon" | "apple-touch-icon" …>` tags, ranked for a
//! bubble (≈ 30 logical px, 60 device px at 2×): SVG first, then the smallest raster of at
//! least 64 px, then smaller ones largest first. A tolerant scan, not an HTML parser: icon
//! links are plain tags in `<head>`.

/// How well an icon fits a bubble; lower is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Rank {
    Scalable,
    /// At least `GOOD` px: smaller is better (less to download, same look).
    Large(u32),
    /// Under `GOOD` px (or unknown = 0): larger is better.
    Small(std::cmp::Reverse<u32>),
}

const GOOD: u32 = 64;

/// `name="value"` pairs of one tag's attribute text (names lowercased).
fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return out;
        }
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let mut value = String::new();
        if let Some(r) = rest.strip_prefix('=') {
            let r = r.trim_start();
            let (v, after) = match r.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let body = &r[1..];
                    let end = body.find(q).unwrap_or(body.len());
                    (&body[..end], body.get(end + 1..).unwrap_or(""))
                }
                _ => {
                    let end = r.find(char::is_whitespace).unwrap_or(r.len());
                    (&r[..end], &r[end..])
                }
            };
            value = v.replace("&amp;", "&");
            rest = after;
        }
        if name.is_empty() {
            // A stray character: skip it so the loop always advances.
            rest = rest.get(1..).unwrap_or("");
            continue;
        }
        out.push((name, value));
    }
}

fn rank(rel: &str, sizes: Option<&str>, kind: Option<&str>, href: &str) -> Rank {
    let path = href.split(['?', '#']).next().unwrap_or(href);
    let svg =
        kind.is_some_and(|t| t.contains("svg")) || path.to_ascii_lowercase().ends_with(".svg");
    let declared = sizes.map(|s| {
        if s.to_ascii_lowercase().contains("any") {
            u32::MAX
        } else {
            s.split_whitespace()
                .filter_map(|wh| wh.to_ascii_lowercase().split('x').next()?.parse().ok())
                .max()
                .unwrap_or(0)
        }
    });
    match declared {
        _ if svg => Rank::Scalable,
        Some(u32::MAX) => Rank::Scalable,
        Some(n) if n > 0 => size_rank(n),
        // Apple touch icons are 180 px unless they say otherwise.
        _ if rel.contains("apple-touch-icon") => size_rank(180),
        _ => Rank::Small(std::cmp::Reverse(0)),
    }
}

fn size_rank(px: u32) -> Rank {
    if px >= GOOD {
        Rank::Large(px)
    } else {
        Rank::Small(std::cmp::Reverse(px))
    }
}

/// Absolute URL of `href` on the page at `base` (`None` for `data:` and other schemes).
pub(super) fn join(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(href.to_string());
    }
    if href.is_empty() || lower.starts_with("data:") || lower.starts_with("javascript:") {
        return None;
    }
    let origin = super::origin(base)?;
    if let Some(rest) = href.strip_prefix("//") {
        let scheme = &base[..base.find("://")?];
        return Some(format!("{scheme}://{rest}"));
    }
    if href.starts_with('/') {
        return Some(format!("{origin}{href}"));
    }
    if href.contains(':') && !href.contains('/') {
        return None; // another scheme (`mailto:`…)
    }
    let path = base[origin.len()..].split(['?', '#']).next().unwrap_or("");
    let dir = path.rfind('/').map_or("/", |i| &path[..=i]);
    Some(format!("{origin}{dir}{href}"))
}

/// The page's icon URLs, best first (duplicates removed).
pub(super) fn candidates(html: &str, base: &str) -> Vec<String> {
    // ASCII lowercasing keeps byte offsets, so positions map back to `html`.
    let lower = html.to_ascii_lowercase();
    let end_of_head = lower.find("<body").unwrap_or(lower.len());
    let mut found: Vec<(Rank, usize, String)> = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..end_of_head].find("<link") {
        let start = from + i + 5;
        let Some(len) = lower[start..].find('>') else {
            break;
        };
        from = start + len;
        let attrs = attributes(&html[start..start + len]);
        let get = |k: &str| attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let rel = get("rel").unwrap_or("").to_ascii_lowercase();
        let is_icon = rel.split_whitespace().any(|t| {
            matches!(
                t,
                "icon" | "apple-touch-icon" | "apple-touch-icon-precomposed"
            )
        });
        let Some(href) = get("href").filter(|_| is_icon) else {
            continue;
        };
        let Some(url) = join(base, href) else {
            continue;
        };
        let r = rank(&rel, get("sizes"), get("type"), href);
        found.push((r, found.len(), url));
    }
    found.sort();
    let mut out: Vec<String> = Vec::new();
    for (_, _, url) in found {
        if !out.contains(&url) {
            out.push(url);
        }
    }
    out
}
