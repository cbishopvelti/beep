//! Settings' "Say at each new level" (`egui_kittest`, no pixels, the demo
//! data) on a 320 dp phone with text at 1.5 and on 411 dp: its title and
//! three switches, each on at first, right under Beep on the phone in that
//! order, inside the card and none over another, with every kind of test
//! (the standard speeds, the UK police test, custom speeds) and with Beep
//! on the phone off. Each switched off is saved at once on its own, sends
//! the watch nothing and leaves the rest as they were, and a new App reads
//! them back. (What's said is `run.rs`'s own tests', and that it's said
//! `tests/platform_say.rs`'.) A file of its own: the text size comes from
//! `BEEP_FONT_SCALE`, which is the process's, and the process has one
//! store.

use beep_android::store::{Say, TestSettings};
use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const TITLE: &str = "Say at each new level";
const SWITCHES: [&str; 3] = ["The level", "Its speed", "Heart rate over the last level"];
const BEEP: &str = "Beep on the phone";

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

/// The title and the switches right under Beep on the phone, in order,
/// inside the card (Beep on the phone's row is the card's width) and
/// clear of each other, all on or as `want`.
fn group_fits(harness: &Harness<'_, App>, want: [bool; 3], case: &str) {
    let beep = harness.get_by_label(BEEP).rect();
    let mut rects = vec![harness.get_by_label(TITLE).rect()];
    rects.extend(SWITCHES.iter().map(|s| harness.get_by_label(s).rect()));
    let mut above = beep;
    for (r, name) in rects.iter().zip(std::iter::once(&TITLE).chain(&SWITCHES)) {
        assert!(
            r.left() >= beep.left() - 0.5 && r.right() <= beep.right() + 0.5,
            "{case}: {name} {r:?} is outside the card ({beep:?})"
        );
        assert!(
            r.top() >= above.bottom() - 0.5,
            "{case}: {name} {r:?} isn't under {above:?}"
        );
        assert!(r.width() > 0.0 && r.height() > 0.0, "{case}: {name}");
        above = *r;
    }
    // Nothing else between Beep on the phone and the title.
    let title = rects[0];
    let between = harness
        .root()
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter(|n| {
            let r = n.rect();
            r.top() >= beep.bottom() - 0.5 && r.bottom() <= title.top() + 0.5
        })
        .count();
    assert_eq!(between, 0, "{case}: right under Beep on the phone");
    // And Test ring levels after them.
    let ring = harness.get_by_label("Test ring levels").rect();
    assert!(ring.top() >= above.bottom() - 0.5, "{case}: {ring:?}");
    for (s, want) in SWITCHES.iter().zip(want) {
        assert_eq!(on(harness, s), want, "{case}: {s}");
    }
}

#[test]
fn say_at_each_new_level_has_three_switches() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}: {what}");
        platform::dispatch(Input::SetTest {
            m: Some(20),
            p: Some(Prog::STANDARD),
            gps: None,
            beep: Some(true),
        });
        platform::dispatch(Input::SetSay(Say::default()));
        let mut h = harness(width);
        group_fits(&h, [true; 3], &case("on at first"));

        // With every kind of test.
        for chip in ["UK police (15 m)", "Custom", "8, 9"] {
            h.state_mut().open(Page::Settings);
            h.run_steps(3);
            h.get_by_label(chip).click();
            h.run_steps(3);
            h.state_mut().open(Page::Technical);
            h.run_steps(5);
            group_fits(&h, [true; 3], &case(chip));
        }
        // Whether the phone beeps or not.
        h.get_by_label(BEEP).click();
        h.run_steps(3);
        assert!(!store.test_settings().beep);
        group_fits(&h, [true; 3], &case("Beep on the phone off"));

        // Each off on its own: saved at once, nothing for the watch, the
        // rest as they were.
        for (i, s) in SWITCHES.iter().enumerate() {
            platform::take_sent();
            let (before, pending) = store.test_settings_pending();
            h.get_by_label(s).click();
            h.run_steps(3);
            let mut want = [true; 3];
            want[i] = false;
            group_fits(&h, want, &case(&format!("{s} off")));
            let (after, still) = store.test_settings_pending();
            assert_eq!(
                after.say,
                Say {
                    level: want[0],
                    speed: want[1],
                    bpm: want[2],
                    role: true,
                    coach: true,
                },
                "{}",
                case(s)
            );
            assert_eq!(
                after,
                TestSettings {
                    say: after.say,
                    ..before
                }
            );
            assert_eq!(still, pending);
            let sent = platform::take_sent();
            assert!(sent.is_empty(), "{}: {sent:?}", case("sent"));
            // On again.
            h.get_by_label(s).click();
            h.run_steps(3);
            assert_eq!(store.test_settings().say, Say::default());
        }

        // All off, read back by a new App, and on again.
        for s in SWITCHES {
            h.get_by_label(s).click();
            h.run_steps(3);
        }
        let off = Say {
            level: false,
            speed: false,
            bpm: false,
            role: true,
            coach: true,
        };
        assert_eq!(store.test_settings().say, off);
        drop(h);
        let mut h = harness(width);
        group_fits(&h, [false; 3], &case("read back"));
        for s in SWITCHES {
            h.get_by_label(s).click();
            h.run_steps(3);
        }
        assert_eq!(store.test_settings().say, Say::default());
        group_fits(&h, [true; 3], &case("on again"));
        drop(h);
    }
}
