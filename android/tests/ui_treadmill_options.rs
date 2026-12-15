//! Settings' Treadmill options (`egui_kittest`, no pixels, the demo data):
//! Braking effort, a box to type into and a slider under it in 5% steps,
//! shown only while Count braking too is on (0 turns that off), its share kept while that is off; and Shuttle beeps, on at
//! first, off for no beep or buzz each shuttle. A file of its own: the
//! process has one store.

use beep_android::link;
use beep_android::sync::Input;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const SHARE: &str = "Braking effort, %";
const BRAKE: &str = "Count braking too (stopping takes work as well)";

/// Frames past Settings' hold on a stepper's (or slider's) changes.
const HOLD: usize = 25;

/// The slider's value, or None with no slider.
fn share(harness: &Harness<'_, App>) -> Option<f64> {
    harness
        .query_all_by_role(Role::Slider)
        .next()
        .and_then(|n| n.accesskit_node().numeric_value())
}

fn click(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(HOLD);
}

#[test]
fn braking_effort_shows_with_braking_and_shuttle_beeps_turn_off() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    platform::dispatch(Input::SetTreadmill(link::TM_ON | link::DEFAULT_TM));
    let mut h = Harness::builder()
        .with_size([411.0, 2400.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);
    h.state_mut().open(Page::Settings);
    h.run_steps(5);
    let tm = || store.test_settings().tm;
    // Braking on at first, all of it; the slider at 100%.
    assert_eq!(link::tm_brake_pct(tm()), 100);
    assert_eq!(share(&h), Some(100.0));
    // Two steps down: 90%.
    h.get_by_role(Role::Slider).focus();
    h.run_steps(2);
    for _ in 0..2 {
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
    }
    h.run_steps(HOLD);
    assert_eq!(link::tm_brake_pct(tm()), 90);
    // Typed: taken in 5% steps.
    let node = h
        .get_all_by_label(SHARE)
        .find(|n| n.value().is_some())
        .unwrap();
    assert_eq!(node.value().as_deref(), Some("90"));
    node.click();
    h.run_steps(2);
    for c in ["7", "7"] {
        h.get_all_by_label(SHARE)
            .find(|n| n.value().is_some())
            .unwrap()
            .type_text(c);
        h.run_steps(2);
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(HOLD);
    assert_eq!(link::tm_brake_pct(tm()), 75);
    assert_eq!(share(&h), Some(75.0));
    // Back to 90 with the slider's keys.
    h.get_by_role(Role::Slider).focus();
    h.run_steps(2);
    for _ in 0..3 {
        h.key_press(egui::Key::ArrowRight);
        h.run_steps(2);
    }
    h.run_steps(HOLD);
    assert_eq!(link::tm_brake_pct(tm()), 90);
    // Braking off: no slider, the share kept for when it's back.
    click(&mut h, BRAKE);
    assert_eq!(link::tm_brake_pct(tm()), 0);
    assert_eq!(share(&h), None);
    assert!(h.query_all_by_label(SHARE).next().is_none());
    assert_eq!(link::tm_brake_share(tm()), 90);
    click(&mut h, BRAKE);
    assert_eq!(link::tm_brake_pct(tm()), 90);
    assert_eq!(share(&h), Some(90.0));
    // Down to 0: Count braking too goes off, and back on at 100%.
    let node = h
        .get_all_by_label(SHARE)
        .find(|n| n.value().is_some())
        .unwrap();
    node.click();
    h.run_steps(2);
    h.get_all_by_label(SHARE)
        .find(|n| n.value().is_some())
        .unwrap()
        .type_text("0");
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(HOLD);
    assert_eq!(link::tm_brake_pct(tm()), 0);
    assert_eq!(share(&h), None);
    click(&mut h, BRAKE);
    assert_eq!(link::tm_brake_pct(tm()), 100);
    h.get_by_role(Role::Slider).focus();
    h.run_steps(2);
    for _ in 0..20 {
        h.key_press(egui::Key::ArrowLeft);
        h.run_steps(2);
    }
    h.run_steps(HOLD);
    assert_eq!(link::tm_brake_pct(tm()), 0, "slid to 0");
    assert_eq!(share(&h), None);
    // Shuttle beeps: on at first; off sets the bit, the rest kept.
    assert_eq!(tm() & link::TM_QUIET, 0);
    click(&mut h, "Shuttle beeps");
    assert_ne!(tm() & link::TM_QUIET, 0);
    assert_eq!(link::tm_brake_pct(tm()), 0);
    assert_eq!(link::tm_brake_share(tm()), 100);
    click(&mut h, "Shuttle beeps");
    assert_eq!(tm() & link::TM_QUIET, 0);
}
