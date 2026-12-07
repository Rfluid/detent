use super::*;

fn invoke(i: &Item) -> (String, String) {
    match i.action.steps().first() {
        Some(Step::Invoke(a, p)) => (a.clone(), p.clone()),
        other => panic!("not an invoke: {other:?}"),
    }
}

#[test]
fn parses_example_settings() {
    let json = r##"{"enable": true, "mode": "click", "size": "large", "haptic_ticks": true,
        "labels": "always", "tooltip_ms": 250, "theme": "dark", "colors": {"accent": "#ff6600"},
        "menus": {"main": {"items": [
            {"label": "Overview", "action": "kde.overview", "icon": "/nonexistent/x.svg"},
            {"label": "Shot", "exec": "spectacle -r", "text": "S"},
            {"label": "Copy", "keys": "Ctrl+C", "color": "#c43e1c"},
            {"label": "Vol", "action": "kde.volume", "invert": true},
            {"label": "Site", "open": "https://example.org/a'b"},
            {"label": "Term", "app": "org.kde.konsole.desktop"},
            {"label": "Sel all + copy", "steps": [{"keys": "Ctrl+A"}, {"delay_ms": 40}, {"keys": "Ctrl+C"}]},
            {"label": "AI", "items": [{"label": "A", "keys": "A"}, {"label": "B", "keys": "B"}]}
        ], "apps": {"firefox": {"items": [{"label": "Close tab", "keys": "Ctrl+W"}]}}}}}"##;
    let s = Settings::parse(json).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.labels, Labels::Always);
    assert_eq!(s.tooltip_ms, 250);
    // defaults: tooltips after 500 ms of hover, the volume dial after 120 ms
    let d = Settings::default();
    assert_eq!(
        (d.labels, d.tooltip_ms, d.dial_ms),
        (Labels::Hover, 500, 120)
    );
    assert_eq!(s.dial_ms, 120);
    let s2 =
        Settings::parse(r#"{"tooltip_ms": 900, "dial_ms": 0}"#).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((s2.tooltip_ms, s2.dial_ms), (900, 0));
    // capped at 5 s like tooltip_ms
    let s3 = Settings::parse(r#"{"dial_ms": 99999}"#).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s3.dial_ms, 5000);
    assert_eq!(d.fan_hover_ms, 250);
    let s4 = Settings::parse(r#"{"fan_hover_ms": 400}"#).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s4.fan_hover_ms, 400);
    assert_eq!(s.layout.ring, 104.0);
    // theme = "dark" wins over the desktop; overrides apply to both palettes
    assert_eq!(s.colors(false).accent, 0xff6600ff);
    assert_eq!(s.colors(false).bubble, Colors::DARK.bubble);
    assert_eq!(s.light.accent, 0xff6600ff);
    let menu = s.menu("main").unwrap_or_else(|| panic!("no main"));
    let m = &menu.items;
    assert_eq!(m.len(), 8);
    assert_eq!(invoke(&m[0]), ("kde.overview".into(), "{}".into()));
    assert_eq!(m[1].icon, Icon::Text("S".into()));
    assert_eq!(m[2].color, Some(0xc43e1cff));
    assert_eq!(invoke(&m[3]).1, r#"{"invert":true}"#);
    assert_eq!(
        invoke(&m[4]).1,
        r#"{"cmd":"xdg-open 'https://example.org/a'\\''b'"}"#
    );
    assert_eq!(invoke(&m[5]).1, r#"{"cmd":"gtk-launch 'org.kde.konsole'"}"#);
    assert_eq!(
        m[6].action.steps(),
        vec![
            Step::Invoke("keys".into(), r#"{"keys":"Ctrl+A"}"#.into()),
            Step::DelayMs(40),
            Step::Invoke("keys".into(), r#"{"keys":"Ctrl+C"}"#.into()),
        ]
    );
    assert!(matches!(m[7].action, ItemAction::Folder(_)) && m[7].action.steps().is_empty());
    // per-app ring
    assert_eq!(menu.items_for(Some("firefox"))[0].label, "Close tab");
    assert_eq!(
        menu.items_for(Some("org.mozilla.firefox"))[0].label,
        "Close tab"
    );
    assert_eq!(menu.items_for(Some("konsole"))[0].label, "Overview");
    assert_eq!(menu.items_for(None)[0].label, "Overview");
}

#[test]
fn theme_follows_the_system_by_default() {
    let s = Settings::parse("{}").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.theme, Theme::System);
    assert_eq!(s.colors(true), Colors::DARK);
    assert_eq!(s.colors(false), Colors::LIGHT);
    let s = Settings::parse(r#"{"theme":"light"}"#).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(s.colors(true), Colors::LIGHT);
    let s =
        Settings::parse(r##"{"colors":{"edge":"#00000000"}}"##).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((s.light.edge, s.dark.edge), (0, 0));
    assert!(Settings::parse(r#"{"theme":"auto"}"#).is_err());
}

#[test]
fn adjustable_items() {
    let json = r#"{"menus":{"m":{"items":[
        {"label":"Volume","adjust":"kde.volume"},
        {"label":"Fine","adjust":"kde.brightness","step":5,"fine_step":2,"max":150,"invert_fine":true}
    ]}}}"#;
    // two in one ring: refused
    assert!(Settings::parse(json).is_err());
    let json = r#"{"menus":{"m":{"items":[
        {"label":"Volume","adjust":"kde.volume"},
        {"label":"More","items":[{"label":"B","adjust":"kde.brightness","step":5,"fine_step":2,"max":150,"invert_fine":true}]}
    ]}}}"#;
    let s = Settings::parse(json).unwrap_or_else(|e| panic!("{e}"));
    let items = &s.menu("m").unwrap_or_else(|| panic!("m")).items;
    let ItemAction::Adjust(a) = &items[0].action else {
        panic!("not adjustable")
    };
    assert_eq!(
        (a.source.as_str(), a.step, a.fine_step, a.max),
        ("kde.volume", 2, 1, 100)
    );
    assert!(!a.invert_fine);
    assert!(items[0].action.steps().is_empty());
    let ItemAction::Folder(f) = &items[1].action else {
        panic!("not a folder")
    };
    let ItemAction::Adjust(b) = &f[0].action else {
        panic!("not adjustable")
    };
    assert_eq!(
        (b.step, b.fine_step, b.max, b.invert_fine),
        (5, 2, 150, true)
    );
    for bad in [
        r#"{"label":"V","adjust":"volume"}"#,
        r#"{"label":"V","adjust":"kde.volume","step":0}"#,
        r#"{"label":"V","adjust":"kde.volume","max":151}"#,
        r#"{"label":"V","steps":[{"adjust":"kde.volume"}]}"#,
    ] {
        let j = format!(r#"{{"menus":{{"m":{{"items":[{bad}]}}}}}}"#);
        assert!(Settings::parse(&j).is_err(), "{bad}");
    }
}

#[test]
fn rejects_bad_settings() {
    // retired keys are accepted (older configs keep loading)
    assert!(Settings::parse(r#"{"mode":"click","dead_zone":24}"#).is_ok());
    assert!(Settings::parse(r#"{"size":"huge"}"#).is_err());
    assert!(Settings::parse(r##"{"colors":{"bubble":"#12"}}"##).is_err());
    assert!(Settings::parse(r##"{"colors":{"glow":"#123"}}"##).is_err());
    // 9 items in a ring
    let nine: Vec<String> = (0..9)
        .map(|i| format!(r#"{{"label":"{i}","keys":"A"}}"#))
        .collect();
    let j = format!(r#"{{"menus":{{"m":{{"items":[{}]}}}}}}"#, nine.join(","));
    assert!(Settings::parse(&j).is_err());
    // nested folder
    let j = r#"{"menus":{"m":{"items":[{"label":"F","items":[{"label":"G","items":[{"label":"x","keys":"A"}]}]}]}}}"#;
    assert!(Settings::parse(j).is_err());
    // item without any action
    assert!(Settings::parse(r#"{"menus":{"m":{"items":[{"label":"x"}]}}}"#).is_err());
}

#[test]
fn fan_folders_open_on_hover() {
    let parse =
        |item: &str| Settings::parse(&format!(r#"{{"menus":{{"m":{{"items":[{item}]}}}}}}"#));
    let hover = |item: &str| match parse(item).map(|s| s.menus[0].1.items[0].action.clone()) {
        Ok(ItemAction::Fan { hover, .. }) => hover,
        other => panic!("not a fan folder: {other:?}"),
    };
    let a = r#""items":[{"label":"A","keys":"A"}]"#;
    assert!(hover(&format!(
        r#"{{"label":"F","layout":"fan","open_on":"hover",{a}}}"#
    )));
    assert!(!hover(&format!(
        r#"{{"label":"F","layout":"fan","open_on":"select",{a}}}"#
    )));
    for (bad, says) in [
        (
            format!(r#"{{"label":"F","layout":"fan","open_on":"click",{a}}}"#),
            "use select or hover",
        ),
        (
            format!(r#"{{"label":"F","open_on":"hover",{a}}}"#),
            "only applies to fan folders",
        ),
        (
            r#"{"label":"K","open_on":"hover","keys":"A"}"#.to_string(),
            "only applies to folders",
        ),
    ] {
        let e = parse(&bad).err().unwrap_or_default();
        assert!(e.contains(says), "{bad}: {e}");
    }
}

#[test]
fn fan_folders() {
    let parse =
        |item: &str| Settings::parse(&format!(r#"{{"menus":{{"m":{{"items":[{item}]}}}}}}"#));
    let s = parse(r#"{"label":"Media","layout":"fan","items":[{"label":"P","keys":"PlayPause"}]}"#)
        .unwrap_or_else(|e| panic!("{e}"));
    let m = &s.menu("m").unwrap_or_else(|| panic!("m")).items[0];
    let ItemAction::Fan { items, size, hover } = &m.action else {
        panic!("not a fan folder: {:?}", m.action)
    };
    assert_eq!((items.len(), *size, *hover), (1, FanSize::Small, false));
    assert!(m.action.steps().is_empty());
    let s = parse(
        r#"{"label":"F","layout":"fan","fan_size":"full","items":[{"label":"A","keys":"A"}]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(
        s.menus[0].1.items[0].action,
        ItemAction::Fan {
            size: FanSize::Full,
            ..
        }
    ));
    // layout = "ring" is today's folder
    let s = parse(r#"{"label":"F","layout":"ring","items":[{"label":"A","keys":"A"}]}"#)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(matches!(
        s.menus[0].1.items[0].action,
        ItemAction::Folder(_)
    ));
    // 8 fan items at most (a ring folder holds 9)
    let items = |n: usize| {
        (0..n)
            .map(|i| format!(r#"{{"label":"{i}","keys":"A"}}"#))
            .collect::<Vec<_>>()
            .join(",")
    };
    assert!(
        parse(&format!(
            r#"{{"label":"F","layout":"fan","items":[{}]}}"#,
            items(8)
        ))
        .is_ok()
    );
    let nine = parse(&format!(
        r#"{{"label":"F","layout":"fan","items":[{}]}}"#,
        items(9)
    ));
    assert!(nine.is_err_and(|e| e.contains("1 to 8") && e.contains("layout = \"ring\"")));
    // clear errors
    for (bad, says) in [
        (
            r#"{"label":"F","layout":"grid","items":[{"label":"A","keys":"A"}]}"#,
            "use ring or fan",
        ),
        (
            r#"{"label":"F","layout":"fan","fan_size":"huge","items":[{"label":"A","keys":"A"}]}"#,
            "use small or full",
        ),
        (
            r#"{"label":"F","fan_size":"full","items":[{"label":"A","keys":"A"}]}"#,
            "only applies to fan folders",
        ),
        (
            r#"{"label":"K","layout":"fan","keys":"A"}"#,
            "only applies to folders",
        ),
        (
            r#"{"label":"K","fan_size":"full","keys":"A"}"#,
            "only applies to folders",
        ),
        (
            r#"{"label":"F","layout":"fan","items":[{"label":"V","adjust":"kde.volume"}]}"#,
            "can't be adjustable",
        ),
        (
            r#"{"label":"F","layout":"fan","items":[{"label":"G","items":[{"label":"A","keys":"A"}]}]}"#,
            "can't contain folders",
        ),
        (
            r#"{"label":"F","items":[{"label":"G","layout":"fan","items":[{"label":"A","keys":"A"}]}]}"#,
            "can't contain folders",
        ),
        (
            r#"{"label":"F","layout":3,"items":[{"label":"A","keys":"A"}]}"#,
            "is a string",
        ),
        (
            r#"{"label":"S","steps":[{"layout":"fan","items":[{"label":"A","keys":"A"}]}]}"#,
            "macro step",
        ),
    ] {
        match parse(bad) {
            Ok(_) => panic!("accepted {bad}"),
            Err(e) => assert!(e.contains(says), "{bad}: {e}"),
        }
    }
}

/// The example config is the user-facing documentation: it must parse.
#[test]
fn example_config_parses() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../config/detent.example.toml"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let doc: toml::Value = toml::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let radial = &doc["plugins"]["radial"];
    let json = serde_json::to_string(radial).unwrap_or_else(|e| panic!("{e}"));
    let s = Settings::parse(&json).unwrap_or_else(|e| panic!("{e}"));
    let main = s.menu("main").unwrap_or_else(|| panic!("no main menu"));
    // Volume, Screenshot, Terminal, Konsole, More (folder), Clipboard and Media (hover fans)
    assert_eq!(main.items.len(), 7);
    assert!(matches!(main.items[4].action, ItemAction::Folder(_)));
    for i in [5, 6] {
        assert!(matches!(
            main.items[i].action,
            ItemAction::Fan { hover: true, .. }
        ));
    }
    assert_eq!(main.items_for(Some("firefox")).len(), 4);
}

#[test]
fn colors() {
    assert_eq!(parse_color("#fff"), Ok(0xffffffff));
    assert_eq!(parse_color("814efa"), Ok(0x814efaff));
    assert_eq!(parse_color("#00000080"), Ok(0x00000080));
    assert!(parse_color("#ggg").is_err());
}
