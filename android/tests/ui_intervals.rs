//! Interval training (`egui_kittest`, no pixels, the demo data): it's the
//! last of Settings' modes, at the top, in place of a beep test's settings,
//! its steppers go to the watch as one `beeptest-set`, and another mode is
//! back to a beep test. The Test page shows a session's parts, its heart rate targets and
//! what to do out of them; a result has a row a part and no score to edit;
//! Results keeps it out of the bests and off the chart by level, but on it by
//! heart rate. A file of its own:
//! the process has one store.

use beep_android::link::{Live, LiveRun, WatchEvent};
use beep_android::store::WatchState;
use beep_android::sync::Input;
use beep_android::tables::{Intervals, Prog};
use beep_android::ui::progress::Range;
use beep_android::ui::{App, Page};
use beep_android::{beeplog, health, heart, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// Frames past Settings' hold on a stepper's taps (0.7 s at 30 a second).
const HOLD: usize = 25;

fn click(h: &mut Harness<'_, App>, name: &str) {
    h.get_by_label(name).click();
    h.run_steps(HOLD);
}

fn has(h: &Harness<'_, App>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn interval_training_is_set_run_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let now = health::now_s();
    ui::demo::fill(dir.path(), now, false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let max = heart::Heart {
        max: Some(200),
        ..Default::default()
    };
    heart::save(&store, max).unwrap();
    let police = Input::SetTest {
        m: Some(15),
        p: Some(Prog::POLICE),
        gps: None,
        beep: None,
    };
    platform::dispatch(police);
    // A watch app from before it.
    let old = WatchState {
        version: Some("0.0.36".into()),
        iv: false,
        ..store.watch_state()
    };
    store.save_watch_state(&old).unwrap();
    let mut h = Harness::builder()
        .with_size([411.0, 2400.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);
    h.state_mut().open(Page::Settings);
    h.run_steps(5);
    let p = || store.test_settings().p;
    let set = |sets, work, rest, warm| {
        let iv = Intervals::new(sets, work, rest).unwrap();
        Prog::Intervals(iv.with_warm(warm).unwrap())
    };

    // On: 4 x 4 minutes at first, in place of what a beep test is made of.
    assert!(has(&h, "Alternating levels") && !has(&h, "Spoken prompts"));
    let y = |h: &Harness<'_, App>, name: &str| h.get_by_label(name).rect().top();
    assert!(y(&h, "Mode") < y(&h, "Distance"));
    click(&mut h, "Intervals");
    assert_eq!(p(), set(4, 240, 180, 600));
    for gone in ["Distance", "Alternating levels", "Treadmill", "Auto stop"] {
        assert!(h.query_by_label(gone).is_none(), "{gone}");
    }
    h.get_by_label_contains("38 min planned. Then it goes on to another each time");
    h.get_by_label_contains("Hard: 180 to 190 bpm, 90 to 95% of your maximum (200)");
    h.get_by_label_contains("Interval training needs Beep Test 0.0.37 on the watch");
    // The watch updated: it goes there, quick taps as one.
    store
        .save_watch_state(&WatchState {
            version: Some("0.0.37".into()),
            iv: true,
            ..old
        })
        .unwrap();
    platform::take_sent();
    for _ in 0..8 {
        h.get_by_label("Longer hard part").click();
        h.run_steps(2);
    }
    h.get_by_label("Shorter recovery").click();
    h.run_steps(2);
    h.get_by_label("Shorter warm-up").click();
    h.run_steps(2);
    h.get_by_label("More intervals").click();
    h.run_steps(HOLD);
    assert_eq!(p(), set(5, 480, 150, 540));
    let sent: Vec<String> = platform::take_sent()
        .into_iter()
        .filter(|l| l.contains("beeptest-set"))
        .collect();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("\"i5x480x150x540\""), "{sent:?}");
    assert!(!has(&h, "needs Beep Test"));
    // The prompts are the phone's alone.
    click(&mut h, "Spoken prompts");
    assert!(!store.test_settings().say.coach);
    click(&mut h, "Spoken prompts");
    assert!(store.test_settings().say.coach);
    // Another mode is a beep test again, and back to it as it was.
    click(&mut h, "UK police (15 m)");
    assert_eq!(p(), Prog::POLICE);
    click(&mut h, "Intervals");
    assert_eq!(p(), set(5, 480, 150, 540));

    // The Test page, ready, and then the watch's, in its second hard part.
    h.state_mut().open(Page::Test);
    h.run_steps(5);
    h.get_by_label("Intervals · 5 × 8:00 hard, 2:30 recovery, 9:00 warm-up");
    let run = |t: f64, bpm| {
        let run = LiveRun {
            f: format!("beeptest.{}.csv", now - 800),
            m: 20,
            p: set(4, 240, 180, 600),
            gps: false,
            t,
            bpm,
            gs: None,
            sh: None,
            ps: None,
            miss: None,
            late: None,
            tm: 0,
            mt: false,
            mw: false,
        };
        platform::dispatch(Input::Watch(WatchEvent::Live(Live::Run(run))));
    };
    run(300.0, 120);
    h.run_steps(5);
    for there in [
        "Now · Warm-up",
        "Next · Hard",
        "♥ about 140 bpm",
        "Warm-up, 5:0",
    ] {
        assert!(has(&h, there), "{there}");
    }
    assert!(!has(&h, "Go faster"));
    run(1160.0, 150);
    for i in 1..8 {
        run(1160.0 + f64::from(i), 150);
        h.run_steps(2);
    }
    for there in [
        "Interval",
        "/4",
        "Now · Hard",
        "Next · Recover",
        "♥ 180 to 190 bpm",
    ] {
        assert!(has(&h, there), "{there}");
    }
    h.get_by_label("♥ about 140 bpm");
    h.get_by_label("Go faster: under 180 bpm");
    h.get_by_label_contains("Interval 2 of 4, hard, ");
    h.get_by_label("Pause");
    platform::dispatch(Input::Test(beep_android::run::Input::Stop { cancel: true }));
    h.run_steps(5);

    // Its result: a row a part, no distance, and no score to edit.
    let start = now - 4000;
    let (log, mut e) = ui::demo::interval_log(start, set(4, 240, 180, 600), 200, 2600.0).unwrap();
    e.f = beep_android::run::phone_log_name(start * 1000);
    store.add_phone_result(&e, &log).unwrap();
    h.state_mut().open(Page::Result(e.f.clone()));
    h.run_steps(5);
    h.get_by_label("5 intervals");
    h.get_by_label("4 × 4:00 hard, 3:00 recovery, 10:00 warm-up");
    h.get_by_label("Intervals");
    assert!(h.query_by_label("Edit").is_none() && h.query_by_label("Distance").is_none());

    // Results: a type of its own, neither on the chart nor a best.
    h.state_mut().open(Page::Results);
    h.run_steps(5);
    h.get_by_label_contains("Result 5 intervals (4 × 4:00 hard, 3:00 recovery, 10:00 warm-up)");
    assert!(has(&h, "Open the progress chart"));
    h.get_by_label("Intervals").click();
    h.run_steps(5);
    assert!(!has(&h, "Open the progress chart"));

    // With another, on the chart by heart rate alone: all of it, its hard
    // parts or its highest.
    let (log2, mut e2) =
        ui::demo::interval_log(start - 86_400, set(4, 240, 180, 600), 200, 2600.0).unwrap();
    e2.f = beep_android::run::phone_log_name((start - 86_400) * 1000);
    store.add_phone_result(&e2, &log2).unwrap();
    h.state_mut().open(Page::Results);
    h.run_steps(5);
    h.get_by_label("Interval training has no level. Pick another view.");
    assert!(!has(&h, "Open the progress chart"));
    h.get_by_label("♥ Average").click();
    h.run_steps(5);
    h.get_by_label("Open the progress chart").click();
    h.run_steps(5);
    assert_eq!(h.state().page(), &Page::Progress);
    h.get_by_label("2 results");
    h.get_by_label("bpm");
    h.get_by_label("♥ Hard part").click();
    h.run_steps(5);
    h.get_by_label("2 results");
    h.state_mut().show_progress(Range::All, true);
    h.run_steps(5);
    let hard = beeplog::hard_average(&store.log(&e.f).unwrap()).unwrap();
    assert!(e.avg < hard && hard < e.max, "{} {hard} {}", e.avg, e.max);
    h.get_by_label(&format!("Hard parts: ♥ {hard} bpm on average"));
    // Beep tests are beside them by heart rate.
    let beep_tests = store
        .results()
        .iter()
        .filter(|r| r.entry.avg > 0 && r.entry.p.intervals().is_none())
        .count();
    assert!(beep_tests > 0);
    h.get_by_label("All").click();
    h.run_steps(5);
    h.get_by_label(&format!("{} results", beep_tests + 2));
    h.get_by_label("Levels").click();
    h.run_steps(5);
    h.get_by_label(&format!("{} results", store.results().len()));
    h.get_by_label("levels completed");
    h.get_by_label("Time").click();
    h.run_steps(5);
    h.get_by_label("minutes");
    h.get_by_label("Level").click();
    h.run_steps(5);
    h.get_by_label(&format!("{} results", store.results().len() - 2));

    assert!(!store.bests().values().any(|f| *f == e.f));
}
