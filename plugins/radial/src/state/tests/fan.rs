//! The fan: the output fan (docs/plugins/radial-adjust.md, "Switching the output") and
//! fan folders (docs/plugins/radial.md, "Fan folders").

use super::*;
use crate::icon::Icon;

fn choice(k: usize, current: bool) -> Choice {
    Choice {
        id: k.to_string(),
        name: format!("Out {k}"),
        description: format!("Output device {k}"),
        icon: Icon::None,
        percent: Some(10 * (k as u32 + 1)),
        muted: false,
        current,
    }
}

/// The volume ring, open at 50 %, its provider listing `n` outputs (`Out 1` current).
/// `control`: opened by holding the thumb (else by an action, nothing held).
fn ring_with_outputs(n: usize, control: Option<&str>) -> Radial {
    let mut r = volume_radial();
    r.handle(Input::Open {
        menu: "main".into(),
        control: control.map(String::from),
    });
    r.handle(Input::LeaseGranted);
    let fx = r.handle(Input::Cursor(at()));
    let calls = invoked(&fx);
    assert_eq!(calls[1].0, "kde.volume.targets");
    assert_eq!(calls[1].1["reply"], "radial.targets");
    let seq = |k: usize| calls[k].1["seq"].as_u64().unwrap_or_else(|| panic!("seq"));
    r.handle(Input::Level {
        source: "kde.volume".into(),
        seq: seq(0),
        level: Ok(level(50, false)),
    });
    // a stale or foreign answer is ignored
    let stale = Input::Targets {
        source: "kde.volume".into(),
        seq: seq(1) + 7,
        targets: Ok(vec![choice(0, true), choice(1, false)]),
    };
    assert!(r.handle(stale).is_empty());
    let fx = r.handle(Input::Targets {
        source: "kde.volume".into(),
        seq: seq(1),
        targets: Ok((0..n).map(|k| choice(k, k == 1)).collect()),
    });
    assert_eq!(gauge_of(&fx).map(|g| g.targets.len()), Some(n));
    r
}

/// Hover the volume and click its pill: the fan opens.
fn open_fan(r: &mut Radial) {
    r.handle(Input::Hover(Some(0)));
    let fx = r.handle(click(Target::Pill));
    assert!(fx.contains(&Effect::Haptic(4)));
    assert!(gauge_of(&fx).is_some_and(|g| g.open));
    assert_eq!(fan_of(&fx), Some((true, None)));
    let f = fan_view(&fx).unwrap_or_else(|| panic!("fan"));
    assert_eq!(f.item, 0);
    assert!(!f.full && matches!(f.label, FanLabel::Pill { .. }));
}

#[test]
fn the_pill_opens_the_fan_and_a_choice_switches_the_output() {
    let mut r = ring_with_outputs(3, None);
    open_fan(&mut r);
    // the ring under the fan doesn't react
    assert!(r.handle(Input::Hover(Some(2))).is_empty());
    assert!(r.handle(Input::Middle(Target::Item(0))).is_empty());
    let fx = r.handle(Input::HoverChoice(Some(0)));
    assert!(fx.contains(&Effect::Haptic(4)));
    assert_eq!(fan_of(&fx), Some((true, Some(0))));
    // the pill names the hovered output: its full name and level
    let f = fan_view(&fx).unwrap_or_else(|| panic!("fan"));
    assert_eq!(f.bubbles[0].pill, "Output device 0 · 10");
    assert_eq!(
        f.label,
        FanLabel::Pill {
            title: "Output device 1 · current".into()
        }
    );
    assert!(f.bubbles[1].current);
    let fx = r.handle(click(Target::Choice(0)));
    let calls = invoked(&fx);
    assert_eq!(calls[0].0, "kde.volume.target");
    assert_eq!(calls[0].1["id"], "0");
    assert_eq!(calls[0].1["reply"], "radial.level");
    assert!(fx.contains(&Effect::Haptic(1)));
    assert_eq!(fan_of(&fx), Some((false, None)));
    let g = gauge_of(&fx).unwrap_or_else(|| panic!("gauge"));
    assert!(g.targets[0].current && !g.targets[1].current);
    // the new output's level shows at once; its reply is the one taken next
    assert!(matches!(&g.level, LevelState::Ready(l) if l.percent == 10 && l.label == "Out 0"));
    let seq = calls[0].1["seq"].as_u64().unwrap_or(0);
    let fx = r.handle(Input::Level {
        source: "kde.volume".into(),
        seq,
        level: Ok(level(12, false)),
    });
    assert!(matches!(
        gauge_of(&fx).map(|g| g.level),
        Some(LevelState::Ready(Level { percent: 12, .. }))
    ));
    assert!(r.is_open());
}

