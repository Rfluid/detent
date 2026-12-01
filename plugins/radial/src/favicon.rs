//! Automatic favicons for web items (`open = "https://…"` without `icon` / `image` /
//! `text`). Spec: docs/plugins/radial.md ("Favicons").
//!
//! Layout: this file owns the cache (`$XDG_CACHE_HOME/detent/favicons/`), applying it to
//! parsed settings, and the background fetch thread; `favicon/fetch.rs` talks HTTP to the
//! site; `favicon/html.rs` finds and ranks `<link rel="icon">` candidates in a page.
//!
//! Nothing here runs on the UI thread: `apply` reads the cache while settings are parsed
//! (bus thread), and fetching runs on its own thread. Items show the default `globe` until
//! their favicon is cached; the fetch thread then asks for the settings to be parsed again.

mod fetch;
mod html;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::icon::Icon;
use crate::menu::{Favicon, Item, ItemAction, Settings};

/// A cached favicon older than this is fetched again (still shown meanwhile).
const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
/// "This site has no favicon" is remembered this long before trying again.
const NONE_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
/// Waits before each round; later rounds only retry the sites that couldn't be reached
/// (the plugin usually starts at login, sometimes before the network is up).
const ROUNDS: [u64; 6] = [0, 30, 60, 120, 300, 600];

/// Image formats GPUI's `img` decodes (it sniffs the bytes; the extension is for people).
const EXTS: [&str; 6] = ["png", "svg", "ico", "webp", "jpg", "gif"];
const NONE_EXT: &str = "none";

/// The page whose favicon an `open` target gets: http(s) URLs, and `www.…` (as https).
pub fn web_url(target: &str) -> Option<String> {
    let t = target.trim();
    let lower = t.to_ascii_lowercase();
    if (lower.starts_with("https://") || lower.starts_with("http://")) && t.len() > 8 {
        Some(t.to_string())
    } else if lower.starts_with("www.") {
        Some(format!("https://{t}"))
    } else {
        None
    }
}

/// `scheme://host[:port]` of an absolute URL.
fn origin(url: &str) -> Option<&str> {
    let start = url.find("://")? + 3;
    let end = url[start..]
        .find(['/', '?', '#'])
        .map_or(url.len(), |i| start + i);
    (end > start).then(|| &url[..end])
}

/// The host part of an absolute URL (no user info, no port).
fn host(url: &str) -> Option<&str> {
    let o = origin(url)?;
    let auth = &o[o.find("://")? + 3..];
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    let h = if auth.starts_with('[') {
        auth.split(']').next().map(|h| h.trim_start_matches('['))
    } else {
        auth.split(':').next()
    }?;
    (!h.is_empty()).then_some(h)
}

/// FNV-1a, for stable cache names (no dependency for a file name).
fn fnv64(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Cache file stem: `<host>-<hash of the URL>` (one favicon per page, readable names).
fn key(url: &str) -> String {
    let h: String = host(url)
        .unwrap_or("site")
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .take(64)
        .collect();
    format!("{h}-{:016x}", fnv64(url))
}

/// `$XDG_CACHE_HOME/detent/favicons`, else `~/.cache/detent/favicons`.
pub fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("detent").join("favicons"))
}

#[derive(Debug, Clone, PartialEq)]
enum Cached {
    /// Show it, no fetch.
    Fresh(PathBuf),
    /// Show it, fetch again.
    Stale(PathBuf),
    /// The site had no favicon recently: keep the default, no fetch.
    NoIcon,
    /// Fetch.
    Missing,
}

fn age(p: &Path, now: SystemTime) -> Option<Duration> {
    let m = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(now.duration_since(m).unwrap_or_default())
}

fn lookup(dir: &Path, url: &str, now: SystemTime) -> Cached {
    let k = key(url);
    for ext in EXTS {
        let p = dir.join(format!("{k}.{ext}"));
        if let Some(a) = age(&p, now) {
            return if a < MAX_AGE {
                Cached::Fresh(p)
            } else {
                Cached::Stale(p)
            };
        }
    }
    match age(&dir.join(format!("{k}.{NONE_EXT}")), now) {
        Some(a) if a < NONE_AGE => Cached::NoIcon,
        _ => Cached::Missing,
    }
}

/// Every item of every ring (top level, per-app, folders), mutably.
fn for_each_item(s: &mut Settings, f: &mut impl FnMut(&mut Item)) {
    fn walk(items: &mut [Item], f: &mut impl FnMut(&mut Item)) {
        for i in items {
            if let ItemAction::Folder(sub) | ItemAction::Fan { items: sub, .. } = &mut i.action {
                walk(sub, f);
            }
            f(i);
        }
    }
    for (_, m) in &mut s.menus {
        walk(&mut m.items, f);
        for (_, items) in &mut m.apps {
            walk(items, f);
        }
    }
}

