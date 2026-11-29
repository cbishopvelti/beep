//! Settings' "Levels on the test ring" (`egui_kittest`, no pixels, the demo
//! data) on a 320 dp phone with text at 1.5 and on 411 dp: 10 at first; its
//! "−" steps down to 1 and then to My best, which says the level it gives
//! (the highest reached on the test set, 20 m at the standard speeds) and
//! goes no lower; "+" steps back up, to 21 and no higher. Each step is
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

const ROW: &str = "Levels on the test ring";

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

/// The row's buttons and `value`: clear of the label and each other, and
/// inside the card (whose width the Beep on the phone switch takes).
fn row_fits(harness: &Harness<'_, App>, value: &str, case: &str) {
    let label = harness.get_by_label(ROW).rect();
    let right = harness.get_by_label("Beep on the phone").rect().right();
    let parts: Vec<_> = ["Fewer levels", value, "More levels"]
        .iter()
        .map(|p| (*p, harness.get_by_label(p).rect()))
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
        let mut h = harness(width, Page::Settings);
        // 10 at first.
        h.get_by_label("10");
        row_fits(&h, "10", &case);
        // Down to 1, then My best, with its number; no lower.
        for _ in 0..9 {
            click(&mut h, "Fewer levels");
        }
        h.get_by_label("1");
        assert_eq!(store.test_settings().ring, RingLevels::Levels(1));
        click(&mut h, "Fewer levels");
        let mine = format!("My best ({best})");
        h.get_by_label(&mine);
        row_fits(&h, &mine, &case);
        assert_eq!(store.test_settings().ring, RingLevels::Best);
        assert!(
            h.get_by_label("Fewer levels")
                .accesskit_node()
                .is_disabled()
        );
        // The phone's alone: nothing went to the watch.
        let sent: Vec<String> = platform::take_sent()
            .into_iter()
            .filter(|l| l.contains("beeptest-set"))
            .collect();
        assert!(sent.is_empty(), "{case}: {sent:?}");
        // Read back by a new App.
        drop(h);
        let mut h = harness(width, Page::Settings);
        h.get_by_label(&mine);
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
            h.get_by_label(&format!("My best ({want})"));
        }
        // Back up, a step at a time, to 21 and no higher.
        click(&mut h, "More levels");
        h.get_by_label("1");
        assert_eq!(store.test_settings().ring, RingLevels::Levels(1));
        for _ in 0..25 {
            if h.get_by_label("More levels").accesskit_node().is_disabled() {
                break;
            }
            click(&mut h, "More levels");
        }
        h.get_by_label("21");
        assert_eq!(store.test_settings().ring, RingLevels::Levels(21));
        row_fits(&h, "21", &case);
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