#[test]
fn with_one_output_the_pill_acts_like_its_bubble() {
    let mut r = ring_with_outputs(1, None);
    r.handle(Input::Hover(Some(0)));
    let fx = r.handle(click(Target::Pill));
    assert!(gauge_of(&fx).is_some_and(|g| g.pinned));
    assert_eq!(fan_of(&fx), None);
}

#[test]
fn escape_right_click_and_the_centre_close_only_the_fan() {
    let mut r = ring_with_outputs(2, None);
    for back in [
        Input::Key(Key::Escape),
        Input::Click {
            left: false,
            target: Target::Outside,
        },
        click(Target::Center),
    ] {
        open_fan(&mut r);
        let fx = r.handle(back);
        assert_eq!(fan_of(&fx), Some((false, None)));
        assert!(invoked(&fx).is_empty());
        assert!(r.is_open());
    }
    // a click outside everything closes the ring, as usual
    open_fan(&mut r);
    assert!(r.handle(click(Target::Outside)).contains(&Effect::Hide));
    assert!(!r.is_open());
    // the fan never blocks the ring: a click on another bubble runs it
    let mut r = ring_with_outputs(2, None);
    open_fan(&mut r);
    let fx = r.handle(click(Target::Item(1)));
    assert!(fx.contains(&Effect::Hide));
    assert_eq!(fx.last(), Some(&keys("Ctrl+C")));
    assert!(!r.is_open());
}

#[test]
fn wheel_and_tab_move_through_the_fan_enter_chooses() {
    let mut r = ring_with_outputs(3, None);
    open_fan(&mut r);
    // the first step starts at the current output, then moves; the wheel stops at the end
    let down = Input::Scroll {
        coarse: -1,
        fine: 0,
    };
    assert_eq!(fan_of(&r.handle(down.clone())), Some((true, Some(1))));
    assert_eq!(fan_of(&r.handle(down.clone())), Some((true, Some(2))));
    assert!(r.handle(down).is_empty());
    // Tab wraps around
    assert_eq!(
        fan_of(&r.handle(Input::Key(Key::Tab))),
        Some((true, Some(0)))
    );
    assert_eq!(
        fan_of(&r.handle(Input::Key(Key::BackTab))),
        Some((true, Some(2)))
    );
    let fx = r.handle(Input::Key(Key::Select));
    assert_eq!(invoked(&fx)[0].1["id"], "2");
    assert_eq!(fan_of(&fx), Some((false, None)));
}

#[test]
fn choosing_the_current_output_just_folds_the_fan() {
    let mut r = ring_with_outputs(2, None);
    open_fan(&mut r);
    let fx = r.handle(click(Target::Choice(1)));
    assert!(invoked(&fx).is_empty());
    assert_eq!(fan_of(&fx), Some((false, None)));
}

#[test]
fn tab_on_the_pinned_volume_opens_the_fan() {
    let mut r = ring_with_outputs(2, None);
    r.handle(Input::Hover(Some(0)));
    assert!(gauge_of(&r.handle(click(Target::Item(0)))).is_some_and(|g| g.pinned));
    assert_eq!(fan_of(&r.handle(Input::Key(Key::Tab))), Some((true, None)));
}

#[test]
fn releasing_the_held_thumb_on_a_fan_bubble_chooses_it() {
    let mut r = ring_with_outputs(3, Some("thumb"));
    open_fan(&mut r);
    r.handle(Input::HoverChoice(Some(2)));
    let fx = r.handle(thumb(false));
    assert!(fx.contains(&Effect::ReleaseLease));
    assert_eq!(invoked(&fx)[0].1["id"], "2");
    assert!(r.is_open());
}

#[test]
fn the_fan_keeps_the_dial_open_when_the_cursor_leaves() {
    let mut r = ring_with_outputs(2, None);
    let open_timer = due(&r.handle(Input::Hover(Some(0))));
    assert!(gauge_of(&r.handle(open_timer)).is_some_and(|g| g.open));
    // a leave timer started before the fan opened must not close it
    let leave = due(&r.handle(Input::Hover(None)));
    r.handle(Input::Hover(Some(0)));
    open_fan(&mut r);
    assert!(r.handle(leave).is_empty());
}

