//! The Test page clicked through headlessly (`egui_kittest`, no pixels), on
//! the demo data, with the watch's side played by its events
//! (`platform::from_watch`) and what the phone sends read back
//! (`platform::take_sent`): the page tells the watch it's showing and when
//! it goes; Start is the ring, and a double tap starts one test; the
//! countdown's Cancel; a test on the watch is followed, with its heart rate
//! and the level's speed, kept on screen and drawn every frame; Stop & save
//! (a double tap doesn't open what's next), and Cancel, which asks first; a
//! watch app too old for the live link says so with the update button, and
//! the phone runs the test alone and keeps its result, which opens from
//! "See the result" and is marked as run on the phone; Back mid-test shows
//! it running on Results, with the way back to it. A file of its own:
//! the process has one store and one engine (`platform::open`).

use beep_android::run::{self, Phase};
use beep_android::sync::Input;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui, watch_app};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;
use std::time::Duration;

fn extras(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The watch's `live` for its test `f`, `t` s in, with a heart rate.
fn live_run(f: &str, t: f64, bpm: u32) {
    platform::from_watch(&extras(&[
        ("event", "live"),
        ("st", "run"),
        ("f", f),
        ("m", "20"),
        ("p", "0"),
        ("gps", "false"),
        ("t", &format!("{t:.2}")),
        ("bpm", &bpm.to_string()),
        ("gs", ""),
    ]));
}

/// The watch's `live` with no test (`end` for the one that just ended).
fn live_idle(f: &str, end: &str) {
    platform::from_watch(&extras(&[
        ("event", "live"),
        ("st", "idle"),
        ("f", f),
        ("end", end),
    ]));
}

/// The watch says `state`: `v`, with the live link or not.
fn watch_says(v: &str, live: bool) {
    let store = platform::store().unwrap();
    let hist = store.watch_history().hist.to_string();
    let mut e = extras(&[
        ("event", "state"),
        ("v", v),
        ("m", "20"),
        ("gps", "false"),
        ("p", "0"),
        ("run", ""),
        ("hist", &hist),
        ("del", ""),
    ]);
    if live {
        e.insert("live".into(), "1".into());
    }
    platform::from_watch(&e);
}

/// The lines sent since the last look that contain `what`.
fn sent(what: &str) -> Vec<String> {
    platform::take_sent()
        .into_iter()
        .filter(|l| l.contains(what))
        .collect()
}

fn phase() -> Phase {
    let store = platform::store().unwrap();
    platform::test_snapshot(&store.watch_state(), &store.test_settings()).phase
}

/// Two taps at `at`, a frame or two apart, as a quick double tap.
fn double_tap(harness: &mut Harness<'_, App>, at: egui::Pos2) {
    for _ in 0..2 {
        harness.hover_at(at);
        harness.drag_at(at);
        harness.drop_at(at);
    }
    harness.step();
}

/// A little over how long a state shows before its buttons take a tap.
fn run_settle() -> f64 {
    ui::TEST_SETTLE_S + 0.1
}

/// Frames for `s` seconds of the page's time (30 a second).
fn wait(harness: &mut Harness<'_, App>, s: f64) {
    harness.run_steps((s * 30.0).ceil() as usize);
}

#[test]
fn the_test_page_in_step_with_the_watch_and_alone() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let mut harness = Harness::builder()
        .with_size([411.0, 1000.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);
    assert!(
        store.watch_state().live,
        "the demo's watch has the live link"
    );

    // The app opens on it, and tells the watch it's showing.
    assert_eq!(harness.state().page(), &Page::Test);
    assert_eq!(
        sent("beeptest-live"),
        ["\x10GB({\"t\":\"beeptest-live\",\"on\":true})\n"]
    );
    // Ready: the ring is Start; the test that will run, and the watch,
    // not heard yet.
    assert_eq!(phase(), Phase::Ready);
    harness.get_by_label("Start");
    harness.get_by_label("20 m · 8.0, 9.0, 9.5... kmh");
    harness.get_by_label_contains("The watch isn't connected");
    // The watch answers: in step.
    live_idle("", "");
    wait(&mut harness, 0.2);
    harness.get_by_label_contains("In step with the watch: a test started here");
    // Change goes to Settings; leaving says so to the watch, coming back
    // says it again.
    harness.get_by_label("Change").click();
    wait(&mut harness, 0.2);
    assert_eq!(harness.state().page(), &Page::Settings);
    assert_eq!(
        sent("beeptest-live"),
        ["\x10GB({\"t\":\"beeptest-live\",\"on\":false})\n"]
    );
    harness.state_mut().open(Page::Test);
    wait(&mut harness, 0.5);
    assert_eq!(sent("beeptest-live").len(), 1);

    // A double tap on Start: one test, one beeptest-start.
    let ring = harness.get_by_label("Start").rect().center();
    double_tap(&mut harness, ring);
    wait(&mut harness, 0.1);
    assert_eq!(phase(), Phase::Countdown);
    assert_eq!(
        sent("beeptest-start"),
        ["\x10GB({\"t\":\"beeptest-start\",\"m\":20,\"p\":0,\"gps\":false,\"cd\":3})\n"]
    );
    assert!(platform::test_active() && platform::screen_kept_on());
    // The watch's answer: its countdown, in step.
    let f = format!("beeptest.{}.csv", health::now_s());
    live_run(&f, -2.9, 0);
    wait(&mut harness, 0.1);
    harness.get_by_label_contains("Get ready: ");
    harness.get_by_label("In step with the watch");
    // Cancel, at once in the countdown (a state's buttons take taps once
    // it has shown a moment).
    wait(&mut harness, run_settle());
    harness.get_by_label("Cancel").click();
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Ready);
    assert_eq!(
        sent("beeptest-stop"),
        ["\x10GB({\"t\":\"beeptest-stop\",\"cancel\":true})\n"]
    );
    assert!(!platform::screen_kept_on());
    live_idle(&f, "cancelled");

    // A test started on the watch shows here: level 2, its third shuttle
    // of 8, the heart rate and the level's speed, drawn every frame with
    // the screen kept on.
    let f = format!("beeptest.{}.csv", health::now_s() + 1);
    live_run(&f, 83.07, 151);
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Running);
    harness.get_by_label_contains("Level 2 of 10, shuttle 3/8, ");
    // (What the ring says to TalkBack. It has nothing written in it: the
    // level, the shuttle and the seconds are in the box under it.)
    // The level and the shuttle are one reading, "2.3", with the level's
    // shuttles after it; the distance and time beside it at the box's top
    // right; under them the level's speed and the next level's; then the
    // heart rate and the test's average heart rate (Chris, 17 Dec).
    let level = harness.get_by_label("Level").rect();
    harness.get_by_label("2.3/8");
    assert!(harness.query_by_label("Shuttle").is_none());
    harness.get_by_label_contains(" s to the beep");
    let dist = harness.get_by_label("Distance · Time").rect();
    assert!(
        dist.left() > level.right() && dist.top() == level.top(),
        "{dist:?} right of {level:?}"
    );
    let speed = harness.get_by_label("Speed").rect();
    let next = harness.get_by_label("Next").rect();
    assert!(
        next.left() > speed.right() && next.top() == speed.top(),
        "{next:?} right of {speed:?}"
    );
    assert!(level.bottom() < speed.top(), "{level:?} over {speed:?}");
    let rate = harness.get_by_label("Heart rate").rect();
    let avg = harness.get_by_label("Avg bpm").rect();
    assert!(
        avg.left() > rate.right() && avg.top() == rate.top(),
        "{avg:?} right of {rate:?}"
    );
    assert!(speed.bottom() < rate.top(), "{speed:?} over {rate:?}");
    harness.get_by_label("♥ 151 bpm");
    harness.get_by_label("9.0 kmh");
    harness.get_by_label("9.5 kmh");
    // Cancel and Stop & save stay at the foot of the screen, side by side,
    // however long the page is over them.
    let screen = harness.ctx.content_rect();
    let cancel = harness.get_by_label("Cancel").rect();
    let stop = harness.get_by_label("Stop & save").rect();
    assert!(screen.contains_rect(cancel) && screen.contains_rect(stop));
    assert!(cancel.right() < stop.left() && cancel.top() == stop.top());
    assert!(
        screen.bottom() - stop.bottom() < 40.0,
        "{stop:?} in {screen:?}"
    );
    assert!(platform::screen_kept_on());
    harness.step();
    assert!(harness.ctx.has_requested_repaint(), "every frame");
    // Cancel asks first: Keep going keeps it.
    wait(&mut harness, run_settle());
    harness.get_by_label("Cancel").click();
    wait(&mut harness, 0.2);
    harness.get_by_label("Cancel this test?");
    harness.get_by_label("Keep going").click();
    wait(&mut harness, 0.2);
    assert!(harness.query_by_label("Cancel this test?").is_none());
    assert_eq!(phase(), Phase::Running);
    assert!(sent("beeptest-stop").is_empty());
    // A double tap on Stop & save: stopped and saved, and the second tap
    // doesn't go on to the next thing (the result, or a new test).
    let stop = harness.get_by_label("Stop & save").rect().center();
    double_tap(&mut harness, stop);
    wait(&mut harness, 0.1);
    assert_eq!(phase(), Phase::Done);
    assert_eq!(harness.state().page(), &Page::Test);
    assert_eq!(
        sent("beeptest-stop"),
        ["\x10GB({\"t\":\"beeptest-stop\"})\n"]
    );
    assert!(!platform::screen_kept_on());
    // Saved by the watch: its result isn't here yet.
    harness.get_by_label_contains("the result and its heart rate come over with the next sync");
    assert!(
        harness
            .get_by_label("See the result")
            .accesskit_node()
            .is_disabled()
    );
    wait(&mut harness, run_settle());
    harness.get_by_label("New test").click();
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Ready);

    // Another of the watch's, cancelled from here after asking.
    let f = format!("beeptest.{}.csv", health::now_s() + 2);
    live_run(&f, 20.0, 120);
    wait(&mut harness, run_settle());
    harness.get_by_label("Cancel").click();
    wait(&mut harness, 0.2);
    harness.get_by_label("Cancel the test").click();
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Ready);
    assert_eq!(
        sent("beeptest-stop"),
        ["\x10GB({\"t\":\"beeptest-stop\",\"cancel\":true})\n"]
    );

    // A watch app from before the live link: it needs updating, with the
    // button, and the phone runs the test alone.
    watch_says("0.0.6", false);
    wait(&mut harness, 0.2);
    harness.get_by_label_contains("too old to run tests with the phone");
    harness.get_by_label("Update the watch app");
    assert_ne!(watch_app::carried().unwrap().version, "0.0.6");
    harness.get_by_label("Start").click();
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Countdown);
    let live_link: Vec<String> = platform::take_sent()
        .into_iter()
        .filter(|l| ["-live", "-start", "-stop"].iter().any(|t| l.contains(t)))
        .collect();
    assert!(
        live_link.is_empty(),
        "nothing for that watch: {live_link:?}"
    );
    // Past the countdown (the test keeps the phone's own clock).
    std::thread::sleep(Duration::from_secs_f64(run::COUNTDOWN_S + 0.3));
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Running);
    wait(&mut harness, run_settle());
    harness.get_by_label("♥ -- bpm");
    harness.get_by_label_contains("Level 1 of 10, shuttle 1/7, ");
    harness.get_by_label("Stop & save").click();
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Done);
    harness.get_by_label("Run on the phone alone, and saved here, with no heart rate.");
    // Its result, at once, marked as the phone's.
    wait(&mut harness, run_settle());
    harness.get_by_label("See the result").click();
    wait(&mut harness, 0.2);
    let Page::Result(f) = harness.state().page().clone() else {
        panic!("not a result: {:?}", harness.state().page());
    };
    assert!(f.starts_with("beepphone."), "{f}");
    harness.get_by_label("none: run on the phone");
    harness.get_by_label_contains("Run on the phone alone, so there's no heart rate");
    harness.key_press(egui::Key::BrowserBack);
    wait(&mut harness, 0.2);
    assert_eq!(harness.state().page(), &Page::Results);
    harness.get_by_label_contains("Run on the phone, no heart rate");
    // Back to the page: the result still shows until New test.
    harness.state_mut().open(Page::Test);
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Done);
    platform::dispatch(Input::Test(run::Input::New));
    wait(&mut harness, 0.2);
    harness.get_by_label("Start");

    // To Results in the middle of a test on the phone: it says it's running
    // here, and its link goes back to it.
    wait(&mut harness, run_settle());
    harness.get_by_label("Start").click();
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Countdown);
    harness.state_mut().open(Page::Results);
    wait(&mut harness, 0.2);
    assert_eq!(harness.state().page(), &Page::Results);
    harness.get_by_label("A test is running on this phone");
    harness.get_by_label("It goes on until you stop it on the Test page.");
    assert!(
        harness
            .query_by_label("A test is running on the watch")
            .is_none()
    );
    harness.get_by_label("Follow it on the Test page").click();
    wait(&mut harness, 0.2);
    assert_eq!(harness.state().page(), &Page::Test);
    assert!(matches!(phase(), Phase::Countdown | Phase::Running));
    wait(&mut harness, run_settle());
    harness.get_by_label("Cancel").click();
    wait(&mut harness, 0.2);
    if harness.query_by_label("Cancel the test").is_some() {
        harness.get_by_label("Cancel the test").click();
        wait(&mut harness, 0.2);
    }
    assert_eq!(phase(), Phase::Ready);
    harness.state_mut().open(Page::Results);
    wait(&mut harness, 0.2);
    assert!(
        harness
            .query_by_label("A test is running on this phone")
            .is_none()
    );
}
