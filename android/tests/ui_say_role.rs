//! Settings' "Say each target and new PB" (`egui_kittest`, no pixels, the
//! demo data) on a 320 dp phone with text at 1.5 and on 411 dp: there (on,
//! at first) with Police role levels on the rings off, for a personal
//! best, and once the UK police test turns that on, right under Bell at
//! each target and new PB, inside the card. Switching it off is saved at once, sends the watch
//! nothing, leaves the bell, the roles and Say at each new level as they
//! were, and a new App reads it back. (What's said is `run.rs`'s own
//! tests', and that it's said `tests/platform_say_role.rs`'.) A file of
//! its own: the text size comes from `BEEP_FONT_SCALE`, which is the
//! process's, and the process has one store.

use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const SAY: &str = "Say each target and new PB";
const BELL: &str = "Bell at each target and new PB";
const ROLES: &str = "Police role levels on the rings";
const POLICE: &str = "UK police (15 m)";

fn harness(width: f32) -> Harness<'static, App> {
    let store = platform::store().unwrap();
    let mut harness = Harness::builder()
        .with_size([width, 2000.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    harness.run_steps(3);
    harness.state_mut().open(Page::Technical);
    harness.run_steps(5);
    harness
}

/// A switch's state, as TalkBack hears it.
fn on(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn say_each_role_reached() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}: {what}");
        platform::dispatch(Input::SetTest {
            m: None,
            p: Some(Prog::STANDARD),
            gps: None,
            beep: None,
        });
        platform::dispatch(Input::SetRoles(false));
        let mut h = harness(width);

        // There with the roles off: a personal best is said too.
        assert!(on(&h, SAY), "{}", case("standard"));
        // There, on, once the police test is chosen: right under the bell,
        // inside the card.
        h.state_mut().open(Page::Settings);
        h.run_steps(3);
        h.get_by_label(POLICE).click();
        h.run_steps(3);
        h.state_mut().open(Page::Technical);
        h.run_steps(5);
        assert!(store.test_settings().roles);
        assert!(on(&h, SAY), "{}", case("on at first"));
        let beep = h.get_by_label("Beep on the phone").rect();
        let bell = h.get_by_label(BELL).rect();
        let say = h.get_by_label(SAY).rect();
        assert!(
            say.left() >= beep.left() - 0.5 && say.right() <= beep.right() + 0.5,
            "{}: {say:?} outside {beep:?}",
            case("inside the card")
        );
        assert!(
            bell.bottom() <= say.top() + 0.5 && say.top() - bell.bottom() < 16.0,
            "{}: {bell:?} {say:?}",
            case("under the bell")
        );

        // Off: saved at once, nothing for the watch, the rest as it was.
        platform::take_sent();
        let before = store.test_settings();
        h.get_by_label(SAY).click();
        h.run_steps(3);
        assert!(!on(&h, SAY), "{}", case("off"));
        let after = store.test_settings();
        assert!(!after.say.role);
        assert_eq!(
            (after.bell, after.roles, after.say.any()),
            (before.bell, before.roles, before.say.any())
        );
        let sent = platform::take_sent();
        assert!(sent.is_empty(), "{}: {sent:?}", case("sent"));
        // Read back by a new App, and on again.
        drop(h);
        let mut h = harness(width);
        assert!(!on(&h, SAY), "{}", case("read back"));
        h.get_by_label(SAY).click();
        h.run_steps(3);
        assert!(store.test_settings().say.role && on(&h, SAY));

        // The roles off the rings: still there, as it was.
        h.get_by_label(ROLES).click();
        h.run_steps(3);
        assert!(on(&h, SAY), "{}", case("roles off"));
        assert!(store.test_settings().say.role);
        drop(h);
    }
}