// ── fan folders (`layout = "fan"`) ──────────────────────────────────────────

/// Volume, Copy, Media (a full-size fan folder of three), Term.
fn fan_folder_radial(labels: &str) -> Radial {
    let json = format!(
        r#"{{"labels": "{labels}", "menus": {{"main": {{"items": [
            {{"label": "Volume", "adjust": "kde.volume"}},
            {{"label": "Copy", "keys": "Ctrl+C"}},
            {{"label": "Media", "layout": "fan", "fan_size": "full", "items": [
                {{"label": "Previous", "keys": "Previous"}},
                {{"label": "Play", "keys": "PlayPause"}},
                {{"label": "Next", "exec": "playerctl next"}}
            ]}},
            {{"label": "Term", "action": "kde.terminal"}}
        ]}}}}}}"#
    );
    Radial::new(Settings::parse(&json).unwrap_or_else(|e| panic!("{e}")))
}

/// Shown at the cursor; `control`: opened by holding the thumb (else by an action).
fn open_fan_ring(control: Option<&str>) -> Radial {
    let mut r = fan_folder_radial("hover");
    r.handle(Input::Open {
        menu: "main".into(),
        control: control.map(String::from),
    });
    r.handle(Input::LeaseGranted);
    r.handle(Input::Cursor(at()));
    r
}

/// Hover Media and click it: the fan opens (the ring stays).
fn open_media(r: &mut Radial) -> Vec<Effect> {
    r.handle(Input::Hover(Some(2)));
    let fx = r.handle(click(Target::Item(2)));
    assert_eq!(fan_of(&fx), Some((true, None)), "{fx:?}");
    assert!(!fx.contains(&Effect::Hide));
    assert!(!fx.iter().any(|e| matches!(e, Effect::Navigate(_))));
    assert!(r.is_open());
    fx
}

#[test]
fn a_fan_folder_opens_its_fan_and_an_item_runs_and_closes() {
    let mut r = open_fan_ring(None);
    let fx = open_media(&mut r);
    // opening it is a selection: the select haptic
    assert_eq!(fx[0], Effect::Haptic(1));
    let f = fan_view(&fx).unwrap_or_else(|| panic!("fan"));
    assert_eq!((f.item, f.full), (2, true));
    // each fan item names itself next to it; the folder's own name isn't shown
    assert_eq!(f.label, FanLabel::Tooltip);
    let labels: Vec<_> = f.bubbles.iter().map(|b| b.pill.as_str()).collect();
    assert_eq!(labels, ["Previous", "Play", "Next"]);
    assert!(f.bubbles.iter().all(|b| !b.current));
    // the ring under the fan doesn't react
    assert!(r.handle(Input::Hover(Some(1))).is_empty());
    // hover a fan bubble: tick, highlighted
    let fx = r.handle(Input::HoverChoice(Some(1)));
    assert_eq!(fx[0], Effect::Haptic(4));
    assert_eq!(fan_of(&fx), Some((true, Some(1))));
    // click it: it runs and the ring closes, like a ring item
    let fx = r.handle(click(Target::Choice(1)));
    assert_eq!(fx, vec![Effect::Haptic(1), Effect::Hide, keys("PlayPause")]);
    assert!(!r.is_open());
}

#[test]
fn escape_right_click_the_centre_and_its_button_fold_a_fan_folder() {
    let mut r = open_fan_ring(None);
    for back in [
        Input::Key(Key::Escape),
        Input::Click {
            left: false,
            target: Target::Outside,
        },
        click(Target::Center),
        click(Target::Item(2)),
    ] {
        open_media(&mut r);
        let fx = r.handle(back.clone());
        assert_eq!(fan_of(&fx), Some((false, None)), "{back:?}");
        assert!(invoked(&fx).is_empty() && !fx.contains(&Effect::Hide));
        assert!(r.is_open());
    }
    // a click outside everything closes the ring
    open_media(&mut r);
    assert_eq!(r.handle(click(Target::Outside)), vec![Effect::Hide]);
    assert!(!r.is_open());
}

#[test]
fn an_open_fan_folder_never_blocks_the_other_bubbles() {
    // a click on another ring bubble folds the fan and runs that bubble
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    let fx = r.handle(click(Target::Item(1)));
    assert_eq!(fx.last(), Some(&keys("Ctrl+C")));
    assert!(fx.contains(&Effect::Hide) && !r.is_open());
    // on the volume: folds the fan and pins the dial
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    let fx = r.handle(click(Target::Item(0)));
    assert_eq!(fan_of(&fx), Some((false, None)));
    assert!(gauge_of(&fx).is_some_and(|g| g.pinned));
    assert!(r.is_open());
}

