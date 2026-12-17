//! Settings' Fixed incline switch tapped twice in the same place with the
//! page scrolled to its end (`egui_kittest`, no pixels, the demo data): on,
//! the Treadmill options under it give way to the shorter incline box, and
//! the page stays where it was rather than moving down under the finger,
//! so the second tap lands on the switch too and turns it off again. A
//! file of its own: the process has one store.

use beep_android::link;
use beep_android::sync::Input;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui::{Event, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const FIXED: &str = "Fixed incline";

/// A finger's tap at `at`, wherever things are.
fn tap(h: &mut Harness<'_, App>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.run_steps(1);
    }
}

#[test]
fn the_page_stays_put_under_the_finger_as_fixed_incline_turns_on_and_off() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    platform::dispatch(Input::SetTreadmill(link::TM_ON | link::DEFAULT_TM));
    let mut h = Harness::builder()
        .with_size([411.0, 891.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);
    h.state_mut().open(Page::Settings);
    h.run_steps(5);
    // Scrolled to the end, which puts the switch near the top.
    h.event(Event::PointerMoved(pos2(200.0, 450.0)));
    for _ in 0..40 {
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -200.0),
            modifiers: Default::default(),
        });
        h.run_steps(2);
    }
    // Back up a little, so it's clear of the top bar.
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 160.0),
        modifiers: Default::default(),
    });
    h.run_steps(10);
    let at = h.get_by_label(FIXED).rect();
    assert!(at.min.y > 60.0 && at.max.y < 400.0, "{at:?}");
    let fixed = || link::tm_fixed(store.test_settings().tm);
    assert_eq!(fixed(), None);
    tap(&mut h, at.center());
    h.run_steps(3);
    assert_eq!(fixed(), Some(10));
    assert_eq!(h.get_by_label(FIXED).rect(), at, "not moved");
    tap(&mut h, at.center());
    h.run_steps(3);
    assert_eq!(fixed(), None, "the second tap turned it off");
    assert_eq!(h.get_by_label(FIXED).rect(), at, "not moved");
    // Scrolled up, the page's end it kept lets go.
    h.event(Event::PointerMoved(pos2(200.0, 450.0)));
    for _ in 0..40 {
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 200.0),
            modifiers: Default::default(),
        });
        h.run_steps(2);
    }
    assert!(h.get_by_label(FIXED).rect().min.y > at.min.y);
}
