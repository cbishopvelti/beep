//! Settings' Treadmill incline (`egui_kittest`, no pixels, the demo data):
//! the Fixed incline switch turns a box on, at 1.0% at first, that steps by
//! 0.1% and takes a number typed with a point, brought into 0.0 to 15.0%;
//! off, each level's own again, and on, the last one back; with each
//! level's own, a link to Technical settings, where its options are. Steps and
//! digits go to the watch as one `beeptest-set`, once they stop. A comma
//! typed for the point is the point. A file of its own: the process has
//! one store.

use beep_android::link;
use beep_android::sync::Input;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const BOX: &str = "Incline, %";
/// The way from each level's own incline to its options.
const LINK: &str = "Braking and air resistance: Technical settings";

/// Frames past Settings' hold on a stepper's taps (0.7 s at 30 a second).
const HOLD: usize = 25;

/// Taps `name`, and waits past the hold.
fn click(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(HOLD);
}

/// The `beeptest-set` lines sent since the last call.
fn sets() -> Vec<String> {
    platform::take_sent()
        .into_iter()
        .filter(|l| l.contains("beeptest-set"))
        .collect()
}

/// What the box holds.
fn shown(harness: &Harness<'_, App>) -> String {
    harness
        .get_all_by_label(BOX)
        .find_map(|n| n.value())
        .unwrap_or_else(|| panic!("no box"))
}

/// Taps the box and types `text` into it, then Done.
fn type_into(harness: &mut Harness<'_, App>, text: &str) {
    let node = harness
        .get_all_by_label(BOX)
        .find(|n| n.value().is_some())
        .unwrap();
    node.click();
    harness.run_steps(2);
    for c in text.chars() {
        let node = harness
            .get_all_by_label(BOX)
            .find(|n| n.value().is_some())
            .unwrap();
        node.type_text(&c.to_string());
        harness.run_steps(2);
    }
    harness.key_press(egui::Key::Enter);
    harness.run_steps(HOLD);
}

#[test]
fn a_fixed_incline_is_switched_on_stepped_by_a_tenth_and_typed() {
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
    let fixed = || link::tm_fixed(store.test_settings().tm);
    // Each level's own: no box, and the way to its options (on Technical
    // settings, not here).
    assert_eq!(fixed(), None);
    assert!(h.query_all_by_label(BOX).next().is_none());
    assert!(
        h.query_all_by_label("Count air resistance")
            .next()
            .is_none()
    );
    h.get_by_label(LINK);
    // On: 1.0%, and the way to the options goes.
    click(&mut h, "Fixed incline");
    assert_eq!(fixed(), Some(10));
    assert_eq!(shown(&h), "1.0");
    assert!(h.query_all_by_label(LINK).next().is_none());
    // A tenth a step.
    click(&mut h, "More incline");
    assert_eq!(fixed(), Some(11));
    click(&mut h, "Less incline");
    click(&mut h, "Less incline");
    assert_eq!(fixed(), Some(9));
    assert_eq!(shown(&h), "0.9");
    // Quick taps (or a held button): shown at once, sent once they stop.
    sets();
    h.get_by_label("More incline").click();
    h.run_steps(3);
    h.get_by_label("More incline").click();
    h.run_steps(3);
    assert_eq!(shown(&h), "1.1");
    assert!(sets().is_empty(), "not while they're coming");
    assert_eq!(fixed(), Some(9));
    h.run_steps(HOLD);
    assert_eq!(fixed(), Some(11));
    assert_eq!(sets().len(), 1, "one line for both");
    // Typed, with a point, or the comma a keyboard may have for it; past
    // 15%, 15%.
    type_into(&mut h, "2.5");
    assert_eq!(fixed(), Some(25));
    assert_eq!(shown(&h), "2.5");
    assert_eq!(sets().len(), 1, "one line for the digits");
    type_into(&mut h, "3,5");
    assert_eq!(fixed(), Some(35));
    assert_eq!(shown(&h), "3.5");
    type_into(&mut h, "40");
    assert_eq!(fixed(), Some(150));
    // Off: each level's own, the options kept; on, the last one back.
    click(&mut h, "Fixed incline");
    assert_eq!(fixed(), None);
    assert_eq!(
        store.test_settings().tm % link::TM_FIXED,
        link::TM_ON | link::DEFAULT_TM
    );
    click(&mut h, "Fixed incline");
    assert_eq!(fixed(), Some(150));
    assert_eq!(shown(&h), "15.0");
    // Each level's own again; the link opens Technical settings, with the
    // options.
    click(&mut h, "Fixed incline");
    click(&mut h, LINK);
    assert_eq!(h.state().page(), &Page::Technical);
    h.get_by_label("Count air resistance");
}
