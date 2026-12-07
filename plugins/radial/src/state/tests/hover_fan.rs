//! Hover fan folders (`open_on = "hover"`): docs/plugins/radial.md, "Hover fans".

use super::*;

/// Copy, Clip (hover fan), Media (hover fan), Term, opened by an action (nothing held).
fn hover_fan_ring() -> Radial {
    let json = r#"{"fan_hover_ms": 300, "menus": {"main": {"items": [
            {"label": "Copy", "keys": "Ctrl+C"},
            {"label": "Clip", "layout": "fan", "open_on": "hover", "items": [
                {"label": "Cut", "keys": "Ctrl+X"},
                {"label": "Paste", "keys": "Ctrl+V"}
            ]},
            {"label": "Media", "layout": "fan", "open_on": "hover", "items": [
                {"label": "Play", "keys": "PlayPause"}
            ]},
            {"label": "Term", "action": "kde.terminal"}
        ]}}}"#;
    let mut r = Radial::new(Settings::parse(json).unwrap_or_else(|e| panic!("{e}")));
    r.handle(Input::Open {
        menu: "main".into(),
        control: None,
    });
    r.handle(Input::Cursor(at()));
    r
}

/// Rest on ring bubble `i` until its hover fan opens.
fn hover_open(r: &mut Radial, i: usize) -> Vec<Effect> {
    let fx = r.handle(Input::Hover(Some(i)));
    let spring = due(&fx);
    assert!(fx.contains(&Effect::After {
        ms: 300,
        input: Box::new(spring.clone()),
    }));
    r.handle(spring)
}

#[test]
fn resting_on_a_hover_fan_folder_opens_it() {
    let mut r = hover_fan_ring();
    let fx = hover_open(&mut r, 1);
    assert_eq!(fx[0], Effect::Haptic(1));
    assert_eq!(fan_view(&fx).map(|f| f.item), Some(1));
    // pick from it as usual
    r.handle(Input::Hover(None));
    r.handle(Input::HoverChoice(Some(1)));
    assert_eq!(
        r.handle(click(Target::Choice(1))).last(),
        Some(&keys("Ctrl+V"))
    );
    // passing over it on the way somewhere else doesn't
    let mut r = hover_fan_ring();
    let spring = due(&r.handle(Input::Hover(Some(1))));
    r.handle(Input::Hover(Some(0)));
    assert!(r.handle(spring).is_empty());
    // Tab onto it doesn't (Enter opens it)
    let mut r = hover_fan_ring();
    r.handle(Input::Key(Key::Tab));
    let fx = r.handle(Input::Key(Key::Tab));
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::After { .. })),
        "{fx:?}"
    );
    // a click before the delay opens it at once; the timer then does nothing
    let mut r = hover_fan_ring();
    let spring = due(&r.handle(Input::Hover(Some(1))));
    assert_eq!(
        fan_of(&r.handle(click(Target::Item(1)))),
        Some((true, None))
    );
    assert!(r.handle(spring).is_empty());
}

#[test]
fn resting_on_another_ring_bubble_folds_a_hover_fan() {
    let mut r = hover_fan_ring();
    hover_open(&mut r, 1);
    // crossing a neighbour on the way to the fan keeps it
    let leave = due(&r.handle(Input::Hover(Some(0))));
    assert!(matches!(leave, Input::Due(Timer::FanLeave, _)));
    r.handle(Input::Hover(None));
    assert!(r.handle(leave).is_empty());
    // resting there folds it and highlights that bubble
    let leave = due(&r.handle(Input::Hover(Some(3))));
    let fx = r.handle(leave);
    assert_eq!(fan_of(&fx), Some((false, None)));
    assert!(fx.contains(&Effect::Highlight(Some(3))));
    assert!(r.is_open());
    // and a click on it runs it
    assert_eq!(
        invoked(&r.handle(click(Target::Item(3))))[0].0,
        "kde.terminal"
    );
}

#[test]
fn resting_on_the_next_hover_fan_switches_to_it() {
    let mut r = hover_fan_ring();
    hover_open(&mut r, 1);
    let leave = due(&r.handle(Input::Hover(Some(2))));
    // folded, Media highlighted: its own spring starts
    let fx = r.handle(leave);
    assert_eq!(fan_of(&fx), Some((false, None)));
    let spring = due(&fx);
    let fx = r.handle(spring);
    assert_eq!(fan_view(&fx).map(|f| f.item), Some(2));
}

#[test]
fn a_highlighted_fan_bubble_keeps_a_hover_fan_open() {
    let mut r = hover_fan_ring();
    hover_open(&mut r, 1);
    let leave = due(&r.handle(Input::Hover(Some(3))));
    r.handle(Input::Key(Key::Tab));
    assert!(r.handle(leave).is_empty());
}
