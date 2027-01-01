//! Settings' "Police role levels on the rings" (`egui_kittest`, no pixels,
//! the demo data) on a 320 dp phone with text at 1.5 and on 411 dp: there
//! with any speeds (off at first, with the line for other speeds), turned
//! on by choosing the UK police test (the line for it then), its switch and
//! the line under it inside the card and clear of each other. Switching it
//! off is saved at once, sends the watch nothing, and a new App reads it
//! back; other speeds keep it as it is, and it can be turned on with them,
//! their Test page drawing with it. The Test page with the police test
//! still draws in each of its states, ready,
//! counting down, running (the watch's test, past 5.4) and done, with the
//! roles on the rings and without, with every piece of text and every
//! button inside the screen and none over another; the rings say what
//! they always said. (Where the labels go on the rings is `ui/ring_text.rs`'s
//! own tests'.) A file of its own: the text size comes from
//! `BEEP_FONT_SCALE`, which is the process's, and the process has one store.

use beep_android::run::{self, Phase};
use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

const ROW: &str = "Police role levels on the rings";
const UNDER: &str = "The Test page's rings name the level each police role needs";
const UNDER_OTHER: &str = "The Test page's rings mark the levels the police roles need on";
const POLICE: &str = "UK police (15 m)";

fn harness(width: f32, page: Page) -> Harness<'static, App> {
    let store = platform::store().unwrap();
    let mut harness = Harness::builder()
        .with_size([width, 2000.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    harness.run_steps(3);
    harness.state_mut().open(page);
    harness.run_steps(5);
    harness
}

fn phase() -> Phase {
    let store = platform::store().unwrap();
    platform::test_snapshot(&store.watch_state(), &store.test_settings()).phase
}

fn set_speeds(p: Prog) {
    platform::dispatch(Input::SetTest {
        m: None,
        p: Some(p),
        gps: None,
        beep: None,
    });
}

/// The switch's state, as TalkBack hears it.
fn on(harness: &Harness<'_, App>) -> bool {
    harness.get_by_label(ROW).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// The watch's `live` for its police test `f`, `t` s in.
fn live_run(f: &str, t: &str) {
    let extras: BTreeMap<String, String> = [
        ("event", "live"),
        ("st", "run"),
        ("f", f),
        ("m", "15"),
        ("p", "3"),
        ("gps", "false"),
        ("t", t),
        ("bpm", "176"),
        ("gs", ""),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    platform::from_watch(&extras);
}

/// Every leaf with words (text, or a button's name) inside the screen
/// `width` wide, and none over another.
fn nothing_overlaps(harness: &Harness<'_, App>, width: f32, case: &str) {
    let leaves: Vec<(String, egui::Rect)> = harness
        .root()
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter_map(|n| {
            let a = n.accesskit_node();
            let words = a
                .value()
                .map(|v| v.to_string())
                .or_else(|| a.label().map(|l| l.to_string()))
                .filter(|w| !w.is_empty())?;
            Some((words, n.rect()))
        })
        .collect();
    assert!(leaves.len() > 4, "{case}: {leaves:?}");
    for (i, (w, r)) in leaves.iter().enumerate() {
        assert!(
            r.left() >= -0.5 && r.right() <= width + 0.5,
            "{case}: {w:?} {r:?} is off the screen"
        );
        for (v, s) in &leaves[i + 1..] {
            // Start's square has the menu's button in its corner, but the
            // ring in it, all that takes a tap, is clear of it.
            if w == "Start" && v == "Menu" {
                let away = (s.right_bottom() - r.center()).length();
                assert!(away >= r.width() / 2.0, "{case}: {r:?} is over {v:?} {s:?}");
                continue;
            }
            // Nor does Settings' tile, in its bottom right corner, cover the
            // ring: its rectangle does (`ring_buttons.rs`'s tests).
            if w == "Start" && v == "Settings" {
                continue;
            }
            assert!(
                !r.shrink(0.5).intersects(s.shrink(0.5)),
                "{case}: {w:?} {r:?} is over {v:?} {s:?}"
            );
        }
    }
}

#[test]
fn role_levels_on_the_rings_with_any_speeds() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    for (i, (width, scale)) in [(320.0, 1.5), (411.0, 1.0)].into_iter().enumerate() {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}: {what}");
        set_speeds(Prog::STANDARD);
        platform::dispatch(Input::SetRoles(false));
        let mut h = harness(width, Page::Technical);

        // There with other speeds, off, with their line.
        assert!(!on(&h), "{}", case("standard"));
        h.get_by_label_contains(UNDER_OTHER);
        assert!(h.query_by_label_contains(UNDER).is_none());
        // There, on, once the police test is chosen, inside the card (whose
        // width the Beep on the phone switch takes), the line under it.
        h.state_mut().open(Page::Settings);
        h.run_steps(3);
        h.get_by_label(POLICE).click();
        h.run_steps(3);
        h.state_mut().open(Page::Technical);
        h.run_steps(5);
        assert_eq!(store.test_settings().p, Prog::POLICE);
        assert!(on(&h), "{}", case("on with the police test"));
        assert!(h.query_by_label_contains(UNDER_OTHER).is_none());
        let beep = h.get_by_label("Beep on the phone").rect();
        let row = h.get_by_label(ROW).rect();
        let under = h.get_by_label_contains(UNDER).rect();
        for (what, r) in [("the switch", row), ("the line under it", under)] {
            assert!(
                r.left() >= beep.left() - 0.5 && r.right() <= beep.right() + 0.5,
                "{}: {r:?} outside {beep:?}",
                case(what)
            );
        }
        assert!(
            under.top() >= row.bottom() - 0.5,
            "{}: {under:?} {row:?}",
            case("the line under the switch")
        );
        nothing_overlaps(&h, width, &case("Settings, the police test"));

        // Off: saved at once, nothing for the watch (what was pending for
        // it, the police test, as it was).
        platform::take_sent();
        let pending = store.test_settings_pending().1;
        h.get_by_label(ROW).click();
        h.run_steps(3);
        assert!(!on(&h), "{}", case("off"));
        assert!(!store.test_settings().roles);
        assert_eq!(store.test_settings_pending().1, pending);
        let sent = platform::take_sent();
        assert!(sent.is_empty(), "{}: {sent:?}", case("sent"));
        // Read back by a new App.
        drop(h);
        let mut h = harness(width, Page::Technical);
        assert!(!on(&h), "{}", case("read back"));
        // Other speeds: kept off, then on with them, and drawn so.
        h.state_mut().open(Page::Settings);
        h.run_steps(3);
        h.get_by_label("8, 9").click();
        h.run_steps(3);
        h.state_mut().open(Page::Technical);
        h.run_steps(5);
        assert!(!on(&h), "{}", case("8, 9 again"));
        assert!(!store.test_settings().roles);
        h.get_by_label(ROW).click();
        h.run_steps(3);
        assert!(
            on(&h) && store.test_settings().roles,
            "{}",
            case("on with 8, 9")
        );
        nothing_overlaps(&h, width, &case("Settings, 8, 9"));
        drop(h);
        let h = harness(width, Page::Test);
        assert_eq!(phase(), Phase::Ready);
        h.get_by_label("Start");
        nothing_overlaps(&h, width, &case("Test, 8, 9, roles on"));
        drop(h);
        // Off again, the police test turns it on.
        platform::dispatch(Input::SetRoles(false));
        let mut h = harness(width, Page::Technical);
        h.state_mut().open(Page::Settings);
        h.run_steps(3);
        h.get_by_label(POLICE).click();
        h.run_steps(3);
        h.state_mut().open(Page::Technical);
        h.run_steps(5);
        assert!(on(&h), "{}", case("the police test again"));
        drop(h);

        // The Test page in each state, the roles on its rings and not.
        for roles in [false, true] {
            platform::dispatch(Input::SetRoles(roles));
            assert_eq!(store.test_settings().roles, roles);
            let mut h = harness(width, Page::Test);
            let case = |what: &str| case(&format!("roles {roles}, {what}"));
            assert_eq!(phase(), Phase::Ready);
            h.get_by_label("Start");
            h.get_by_label("15 m · UK police test");
            nothing_overlaps(&h, width, &case("ready"));

            platform::dispatch(Input::Test(run::Input::Start));
            h.run_steps(3);
            assert_eq!(phase(), Phase::Countdown);
            h.get_by_label_contains("Get ready: ");
            nothing_overlaps(&h, width, &case("counting down"));
            platform::dispatch(Input::Test(run::Input::Stop { cancel: true }));

            // The watch's, 3 s past 5.4.
            let f = format!(
                "beeptest.{}.csv",
                1_800_000_000 + 10 * i + usize::from(roles)
            );
            live_run(&f, "218.71");
            h.run_steps(3);
            assert_eq!(phase(), Phase::Running);
            h.get_by_label_contains("Level 5 of 10, shuttle 5/9, ");
            nothing_overlaps(&h, width, &case("running"));

            platform::dispatch(Input::Test(run::Input::Stop { cancel: false }));
            h.run_steps(3);
            assert_eq!(phase(), Phase::Done);
            h.get_by_label("Done: 5.4");
            // The score is in the box, not the rings' middle.
            h.get_by_label("5.4");
            h.get_by_label("level 5, shuttle 4");
            nothing_overlaps(&h, width, &case("done"));
            platform::dispatch(Input::Test(run::Input::New));
            h.run_steps(3);
            assert_eq!(phase(), Phase::Ready);
        }
    }
}
