//! Settings' Alternating levels (`egui_kittest`, no pixels, the demo data):
//! the switch turns them on, 2 levels back for all of one at first, with
//! any speeds; the levels back step and take a number typed, the length a
//! percentage, and each goes to the watch as one `beeptest-set` once it
//! stops. Other speeds go on alternating, and off then on brings back how
//! they did. A file of its own: the process has one store.

use beep_android::store::WatchState;
use beep_android::sync::Input;
use beep_android::tables::{Alt, Prog};
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const SWITCH: &str = "Alternating levels";
const BACK: &str = "Levels back, number";
const LENGTH: &str = "Step back length, %";

/// Frames past Settings' hold on a stepper's taps (0.7 s at 30 a second).
const HOLD: usize = 25;

fn click(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(HOLD);
}

/// What the box `name` holds.
fn shown(harness: &Harness<'_, App>, name: &str) -> String {
    harness
        .get_all_by_label(name)
        .find_map(|n| n.value())
        .unwrap_or_else(|| panic!("no box {name}"))
}

/// Taps the box `name` and types `text` into it, then Done.
fn type_into(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    let with_value = |h: &Harness<'_, App>, keys: Option<&str>| {
        let node = h
            .get_all_by_label(name)
            .find(|n| n.value().is_some())
            .unwrap();
        match keys {
            Some(k) => node.type_text(k),
            None => node.click(),
        }
    };
    with_value(harness, None);
    harness.run_steps(2);
    with_value(harness, Some(text));
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(HOLD);
}

#[test]
fn alternating_levels_are_switched_on_and_set() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    platform::dispatch(Input::SetTest {
        m: Some(20),
        p: Some(Prog::STANDARD),
        gps: None,
        beep: None,
    });
    // A watch app that takes a step back as long as its level at most.
    let watch = WatchState {
        version: Some("0.0.27".into()),
        alt: 100,
        ..store.watch_state()
    };
    store.save_watch_state(&watch).unwrap();
    let mut h = Harness::builder()
        .with_size([411.0, 2400.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);
    h.state_mut().open(Page::Settings);
    h.run_steps(5);
    let p = || store.test_settings().p;
    let set = |back, pct| Prog::STANDARD.with_alt(Alt::new(back, pct));
    h.get_by_label("Steps back to an easier level after each new one.");
    assert!(h.query_all_by_label(BACK).next().is_none());
    // On: 2 back, 100%, and the order that gives.
    click(&mut h, SWITCH);
    assert_eq!(p(), set(2, 100));
    assert_eq!(
        (shown(&h, BACK), shown(&h, LENGTH)),
        ("2".into(), "100".into())
    );
    h.get_by_label("Back at level 1: all of its 7 shuttles.");
    // Up to twice the level: a watch app from before that says so.
    type_into(&mut h, LENGTH, "200");
    assert_eq!(p(), set(2, 200));
    h.get_by_label("Back at level 1: 14 shuttles, its 7 and 7 more.");
    h.get_by_label_contains("Step backs longer than a level need Beep Test 0.0.31");
    type_into(&mut h, LENGTH, "50");
    assert_eq!(p(), set(2, 50));
    assert!(h.query_by_label_contains("Step backs longer").is_none());
    h.get_by_label("Levels 1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4...");
    h.get_by_label("Back at level 1: 4 of its 7 shuttles.");
    // Quick taps: shown at once, sent as one.
    platform::take_sent();
    h.get_by_label("More levels back").click();
    h.run_steps(3);
    h.get_by_label("More levels back").click();
    h.run_steps(3);
    assert_eq!(shown(&h, BACK), "4");
    assert_eq!(p(), set(2, 50), "not while they're coming");
    h.run_steps(HOLD);
    assert_eq!(p(), set(4, 50));
    let sent: Vec<String> = platform::take_sent()
        .into_iter()
        .filter(|l| l.contains("beeptest-set"))
        .collect();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("a4x50:0"), "{sent:?}");
    // Typed, within its range.
    type_into(&mut h, LENGTH, "33");
    assert_eq!((p(), shown(&h, LENGTH)), (set(4, 33), "33".into()));
    h.run_steps(HOLD);
    assert_eq!(p(), set(4, 33), "the slider leaves it alone");
    type_into(&mut h, BACK, "99");
    assert_eq!(p(), set(20, 33));
    // Other speeds alternate the same way, custom ones stepped too.
    click(&mut h, "Custom");
    assert_eq!(p().alt(), Alt::new(20, 33));
    assert!(p().is_custom());
    click(&mut h, "Faster start");
    assert_eq!(p().alt(), Alt::new(20, 33));
    click(&mut h, "UK police (15 m)");
    assert_eq!(p(), Prog::POLICE.with_alt(Alt::new(20, 33)));
    click(&mut h, "8, 9");
    // Off, and on again as they were.
    click(&mut h, SWITCH);
    assert_eq!(p(), Prog::STANDARD);
    click(&mut h, SWITCH);
    assert_eq!(p(), set(20, 33));
}
