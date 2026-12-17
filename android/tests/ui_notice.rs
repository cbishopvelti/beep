//! Technical settings' "Notification while a test runs" (`egui_kittest`,
//! no pixels, the demo data) on a 320 dp phone with text at 1.5: Hidden
//! with Allow while Android hides it (`BEEP_NOTICE=off`), which asks
//! (`platform::allow_notice`), and Shown with Change once it shows. A file
//! of its own: `BEEP_NOTICE` and `BEEP_FONT_SCALE` are the process's.

use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const NOTICE: &str = "Notification while a test runs";

fn harness() -> Harness<'static, App> {
    let store = platform::store().unwrap();
    let mut harness = Harness::builder()
        .with_size([320.0, 2000.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    harness.run_steps(3);
    harness.state_mut().open(Page::Technical);
    harness.run_steps(5);
    harness
}

#[test]
fn the_test_notification_row() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    platform::open(dir.path()).unwrap();
    // SAFETY: the only test in this process, and nothing else reads the
    // environment while it's set.
    unsafe {
        std::env::set_var("BEEP_FONT_SCALE", "1.5");
        std::env::set_var("BEEP_NOTICE", "off");
    }
    let mut h = harness();
    h.get_by_label(NOTICE);
    h.get_by_label("Hidden");
    assert!(h.query_by_label("Change").is_none());
    let before = platform::notice_asked();
    h.get_by_label("Allow").click();
    h.run_steps(3);
    assert_eq!(platform::notice_asked(), before + 1, "Allow asks");

    // SAFETY: as above.
    unsafe { std::env::remove_var("BEEP_NOTICE") };
    h.run_steps(3);
    h.get_by_label("Shown");
    assert!(h.query_by_label("Allow").is_none());
    h.get_by_label("Change").click();
    h.run_steps(3);
    assert_eq!(
        platform::notice_asked(),
        before + 2,
        "Change opens the settings"
    );
}