#[test]
fn keyboard_and_wheel_in_a_fan_folder() {
    let mut r = open_fan_ring(None);
    // Tab onto Media, Enter opens its fan
    r.handle(Input::Hover(Some(2)));
    assert_eq!(
        fan_of(&r.handle(Input::Key(Key::Select))),
        Some((true, None))
    );
    // Shift+Tab first: the last item; Tab wraps around
    assert_eq!(
        fan_of(&r.handle(Input::Key(Key::BackTab))),
        Some((true, Some(2)))
    );
    assert_eq!(
        fan_of(&r.handle(Input::Key(Key::Tab))),
        Some((true, Some(0)))
    );
    // the wheel stops at the ends
    let up = Input::Scroll { coarse: 1, fine: 0 };
    assert!(r.handle(up).is_empty());
    let down = Input::Scroll {
        coarse: -1,
        fine: 0,
    };
    assert_eq!(fan_of(&r.handle(down)), Some((true, Some(1))));
    // Enter runs the highlighted item
    let fx = r.handle(Input::Key(Key::Select));
    assert_eq!(fx.last(), Some(&keys("PlayPause")));
    assert!(!r.is_open());
    // Enter with nothing highlighted folds the fan; a first Tab starts at the first item
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    assert_eq!(
        fan_of(&r.handle(Input::Key(Key::Tab))),
        Some((true, Some(0)))
    );
    r.handle(Input::HoverChoice(None));
    assert_eq!(
        fan_of(&r.handle(Input::Key(Key::Select))),
        Some((false, None))
    );
}

#[test]
fn the_trigger_again_runs_the_highlighted_fan_item_or_closes() {
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    r.handle(Input::HoverChoice(Some(2)));
    let fx = r.handle(Input::Open {
        menu: "main".into(),
        control: None,
    });
    assert_eq!(invoked(&fx)[0].1["cmd"], "playerctl next");
    assert!(!r.is_open());
    // nothing highlighted in the fan: the ring closes (doesn't reopen the fan)
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    let fx = r.handle(Input::Open {
        menu: "main".into(),
        control: None,
    });
    assert_eq!(fx, vec![Effect::Hide]);
}

#[test]
fn holding_the_trigger_springs_the_fan_open_and_release_runs_a_fan_item() {
    let mut r = open_fan_ring(Some("thumb"));
    let fx = r.handle(Input::Hover(Some(2)));
    let spring = due(&fx);
    assert!(fx.contains(&Effect::After {
        ms: FAN_SPRING_MS,
        input: Box::new(spring.clone()),
    }));
    // the fan opens; the hold (and the lease) continue
    let fx = r.handle(spring);
    assert_eq!(fx[0], Effect::Haptic(1));
    assert_eq!(fan_of(&fx), Some((true, None)));
    assert!(!fx.contains(&Effect::ReleaseLease));
    r.handle(Input::HoverChoice(Some(0)));
    // released on a fan bubble: it runs, the ring closes, the lease goes
    let fx = r.handle(thumb(false));
    assert_eq!(
        fx,
        vec![
            Effect::Haptic(1),
            Effect::Hide,
            Effect::ReleaseLease,
            keys("Previous")
        ]
    );
    assert!(!r.is_open());
}

#[test]
fn the_spring_waits_for_the_hold_and_the_highlight() {
    // moving on before it is due cancels it
    let mut r = open_fan_ring(Some("thumb"));
    let spring = due(&r.handle(Input::Hover(Some(2))));
    r.handle(Input::Hover(Some(1)));
    assert!(r.handle(spring).is_empty());
    // released elsewhere while the fan is open: it stays open for a click
    let mut r = open_fan_ring(Some("thumb"));
    let spring = due(&r.handle(Input::Hover(Some(2))));
    r.handle(spring);
    assert_eq!(r.handle(thumb(false)), vec![Effect::ReleaseLease]);
    assert!(r.is_open());
    assert_eq!(
        r.handle(click(Target::Choice(0))).last(),
        Some(&keys("Previous"))
    );
    // not held (press and release): hovering doesn't spring it
    let mut r = open_fan_ring(Some("thumb"));
    r.handle(thumb(false));
    let fx = r.handle(Input::Hover(Some(2)));
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::After { .. })),
        "{fx:?}"
    );
}

