//! The Test page in each of its states on small phones with large text
//! (`egui_kittest`, no pixels, the demo data): ready, counting down,
//! running (a watch test with its heart rate and GPS speed) and done (and
//! ready after a cancel on the watch, and done there unheard), at
//! 320, 360 and 411 dp with the phone's font size from 1 to 1.5 (which the
//! app keeps to 1.3). Every piece of text and every button is inside the
//! screen, and none is over another (the ring says it shows 10 levels of
//! the test). The text inside the rings is checked against them in
//! `ui/test.rs`'s own tests. A file of its own:
//! the text size comes from `BEEP_FONT_SCALE`, which is the process's.

use beep_android::run::{self, Phase};
use beep_android::sync::Input;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

fn phase() -> Phase {
    let store = platform::store().unwrap();
    platform::test_snapshot(&store.watch_state(), &store.test_settings()).phase
}

/// The watch's `live` for its test `f`, 95 s in, with a heart rate and a
/// GPS speed.
fn live_run(f: &str) {
    let extras: BTreeMap<String, String> = [
        ("event", "live"),
        ("st", "run"),
        ("f", f),
        ("m", "20"),
        ("p", "0"),
        ("gps", "true"),
        ("t", "95.00"),
        ("bpm", "188"),
        ("gs", "10.4"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    platform::from_watch(&extras);
}

/// The watch's `live` with no test (`end` for `f`, that just ended).
fn live_idle(f: &str, end: &str) {
    let extras: BTreeMap<String, String> =
        [("event", "live"), ("st", "idle"), ("f", f), ("end", end)]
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
            // Delete goes round it (`ring_buttons.rs`'s tests).
            if w == "Delete hold" && v == "Menu" {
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
fn the_test_page_fits_small_phones_with_large_text() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    for (i, (width, scale)) in [
        (411.0, 1.0),
        (411.0, 1.5),
        (360.0, 1.0),
        (360.0, 1.5),
        (320.0, 1.0),
        (320.0, 1.3),
        (320.0, 1.5),
    ]
    .into_iter()
    .enumerate()
    {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let mut harness = Harness::builder()
            .with_size([width, 1600.0])
            .with_step_dt(1.0 / 30.0)
            .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
        harness.run_steps(3);
        harness.state_mut().open(Page::Test);
        harness.run_steps(5);
        let case = |state: &str| format!("{width} wide, text at {scale}, {state}");

        assert_eq!(phase(), Phase::Ready);
        // No title over the rings: they start by the top of the screen.
        assert!(harness.query_by_label("Test").is_none());
        let start = harness.get_by_label("Start").rect();
        assert!(start.top() <= 34.0, "{}: {start:?}", case("ready"));
        nothing_overlaps(&harness, width, &case("ready"));

        platform::dispatch(Input::Test(run::Input::Start));
        harness.run_steps(3);
        assert_eq!(phase(), Phase::Countdown);
        nothing_overlaps(&harness, width, &case("counting down"));
        platform::dispatch(Input::Test(run::Input::Stop { cancel: true }));

        live_run(&format!("beeptest.{}.csv", 1_800_000_000 + i));
        harness.run_steps(3);
        assert_eq!(phase(), Phase::Running);
        harness.get_by_label("♥ 188 bpm");
        harness.get_by_label("GPS 10.4 kmh");
        // The whole test's ring: 10 levels (Settings' default).
        harness.get_by_label_contains(" of 10, shuttle ");
        // The level, the shuttle and the seconds are in the box under the
        // rings, not in them.
        harness.get_by_label("Level");
        harness.get_by_label("Avg bpm");
        harness.get_by_label_contains(" s to the beep");
        nothing_overlaps(&harness, width, &case("running"));

        platform::dispatch(Input::Test(run::Input::Pause));
        harness.run_steps(3);
        harness.get_by_label("Delete hold");
        harness.get_by_label("Finish");
        harness.get_by_label_contains("Resume at ");
        harness.get_by_label_contains("Rejoin at ");
        nothing_overlaps(&harness, width, &case("paused"));

        platform::dispatch(Input::Test(run::Input::Stop { cancel: false }));
        harness.run_steps(3);
        assert_eq!(phase(), Phase::Done);
        harness.get_by_label("See the result");
        nothing_overlaps(&harness, width, &case("done"));
        platform::dispatch(Input::Test(run::Input::New));

        // Cancelled on the watch: ready, saying so.
        let f = format!("beeptest.{}.csv", 1_800_000_100 + i);
        live_run(&f);
        live_idle(&f, "cancelled");
        harness.run_steps(3);
        assert_eq!(phase(), Phase::Ready);
        harness.get_by_label_contains("cancelled on the watch");
        nothing_overlaps(&harness, width, &case("ready, cancelled on the watch"));
        // Ended on the watch unheard: done, with no score yet.
        live_run(&format!("beeptest.{}.csv", 1_800_000_200 + i));
        live_idle("", "");
        harness.run_steps(3);
        assert_eq!(phase(), Phase::Done);
        harness.get_by_label("Done: ended on the watch");
        nothing_overlaps(&harness, width, &case("done on the watch, unheard"));
        platform::dispatch(Input::Test(run::Input::New));
    }
}