/// Give web items their cached favicon and list the pages to fetch
/// (`Settings::favicon_fetch`). Off with `favicons = false`.
pub fn apply(s: &mut Settings) {
    if let Some(dir) = cache_dir() {
        apply_from(s, &dir, SystemTime::now());
    }
}

fn apply_from(s: &mut Settings, dir: &Path, now: SystemTime) {
    if !s.favicons {
        return;
    }
    let mut fetch: Vec<String> = Vec::new();
    for_each_item(s, &mut |item| {
        let Some(Favicon { url, tint }) = &item.favicon else {
            return;
        };
        let (shown, refetch) = match lookup(dir, url, now) {
            Cached::Fresh(p) => (Some(p), false),
            Cached::Stale(p) => (Some(p), true),
            Cached::NoIcon => (None, false),
            Cached::Missing => (None, true),
        };
        if let Some(p) = shown {
            // `tint = true` draws an SVG as a glyph (theme icon colour); rasters can't be.
            let svg = p.extension().is_some_and(|e| e == "svg");
            item.icon = if *tint && svg {
                Icon::Glyph(p)
            } else {
                Icon::Image(p)
            };
        }
        if refetch && !fetch.contains(url) {
            fetch.push(url.clone());
        }
    });
    s.favicon_fetch = fetch;
}

/// Write the icon as `<key>.<ext>` (via a temp file) and drop older ones for that page.
fn store(dir: &Path, url: &str, bytes: &[u8], ext: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let k = key(url);
    let path = dir.join(format!("{k}.{ext}"));
    let tmp = dir.join(format!("{k}.{ext}.tmp"));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &path)?;
    for other in EXTS.iter().chain([&NONE_EXT]).filter(|e| **e != ext) {
        let _ = std::fs::remove_file(dir.join(format!("{k}.{other}")));
    }
    Ok(())
}

/// The site answered but has no usable icon: remember it for `NONE_AGE`. A favicon cached
/// earlier is kept (and counts as fresh again).
fn store_none(dir: &Path, url: &str) {
    let now = SystemTime::now();
    let k = key(url);
    for ext in EXTS {
        let p = dir.join(format!("{k}.{ext}"));
        if let Ok(f) = std::fs::File::options().write(true).open(&p) {
            let _ = f.set_modified(now);
            return;
        }
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(format!("{k}.{NONE_EXT}")), b"");
}

/// Sleep `secs`, checking `wanted` every second. `false` = no longer wanted.
fn wait(secs: u64, wanted: &impl Fn() -> bool) -> bool {
    for _ in 0..secs {
        if !wanted() {
            return false;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    wanted()
}

/// Fetch `urls`' favicons on a background thread. `wanted` turns false when newer settings
/// arrived (the thread then stops); `fetched` runs after a round that cached at least one
/// new icon (the caller parses the settings again so the items pick them up).
pub fn spawn(
    urls: Vec<String>,
    wanted: impl Fn() -> bool + Send + 'static,
    fetched: impl Fn() + Send + 'static,
) {
    let Some(dir) = cache_dir() else { return };
    let run = move || {
        let agent = fetch::agent();
        let mut pending = urls;
        for delay in ROUNDS {
            if !wait(delay, &wanted) {
                return;
            }
            let mut got = false;
            let mut offline = Vec::new();
            for url in pending {
                if !wanted() {
                    return;
                }
                match fetch::favicon(&agent, &url) {
                    fetch::Outcome::Icon(bytes, ext) => match store(&dir, &url, &bytes, ext) {
                        Ok(()) => got = true,
                        Err(e) => {
                            eprintln!("detent-radial: cannot cache the favicon of {url}: {e}")
                        }
                    },
                    fetch::Outcome::NoIcon => {
                        eprintln!(
                            "detent-radial: no favicon found for {url} (set `icon` to choose one)"
                        );
                        store_none(&dir, &url);
                    }
                    fetch::Outcome::Unreachable(e) => offline.push((url, e)),
                }
            }
            if got && wanted() {
                fetched();
            }
            if offline.is_empty() {
                return;
            }
            if delay == ROUNDS[ROUNDS.len() - 1] {
                for (url, e) in &offline {
                    eprintln!("detent-radial: favicon of {url} not fetched: {e}");
                }
                return;
            }
            pending = offline.into_iter().map(|(u, _)| u).collect();
        }
    };
    if std::thread::Builder::new()
        .name("radial-favicons".into())
        .spawn(run)
        .is_err()
    {
        eprintln!("detent-radial: cannot start the favicon thread");
    }
}
