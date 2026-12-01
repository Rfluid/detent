use std::time::{Duration, SystemTime};

use super::fetch::sniff;
use super::html::{candidates, join};
use super::*;

#[test]
fn web_urls() {
    assert_eq!(
        web_url(" https://x.org/a ").as_deref(),
        Some("https://x.org/a")
    );
    assert_eq!(web_url("HTTP://x.org").as_deref(), Some("HTTP://x.org"));
    assert_eq!(web_url("www.x.org").as_deref(), Some("https://www.x.org"));
    assert_eq!(web_url("~/Documents"), None);
    assert_eq!(web_url("mailto:a@b.c"), None);
    assert_eq!(web_url("https://"), None);
}

#[test]
fn origins_hosts_keys() {
    assert_eq!(origin("https://a.b/c?d"), Some("https://a.b"));
    assert_eq!(origin("https://a.b:8080"), Some("https://a.b:8080"));
    assert_eq!(
        host("https://u:p@Mail.Google.com:443/x"),
        Some("Mail.Google.com")
    );
    assert_eq!(host("http://[::1]:80/"), Some("::1"));
    let k = key("https://Mail.Google.com/mail/u/0");
    assert!(k.starts_with("mail.google.com-") && k.len() == "mail.google.com-".len() + 16);
    assert_ne!(k, key("https://mail.google.com/mail/u/1"));
}

#[test]
fn joins_relative_links() {
    let b = "https://x.org/docs/page.html?q=1";
    assert_eq!(join(b, "/f.ico").as_deref(), Some("https://x.org/f.ico"));
    assert_eq!(
        join(b, "img/f.png").as_deref(),
        Some("https://x.org/docs/img/f.png")
    );
    assert_eq!(
        join(b, "//cdn.x/f.svg").as_deref(),
        Some("https://cdn.x/f.svg")
    );
    assert_eq!(
        join(b, "https://y/f.png").as_deref(),
        Some("https://y/f.png")
    );
    assert_eq!(
        join("https://x.org", "f.png").as_deref(),
        Some("https://x.org/f.png")
    );
    assert_eq!(join(b, "data:image/png;base64,AAAA"), None);
    assert_eq!(join(b, ""), None);
}

#[test]
fn ranks_icon_links() {
    let html = r#"<html><head>
        <link rel="stylesheet" href="/s.css">
        <LINK REL="shortcut icon" href="/favicon.ico">
        <link rel=icon sizes=16x16 href=/16.png>
        <link rel="icon" sizes="192x192" href="/192.png">
        <link rel="icon" sizes="96x96" href="/96.png?v=1&amp;x=2">
        <link rel="apple-touch-icon" href="/apple.png">
        <link rel="mask-icon" href="/mask.svg">
        <link rel="icon" type="image/svg+xml" href="/icon.svg" />
        </head><body><link rel="icon" href="/late.png"></body>"#;
    let c = candidates(html, "https://x.org/");
    assert_eq!(
        c,
        vec![
            "https://x.org/icon.svg",
            "https://x.org/96.png?v=1&x=2",
            "https://x.org/apple.png",
            "https://x.org/192.png",
            "https://x.org/16.png",
            "https://x.org/favicon.ico",
        ]
    );
    assert!(candidates("<link rel", "https://x.org/").is_empty());
    assert!(candidates("no links", "https://x.org/").is_empty());
}

#[test]
fn sign_in_redirects_try_the_site_first() {
    use super::fetch::try_order;
    let links = vec!["https://x.org/icon.svg".to_string()];
    assert_eq!(
        try_order("https://x.org/a", "https://x.org/b", links.clone()),
        vec!["https://x.org/icon.svg", "https://x.org/favicon.ico"]
    );
    let sso = vec!["https://sso.example/logo.png".to_string()];
    assert_eq!(
        try_order(
            "https://app.corp/home",
            "https://sso.example/login?next=x",
            sso
        ),
        vec![
            "https://app.corp/favicon.ico",
            "https://sso.example/logo.png",
            "https://sso.example/favicon.ico",
        ]
    );
}