#[test]
fn releasing_the_held_trigger_on_a_fan_folder_opens_it_and_ends_the_hold() {
    let mut r = open_fan_ring(Some("thumb"));
    r.handle(Input::Hover(Some(2)));
    let fx = r.handle(thumb(false));
    assert!(fx.contains(&Effect::ReleaseLease));
    assert_eq!(fan_of(&fx), Some((true, None)));
    // a later release does nothing; a click picks
    assert!(r.handle(thumb(false)).is_empty());
    assert_eq!(
        r.handle(click(Target::Choice(2)))
            .last()
            .map(|e| invoked(std::slice::from_ref(e))),
        Some(vec![(
            "exec".to_string(),
            serde_json::json!({"cmd": "playerctl next"})
        )])
    );
}

#[test]
fn opening_a_fan_folder_closes_the_pinned_volume_dial() {
    let mut r = open_fan_ring(None);
    r.handle(Input::Hover(Some(0)));
    assert!(gauge_of(&r.handle(click(Target::Item(0)))).is_some_and(|g| g.pinned));
    // pinned, hovering keeps the volume highlighted; a click on Media still selects it
    let fx = r.handle(click(Target::Item(2)));
    assert!(gauge_of(&fx).is_some_and(|g| !g.pinned && !g.open));
    assert_eq!(fan_of(&fx), Some((true, None)));
    // the wheel goes to the fan, not the volume
    let fx = r.handle(Input::Scroll {
        coarse: -1,
        fine: 0,
    });
    assert!(invoked(&fx).is_empty());
    assert_eq!(fan_of(&fx), Some((true, Some(0))));
}

#[test]
fn labels_never_hides_the_fan_folder_pill() {
    let mut r = fan_folder_radial("never");
    r.handle(Input::Open {
        menu: "main".into(),
        control: None,
    });
    r.handle(Input::Cursor(at()));
    r.handle(Input::Hover(Some(2)));
    let fx = r.handle(click(Target::Item(2)));
    assert!(fan_view(&fx).is_some_and(|f| f.label == FanLabel::None));
}

#[test]
fn folding_a_sprung_fan_ends_the_hold_so_it_stays_folded() {
    let mut r = open_fan_ring(Some("thumb"));
    let spring = due(&r.handle(Input::Hover(Some(2))));
    r.handle(spring);
    // still holding: clicking the folder's button folds the fan and ends the hold
    let fx = r.handle(click(Target::Item(2)));
    assert_eq!(fan_of(&fx), Some((false, None)));
    assert!(fx.contains(&Effect::ReleaseLease));
    // releasing the trigger over the button afterwards doesn't open it again
    assert!(r.handle(thumb(false)).is_empty());
    assert!(r.is_open());
    // not held: clicking the button again folds an open fan, and once more reopens it
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    assert_eq!(
        fan_of(&r.handle(click(Target::Item(2)))),
        Some((false, None))
    );
    open_media(&mut r);
}

#[test]
fn folding_hands_the_pointer_back_to_the_ring() {
    // opened by a click, the pointer moves to the centre (the ring doesn't follow it under
    // the fan); folding drops the folder's highlight, so its tooltip goes too
    for fold in [click(Target::Center), Input::Key(Key::Escape)] {
        let mut r = open_fan_ring(None);
        open_media(&mut r);
        assert!(r.handle(Input::Hover(None)).is_empty());
        let fx = r.handle(fold.clone());
        assert_eq!(fan_of(&fx), Some((false, None)), "{fold:?}");
        assert!(fx.contains(&Effect::Highlight(None)), "{fold:?}: {fx:?}");
        assert!(r.is_open());
    }
    // the pointer resting on another bubble: that one is highlighted
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    r.handle(Input::Hover(Some(3)));
    let fx = r.handle(Input::Key(Key::Escape));
    assert!(fx.contains(&Effect::Highlight(Some(3))), "{fx:?}");
    // opened from the keyboard, the pointer never moved: the highlight stays
    let mut r = open_fan_ring(None);
    r.handle(Input::Hover(Some(2)));
    r.handle(Input::Key(Key::Select));
    let fx = r.handle(Input::Key(Key::Escape));
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::Highlight(_))),
        "{fx:?}"
    );
}

#[test]
fn select_fans_ignore_resting_on_other_bubbles() {
    let mut r = open_fan_ring(None);
    open_media(&mut r);
    let fx = r.handle(Input::Hover(Some(1)));
    assert!(fx.is_empty(), "{fx:?}");
}
