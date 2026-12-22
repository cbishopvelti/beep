//! Auto stop, the watch's turn detection (`egui_kittest`, no pixels, the
//! demo data): Settings' stepper (2 late at first, Off to 5, each step
//! sent to the watch and pending until it says it; a watch app without it
//! is told to update), the Test page's line while the watch's test runs
//! (late for a beep in red, turning in time, nothing while the watch
//! can't tell), and a result it stopped saying so. A file of its own: the
//! process has one store.

use beep_android::link::{self, Hist};
use beep_android::store::{Entry, WatchState};
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

fn harness(page: Page) -> Harness<'static, App> {
    let store = platform::store().unwrap();
    let mut harness = Harness::builder()
        .with_size([411.0, 1800.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    harness.run_steps(3);
    harness.state_mut().open(page);
    harness.run_steps(5);
    harness
}

/// Taps `name`, and waits past Settings' hold on a stepper's taps.
fn click(harness: &mut Harness<'_, App>, name: &str) {
    harness.get_by_label(name).click();
    harness.run_steps(25);
}

/// The watch's `live` for its test `f`, `t` s in, with `miss` and `late`.
fn live_run(f: &str, t: f64, miss: &str, late: &str) {
    let extras: BTreeMap<String, String> = [
        ("event", "live"),
        ("st", "run"),
        ("f", f),
        ("m", "20"),
        ("p", "0"),
        ("gps", "false"),
        ("t", &format!("{t:.2}")),
        ("bpm", "160"),
        ("gs", ""),
        ("miss", miss),
        ("late", late),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    platform::from_watch(&extras);
}

fn sets() -> Vec<String> {
    platform::take_sent()
        .into_iter()
        .filter(|l| l.contains("beeptest-set"))
        // (The demo's watch says `sn`, so each is named: without it.)
        .map(|l| link::untagged(&l))
        .collect()
}

#[test]
fn auto_stop_in_settings_on_the_test_page_and_on_a_result() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    assert_eq!(
        store.watch_state().miss,
        Some(link::DEFAULT_MISS),
        "the demo's watch has it"
    );

    // Settings: 2 late at first; down to Off, then no lower.
    let mut h = harness(Page::Settings);
    h.get_by_label("Auto stop");
    h.get_by_label("2 late");
    platform::take_sent();
    click(&mut h, "Stop sooner");
    h.get_by_label("1 late");
    assert_eq!(sets(), [link::miss_line(1)]);
    click(&mut h, "Stop sooner");
    h.get_by_label("Off");
    h.get_by_label_contains("a test runs until you stop it");
    assert_eq!(store.test_settings().miss, 0);
    assert!(
        store.test_settings_pending().1.miss,
        "until the watch says it"
    );
    assert!(h.get_by_label("Stop sooner").accesskit_node().is_disabled());
    assert_eq!(sets(), [link::miss_line(0)]);
    // Up to 5, and no higher.
    for _ in 0..8 {
        if h.get_by_label("Stop later").accesskit_node().is_disabled() {
            break;
        }
        click(&mut h, "Stop later");
    }
    h.get_by_label("5 late");
    assert_eq!(store.test_settings().miss, 5);
    h.get_by_label_contains("5 late in a row stops the test");
    // Read back by a new App.
    drop(h);
    let h = harness(Page::Settings);
    h.get_by_label("5 late");
    drop(h);

    // A watch app without turn detection: told to update it.
    store
        .save_watch_state(&WatchState {
            version: Some("0.0.14".into()),
            miss: None,
            ..store.watch_state()
        })
        .unwrap();
    let mut h = harness(Page::Settings);
    h.get_by_label_contains("The watch needs Beep Test 0.0.15 for it");
    platform::take_sent();
    click(&mut h, "Stop sooner");
    assert!(sets().is_empty(), "nothing to a watch without it");
    assert_eq!(store.test_settings().miss, 4);
    drop(h);
    store
        .save_watch_state(&WatchState {
            miss: Some(4),
            ..store.watch_state()
        })
        .unwrap();

    // The Test page, following the watch's test.
    let mut h = harness(Page::Test);
    let f = format!("beeptest.{}.csv", 1_900_000_000);
    live_run(&f, 100.0, "2", "");
    h.run_steps(3);
    assert!(h.query_by_label_contains("Late for the beep").is_none());
    assert!(
        h.query_by_label_contains("Turning in time").is_none(),
        "can't tell yet"
    );
    live_run(&f, 101.0, "2", "0");
    h.run_steps(3);
    h.get_by_label("Turning in time · stops after 2 late");
    live_run(&f, 102.0, "2", "1");
    h.run_steps(3);
    h.get_by_label("Late for the beep: 1 of 2");
    live_run(&f, 103.0, "", "");
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("Late for the beep").is_none(),
        "off"
    );
    platform::dispatch(beep_android::sync::Input::Test(
        beep_android::run::Input::Stop { cancel: true },
    ));
    h.run_steps(3);
    drop(h);

    // A result it stopped: its page says so. (The watch's history, as
    // the sync takes it.)
    let a = Entry {
        f: "beeptest.1900001000.csv".into(),
        t: 1_900_001_000_000,
        m: 20,
        p: Prog::STANDARD,
        l: 4,
        s: 2,
        d: 500,
        dur: 300,
        max: 170,
        avg: 150,
        late: Some(2),
        tm: 0,
    };
    let mut kept = store.watch_history().listed.clone();
    kept.push(a.f.clone());
    let mut entries: Vec<Entry> = store
        .results()
        .iter()
        .filter(|r| kept.contains(&r.entry.f))
        .map(|r| r.entry.clone())
        .collect();
    entries.push(a.clone());
    store.merge_history(&entries, Hist::default()).unwrap();
    assert_eq!(
        store
            .results()
            .iter()
            .find(|r| r.entry.f == a.f)
            .unwrap()
            .entry
            .late,
        Some(2),
        "kept through results.json"
    );
    let h = harness(Page::Result(a.f.clone()));
    h.get_by_label("by Auto stop, 2 beeps late");
}
