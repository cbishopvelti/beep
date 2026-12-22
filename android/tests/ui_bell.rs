//! Settings' "Bell at each target and new PB" (`egui_kittest`, no
//! pixels, the demo data) on a 320 dp phone with text at 1.5 and on 411
//! dp: there (on, at first) with Police role levels on the rings off, for
//! a personal best, and once the UK police test turns that on, right
//! under it and its line, inside the card; still there while it's off
//! again, and kept with other speeds.
//! Switching it off is saved at once, sends the watch nothing, leaves Beep
//! on the phone and the roles as they were, and a new App reads it back.
//! (When the bell rings is `run.rs`'s own tests', and which settings let it
//! play `run::Cue::plays`'.) A file of its own: the text size comes from
//! `BEEP_FONT_SCALE`, which is the process's, and the process has one store.

use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const BELL: &str = "Bell at each target and new PB";
const ROLES: &str = "Police role levels on the rings";
const UNDER: &str = "The Test page's rings name the level each police role needs";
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
fn the_bell_at_each_roles_level() {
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
        platform::dispatch(Input::SetBell(true));
        let mut h = harness(width);

        // There with the roles off: a personal best rings it too.
        assert!(on(&h, BELL), "{}", case("standard"));
        // There, on, once the police test is chosen (which turns the roles
        // on): under the roles' switch and its line, inside the card.
        h.state_mut().open(Page::Settings);
        h.run_steps(3);
        h.get_by_label(POLICE).click();
        h.run_steps(3);
        h.state_mut().open(Page::Technical);
        h.run_steps(5);
        assert_eq!(store.test_settings().p, Prog::POLICE);
        assert!(on(&h, BELL), "{}", case("on at first"));
        let beep = h.get_by_label("Beep on the phone").rect();
        let roles = h.get_by_label(ROLES).rect();
        let under = h.get_by_label_contains(UNDER).rect();
        let bell = h.get_by_label(BELL).rect();
        assert!(
            bell.left() >= beep.left() - 0.5 && bell.right() <= beep.right() + 0.5,
            "{}: {bell:?} outside {beep:?}",
            case("inside the card")
        );
        assert!(
            roles.bottom() <= under.top() + 0.5 && under.bottom() <= bell.top() + 0.5,
            "{}: {roles:?} {under:?} {bell:?}",
            case("under the roles")
        );
        // Nothing else between them.
        let between = h
            .root()
            .children_recursive()
            .filter(|n| n.children().next().is_none())
            .filter(|n| {
                let r = n.rect();
                r.top() >= under.bottom() - 0.5 && r.bottom() <= bell.top() + 0.5
            })
            .count();
        assert_eq!(between, 0, "{}", case("right under"));

        // Off: saved at once, nothing for the watch, the rest as it was.
        platform::take_sent();
        let (before, pending) = store.test_settings_pending();
        h.get_by_label(BELL).click();
        h.run_steps(3);
        assert!(!on(&h, BELL), "{}", case("off"));
        let (after, still) = store.test_settings_pending();
        assert!(!after.bell);
        assert_eq!((after.beep, after.roles), (before.beep, before.roles));
        assert_eq!(still, pending);
        let sent = platform::take_sent();
        assert!(sent.is_empty(), "{}: {sent:?}", case("sent"));
        // Read back by a new App, and on again.
        drop(h);
        let mut h = harness(width);
        assert!(!on(&h, BELL), "{}", case("read back"));
        h.get_by_label(BELL).click();
        h.run_steps(3);
        assert!(store.test_settings().bell && on(&h, BELL));

        // Police role levels on the rings off: the bell's switch stays, as
        // it was.
        h.get_by_label(ROLES).click();
        h.run_steps(3);
        assert!(!store.test_settings().roles);
        assert!(on(&h, BELL), "{}", case("roles off"));
        assert!(store.test_settings().bell);
        h.get_by_label(ROLES).click();
        h.run_steps(3);
        assert!(on(&h, BELL), "{}", case("roles on again"));

        // Other speeds: still there with the roles, and kept.
        h.state_mut().open(Page::Settings);
        h.run_steps(3);
        h.get_by_label("8, 9").click();
        h.run_steps(3);
        h.state_mut().open(Page::Technical);
        h.run_steps(5);
        assert!(on(&h, BELL), "{}", case("8, 9 again"));
        assert!(store.test_settings().bell && store.test_settings().roles);
        drop(h);
    }
}
