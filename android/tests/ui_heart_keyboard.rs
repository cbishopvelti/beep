//! Settings' heart rate boxes and the phone's keyboard, headlessly
//! (`egui_kittest`, no pixels), on the demo data, at 411 x 891 dp: a box
//! tapped brings the keyboard up (pretended on the desktop with
//! `BEEP_KEYBOARD`, as `TextInputStub` reports it on the phone), the page
//! ends above it and scrolls the box into sight over it, and Done puts it
//! away. A file of its own: the keyboard is the process's.

use beep_android::heart::{self, Heart};
use beep_android::ui::{App, Page};
use beep_android::{health, ime, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const MAXIMUM: &str = "Maximum heart rate, bpm";

/// The maximum's box.
fn field<'h>(harness: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label(MAXIMUM)
        .find(|n| n.value().is_some())
        .unwrap()
}
const HEIGHT: f32 = 891.0;
const KEYBOARD: f32 = 400.0;

#[test]
fn the_box_typed_in_is_above_the_keyboard() {
    // SAFETY: the only test in this process, and nothing else reads the
    // environment while it's set.
    unsafe { std::env::set_var("BEEP_KEYBOARD", format!("{KEYBOARD}")) };
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    heart::save(&store, Heart::default().with_age(35)).unwrap();
    let mut harness = Harness::builder()
        .with_size([411.0, HEIGHT])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);
    harness.state_mut().open(Page::Settings);
    harness.run_steps(3);
    assert_eq!(ime::keyboard_px(), 0.0);
    // Tapped (the box is low on the page: brought into sight first).
    harness.state_mut().focus_heart_box(MAXIMUM);
    harness.run_steps(8);
    assert_eq!(ime::keyboard_px(), KEYBOARD);
    assert!(field(&harness).is_focused());
    let r = field(&harness).rect();
    assert!(
        r.top() >= 0.0 && r.bottom() <= HEIGHT - KEYBOARD,
        "{r:?} is under the keyboard"
    );
    // Typed, and Done: taken, and the keyboard goes.
    field(&harness).type_text("1");
    harness.run_steps(2);
    field(&harness).type_text("7");
    harness.run_steps(2);
    field(&harness).type_text("8");
    harness.run_steps(2);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(6);
    assert_eq!(ime::keyboard_px(), 0.0);
    assert!(!field(&harness).is_focused());
    assert_eq!(field(&harness).value().as_deref(), Some("178"));
    assert_eq!(heart::load(&store).max, Some(178));
}