#[test]
fn sniffs_images_only() {
    assert_eq!(sniff(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
    assert_eq!(sniff(&[0, 0, 1, 0, 1, 0, 16, 16]), Some("ico"));
    assert_eq!(sniff(b"GIF89a"), Some("gif"));
    assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]), Some("jpg"));
    assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
    assert_eq!(
        sniff(b"<?xml version=\"1.0\"?><svg xmlns=\"x\"/>"),
        Some("svg")
    );
    assert_eq!(sniff(b"  <svg viewBox=\"0 0 1 1\"/>"), Some("svg"));
    assert_eq!(sniff(b"<!doctype html><html><svg/></html>"), None);
    assert_eq!(sniff(b"Not Found"), None);
    assert_eq!(sniff(b""), None);
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("detent-favicon-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn settings_with(items: &str) -> Settings {
    let json = format!(r#"{{"menus":{{"main":{{"items":[{items}]}}}}}}"#);
    let mut s = Settings::parse(&json).unwrap_or_else(|e| panic!("{e}"));
    s.favicon_fetch.clear();
    s
}

#[test]
fn which_items_want_a_favicon() {
    let s = settings_with(
        r#"{"label":"A","open":"https://a.org"},
           {"label":"B","open":"https://b.org","text":"B"},
           {"label":"C","open":"https://c.org","favicon":false},
           {"label":"D","open":"~/Documents"},
           {"label":"E","open":"https://e.org","icon":"/nonexistent/x.svg"},
           {"label":"F","items":[{"label":"G","open":"www.g.org"}]}"#,
    );
    let m = &s.menus[0].1.items;
    let want: Vec<Option<&str>> = m
        .iter()
        .map(|i| i.favicon.as_ref().map(|f| f.url.as_str()))
        .collect();
    assert_eq!(
        want,
        vec![
            Some("https://a.org"),
            None,
            None,
            None,
            Some("https://e.org"),
            None
        ]
    );
    let ItemAction::Folder(sub) = &m[5].action else {
        panic!("folder")
    };
    assert_eq!(
        sub[0].favicon.as_ref().map(|f| f.url.as_str()),
        Some("https://www.g.org")
    );
}

#[test]
fn tint_draws_svg_favicons_as_glyphs() {
    let dir = temp_dir("tint");
    store(&dir, "https://gh.com", b"<svg/>", "svg").unwrap_or_else(|e| panic!("{e}"));
    store(&dir, "https://png.com", b"\x89PNG\r\n\x1a\n", "png").unwrap_or_else(|e| panic!("{e}"));
    let mut s = settings_with(
        r#"{"label":"GH","open":"https://gh.com","tint":true},
           {"label":"GH plain","open":"https://gh.com"},
           {"label":"PNG","open":"https://png.com","tint":true}"#,
    );
    apply_from(&mut s, &dir, SystemTime::now());
    let m = &s.menus[0].1.items;
    let svg = dir.join(format!("{}.svg", key("https://gh.com")));
    assert_eq!(m[0].icon, Icon::Glyph(svg.clone()));
    assert_eq!(m[1].icon, Icon::Image(svg));
    // rasters can't be tinted: kept in colour
    assert_eq!(
        m[2].icon,
        Icon::Image(dir.join(format!("{}.png", key("https://png.com"))))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cache_decides_icon_and_fetches() {
    let dir = temp_dir("apply");
    let now = SystemTime::now();
    let mut s = settings_with(
        r#"{"label":"A","open":"https://a.org"},
           {"label":"A again","open":"https://a.org"},
           {"label":"B","open":"https://b.org"},
           {"label":"C","open":"https://c.org"}"#,
    );
    let before = s.menus[0].1.items[2].icon.clone();
    // a: nothing cached → fetch (once); b: cached → shown; c: "no icon" marker → neither.
    store(&dir, "https://b.org", b"\x89PNG\r\n\x1a\n", "png").unwrap_or_else(|e| panic!("{e}"));
    store_none(&dir, "https://c.org");
    apply_from(&mut s, &dir, now);
    let m = &s.menus[0].1.items;
    assert_eq!(s.favicon_fetch, vec!["https://a.org".to_string()]);
    let b_png = dir.join(format!("{}.png", key("https://b.org")));
    assert_eq!(m[2].icon, Icon::Image(b_png.clone()));
    assert_ne!(m[2].icon, before);
    assert_eq!(m[3].icon, m[0].icon); // both the default
    // A month later: b is shown and fetched again; c is tried again.
    let later = now + MAX_AGE + Duration::from_secs(60);
    let mut s2 = settings_with(
        r#"{"label":"B","open":"https://b.org"},{"label":"C","open":"https://c.org"}"#,
    );
    apply_from(&mut s2, &dir, later);
    assert_eq!(s2.menus[0].1.items[0].icon, Icon::Image(b_png));
    assert_eq!(s2.favicon_fetch, vec!["https://b.org", "https://c.org"]);
    // A new format replaces the old file and the marker.
    store(&dir, "https://c.org", b"<svg/>", "svg").unwrap_or_else(|e| panic!("{e}"));
    assert!(!dir.join(format!("{}.none", key("https://c.org"))).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Real sites; needs the network: `cargo test -p detent-plugin-radial -- --ignored --nocapture`.
#[test]
#[ignore = "network"]
fn fetches_real_sites() {
    let agent = super::fetch::agent();
    for url in [
        "https://github.com",
        "https://www.wikipedia.org",
        "https://docs.rs",
        "https://mail.google.com/mail/u/0",
        "https://www.youtube.com",
    ] {
        match super::fetch::favicon(&agent, url) {
            super::fetch::Outcome::Icon(b, ext) => println!("{url}: {ext}, {} bytes", b.len()),
            super::fetch::Outcome::NoIcon => panic!("{url}: no icon"),
            super::fetch::Outcome::Unreachable(e) => panic!("{url}: {e}"),
        }
    }
}

#[test]
fn favicons_off() {
    let dir = temp_dir("off");
    store(&dir, "https://b.org", b"\x89PNG\r\n\x1a\n", "png").unwrap_or_else(|e| panic!("{e}"));
    let json =
        r#"{"favicons":false,"menus":{"main":{"items":[{"label":"B","open":"https://b.org"}]}}}"#;
    let mut s = Settings::parse(json).unwrap_or_else(|e| panic!("{e}"));
    assert!(!s.favicons);
    let default = s.menus[0].1.items[0].icon.clone();
    apply_from(&mut s, &dir, SystemTime::now());
    assert!(s.favicon_fetch.is_empty());
    assert_eq!(s.menus[0].1.items[0].icon, default);
    let _ = std::fs::remove_dir_all(&dir);
}
