//! Settings' "Test ring levels" (`egui_kittest`, no pixels, the demo
//! data) on a 320 dp phone with text at 1.5 and on 411 dp: 10 at first in
//! its box; "−" steps down to 1 and no lower; the My best switch, which
//! says the level it gives (the highest reached on the test set, 20 m at
//! the standard speeds), takes the box away; off again, "+" steps up to 21
//! and no higher, and a number typed in the box is taken. Each change is
//! saved at once (nothing goes to the watch), and a new App reads it back.
//! The row's buttons and value keep clear of its label and inside the
//! card, and the Test page's ring says how many levels it shows. A file of
//! its own: the text size comes from `BEEP_FONT_SCALE`, which is the
//! process's, and the process has one store.

use beep_android::run::{self, Phase};
use beep_android::store::RingLevels;
use beep_android::sync::Input;
use beep_android::tables::{self, Prog};
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

const ROW: &str = "Test ring levels";
const BOX: &str = "Levels shown";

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
    harness.run_steps(4);
}

fn harness(width: f32, page: Page) -> Harness<'static, App> {
    let store = platform::store().unwrap();
    let mut harness = Harness::builder()
        .with_size([width, 1800.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    harness.run_steps(3);
    harness.state_mut().open(page);
    harness.run_steps(5);
    harness
}

/// The row's buttons and box: clear of the label and each other, and
/// inside the card (whose width the Beep on the phone switch takes).
fn row_fits(harness: &Harness<'_, App>, case: &str) {
    let label = harness.get_by_label(ROW).rect();
    let right = harness.get_by_label("Beep on the phone").rect().right();
    let parts: Vec<_> = ["Fewer levels", BOX, "More levels"]
        .iter()
        .map(|p| {
            let n = harness.get_all_by_label(p).last().unwrap();
            (*p, n.rect())
        })
        .collect();
    for (i, (p, r)) in parts.iter().enumerate() {
        assert!(!r.intersects(label), "{case}: {p} {r:?} is over the label");
        assert!(
            r.left() >= label.left() - 0.5 && r.right() <= right + 0.5,
            "{case}: {p} {r:?} is outside the card"
        );
        for (q, s) in &parts[i + 1..] {
            assert!(!r.intersects(*s), "{case}: {p} {r:?} is over {q} {s:?}");
        }
    }
}

fn click(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(2);
}

/// The watch's `live` for its test `f`, `t` s in on 20 m at the standard
/// speeds.
fn live_run(f: &str, t: f64) {
    let extras: BTreeMap<String, String> = [
        ("event", "live"),
        ("st", "run"),
        ("f", f),
        ("m", "20"),
        ("p", "0"),
        ("gps", "false"),
        ("t", &format!("{t:.2}")),
        ("bpm", "170"),
        ("gs", ""),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    platform::from_watch(&extras);
}

fn phase() -> Phase {
    let store = platform::store().unwrap();
    platform::test_snapshot(&store.watch_state(), &store.test_settings()).phase
}

#[test]
fn levels_on_the_test_ring_step_down_to_my_best_and_back() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    // My best: the highest level reached on 20 m at the standard speeds,
    // the demo's test.
    let best = store
        .results()
        .iter()
        .filter(|r| (r.entry.m, r.entry.p) == (20, Prog::STANDARD))
        .map(|r| r.entry.l)
        .max()
        .unwrap();
    let all_best = store.results().iter().map(|r| r.entry.l).max().unwrap();
    assert!(best > 1 && best < 21, "{best}");
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = format!("{width} wide, text at {scale}");
        platform::dispatch(Input::SetRing(RingLevels::default()));
        platform::take_sent();
        let mut h = harness(width, Page::Technical);
        let mine = |n: u32| format!("Test ring to my best (level {n})");
        // 10 at first.
        assert_eq!(shown(&h), "10");
        row_fits(&h, &case);
        // Down to 1, and no lower.
        for _ in 0..9 {
            click(&mut h, "Fewer levels");
        }
        assert_eq!(shown(&h), "1");
        assert_eq!(store.test_settings().ring, RingLevels::Levels(1));
        assert!(
            h.get_by_label("Fewer levels")
                .accesskit_node()
                .is_disabled()
        );
        // Rounder test buttons: on at first, off and on again, saved
        // at once.
        assert!(store.test_settings().round);
        click(&mut h, "Rounder test buttons");
        assert!(!store.test_settings().round, "{case}");
        click(&mut h, "Rounder test buttons");
        assert!(store.test_settings().round, "{case}");
        // My best: its switch, with the level; the box goes.
        click(&mut h, &mine(best));
        assert_eq!(store.test_settings().ring, RingLevels::Best);
        assert!(h.query_all_by_label(BOX).next().is_none());
        // The phone's alone: nothing went to the watch.
        let sent: Vec<String> = platform::take_sent()
            .into_iter()
            .filter(|l| l.contains("beeptest-set"))
            .collect();
        assert!(sent.is_empty(), "{case}: {sent:?}");
        // Read back by a new App.
        drop(h);
        let mut h = harness(width, Page::Technical);
        h.get_by_label(&mine(best));
        assert!(h.query_all_by_label(BOX).next().is_none());
        // On other speeds, the best on them (8.5, 9.5: the demo has two);
        // with none on them (8, 8.5), the best on any test.
        let on = |p: Prog| {
            store
                .results()
                .iter()
                .filter(|r| (r.entry.m, r.entry.p) == (20, p))
                .map(|r| r.entry.l)
                .max()
        };
        for (p, want) in [
            (Prog::Preset(2), on(Prog::Preset(2)).unwrap()),
            (Prog::Preset(1), all_best),
            (Prog::STANDARD, best),
        ] {
            assert_eq!(on(Prog::Preset(1)), None);
            platform::dispatch(Input::SetTest {
                m: None,
                p: Some(p),
                gps: None,
                beep: None,
            });
            h.run_steps(3);
            h.get_by_label(&mine(want));
        }
        // Off: a number again (10, this App not having seen another), up a
        // step at a time to 21 and no higher.
        click(&mut h, &mine(best));
        assert_eq!(store.test_settings().ring, RingLevels::Levels(10));
        for _ in 0..25 {
            if h.get_by_label("More levels").accesskit_node().is_disabled() {
                break;
            }
            click(&mut h, "More levels");
        }
        assert_eq!(shown(&h), "21");
        assert_eq!(store.test_settings().ring, RingLevels::Levels(21));
        row_fits(&h, &case);
        // Typed: taken; past 21, brought down to it.
        type_into(&mut h, "7");
        assert_eq!(store.test_settings().ring, RingLevels::Levels(7));
        assert_eq!(shown(&h), "7");
        type_into(&mut h, "40");
        assert_eq!(store.test_settings().ring, RingLevels::Levels(21));
    }

    // The Test page's ring says how many levels it shows: My best's, and
    // more once the test passes them.
    unsafe { std::env::set_var("BEEP_FONT_SCALE", "1.5") };
    platform::dispatch(Input::SetRing(RingLevels::Best));
    let mut h = harness(320.0, Page::Test);
    let p = Prog::STANDARD;
    let mid =
        |level: u32| tables::level_start(20, level, p) + 0.5 * tables::shuttle_time(20, level, p);
    live_run(&format!("beeptest.{}.csv", 1_900_000_000), mid(2));
    h.run_steps(3);
    assert_eq!(phase(), Phase::Running);
    h.get_by_label_contains(&format!("Level 2 of {best}, shuttle 1/"));
    let past = best + 1;
    live_run(&format!("beeptest.{}.csv", 1_900_000_000), mid(past));
    h.run_steps(3);
    h.get_by_label_contains(&format!("Level {past} of {past}, shuttle 1/"));
    platform::dispatch(Input::Test(run::Input::Stop { cancel: true }));
    h.run_steps(3);
    assert_eq!(phase(), Phase::Ready);
}
