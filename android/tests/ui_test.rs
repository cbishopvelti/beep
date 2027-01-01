//! The Test page clicked through headlessly (`egui_kittest`, no pixels), on
//! the demo data, with the watch's side played by its events
//! (`platform::from_watch`) and what the phone sends read back
//! (`platform::take_sent`): the page tells the watch it's showing and when
//! it goes; Start is the ring, and a double tap starts one test; the
//! countdown's Cancel; a test on the watch is followed, with its heart rate
//! and the level's speed, kept on screen and drawn every frame; its one
//! button is Pause, and then Resume (from where it was paused), Rejoin
//! (where it'd be by now), Finish (a double tap doesn't open what's next)
//! and Delete, which is held; a
//! watch app too old for the live link says so with the update button, and
//! the phone runs the test alone and keeps its result, which opens from
//! "See the result" and is marked as run on the phone; leaving a finished
//! test's page brings a new one; Back mid-test shows
//! it running on Results, with the way back to it. A file of its own:
//! the process has one store and one engine (`platform::open`).

use beep_android::run::{self, Phase};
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
    live_paused(f, t, bpm, "");
}

/// The same, `ps` what it says of its pauses.
fn live_paused(f: &str, t: f64, bpm: u32, ps: &str) {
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
        ("ps", ps),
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
        e.insert("pause".into(), "1".into());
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

/// A finger held down on `label` for `s` seconds, as a
/// touch screen says it: egui lets go of what a finger is on after 0.8 s.
fn hold(harness: &mut Harness<'_, App>, label: &str, s: f64) {
    let at = harness.get_by_label(label).rect().center();
    let touch = |phase| egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos: at,
        force: None,
    };
    harness.event(touch(egui::TouchPhase::Start));
    harness.hover_at(at);
    harness.drag_at(at);
    wait(harness, s);
    harness.event(touch(egui::TouchPhase::End));
    harness.drop_at(at);
    harness.event(egui::Event::PointerGone);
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

    // So does the Settings button in the corner at the top right, and back
    // comes here.
    wait(&mut harness, run_settle());
    let settings = harness.get_by_label("Settings").rect();
    let tap = |harness: &mut Harness<'_, App>, at: egui::Pos2| {
        harness.drag_at(at);
        harness.drop_at(at);
        wait(harness, 0.2);
    };
    tap(&mut harness, settings.right_top() + egui::vec2(-14.0, 14.0));
    assert_eq!(harness.state().page(), &Page::Settings);
    assert_eq!(phase(), Phase::Ready);
    harness.state_mut().open(Page::Test);
    wait(&mut harness, 0.5);
    assert_eq!(sent("beeptest-live").len(), 2);
    // The part of the rings in its rectangle is still Start.
    let start = harness.get_by_label("Start").rect();
    let on_ring = start.center() + 0.3 * start.width() * egui::vec2(1.0, -1.0);
    assert!(settings.contains(on_ring));
    tap(&mut harness, on_ring);
    assert_eq!(harness.state().page(), &Page::Test);
    assert_eq!(phase(), Phase::Countdown);
    assert_eq!(sent("beeptest-start").len(), 1);
    wait(&mut harness, run_settle());
    harness.get_by_label("Cancel").click();
    wait(&mut harness, 0.5);
    assert_eq!(phase(), Phase::Ready);
    assert_eq!(sent("beeptest-stop").len(), 1);

    // The empty corners beside the ring aren't Start.
    let corner = harness.get_by_label("Start").rect().left_bottom() + egui::vec2(8.0, -8.0);
    harness.drag_at(corner);
    harness.drop_at(corner);
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Ready);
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
    // (They take turns: level 1 was on the left, so level 2 is on the
    // right and the next, 3, on the left; Chris, 31 Dec.)
    let speed = harness.get_by_label("Now · Level 2").rect();
    let next = harness.get_by_label("Next · Level 3").rect();
    assert!(
        next.right() < speed.left() && next.top() == speed.top(),
        "{next:?} left of {speed:?}"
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
    // Its one button is Pause, in the corner at the rings' bottom right,
    // over the box.
    let screen = harness.ctx.content_rect();
    let pause = harness.get_by_label("Pause").rect();
    assert!(pause.height() >= 48.0 && pause.width() >= 48.0, "{pause:?}");
    let rings = harness
        .get_by_label_contains("Level 2 of 10, shuttle")
        .rect();
    assert!(pause.right() > rings.right() && pause.bottom() > rings.bottom());
    assert!(pause.right() <= screen.right());
    assert!(pause.bottom() < level.top(), "{pause:?} over {level:?}");
    for gone in ["Cancel", "Finish", "Delete hold"] {
        assert!(harness.query_by_label(gone).is_none(), "{gone}");
    }
    assert!(platform::screen_kept_on());
    harness.step();
    assert!(harness.ctx.has_requested_repaint(), "every frame");
    // Pause: the watch is told, and Pause becomes Finish, Delete and two
    // ways on, each saying where from.
    wait(&mut harness, run_settle());
    let words = |s: &Harness<'_, App>, what: &str| {
        s.get_by_label_contains(what)
            .accesskit_node()
            .label()
            .unwrap()
            .to_string()
    };
    harness.get_by_label("Pause").click();
    wait(&mut harness, 0.1);
    assert_eq!(phase(), Phase::Running);
    let told = sent("beeptest-pause");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0].starts_with("\x10GB({\"t\":\"beeptest-pause\",\"n\":1,\"at\":83."),
        "{told:?}"
    );
    // (The watch paused 0.3 s before it says so, and however long this
    // machine takes from here: it's by the clock on the wall.)
    let heard = std::time::Instant::now();
    live_paused(&f, 83.4, 151, "1:83.10");
    assert!(harness.query_by_label("Pause").is_none());
    harness.get_by_label("Paused at");
    let finish = harness.get_by_label("Finish").rect();
    let delete = harness.get_by_label("Delete hold").rect();
    assert!(delete.center().x < finish.center().x);
    assert_eq!(words(&harness, "Resume at"), "Resume at 2.3");
    let resume = harness.get_by_label_contains("Resume at").rect();
    let rejoin = harness.get_by_label_contains("Rejoin at").rect();
    assert!(resume.center().x < rejoin.center().x && finish.top() < resume.top());
    assert_eq!(rejoin, pause, "in its place");
    assert!(platform::screen_kept_on(), "paused, it's still a test");
    // A tap on Delete does nothing, nor does half a second.
    wait(&mut harness, run_settle());
    harness.get_by_label("Delete hold").click();
    wait(&mut harness, 0.2);
    hold(&mut harness, "Delete hold", 0.5);
    wait(&mut harness, 0.8);
    assert_eq!(phase(), Phase::Running);
    // The menu's button, which Delete goes round, is the menu's however long
    // it's held.
    hold(&mut harness, "Menu", 1.5);
    wait(&mut harness, 0.8);
    assert_eq!(phase(), Phase::Running);
    assert!(sent("beeptest-stop").is_empty());
    assert!(sent("beeptest-stop").is_empty());
    // Resume: from where it was, the watch's start moved by the pause.
    harness.get_by_label_contains("Resume at").click();
    wait(&mut harness, 0.1);
    let told = sent("beeptest-resume");
    assert_eq!(told.len(), 1, "{told:?}");
    let d: f64 = told[0]
        .split_once("\"n\":1,\"d\":")
        .and_then(|(_, d)| d.split([',', '}']).next()?.parse().ok())
        .unwrap_or_else(|| panic!("{told:?}"));
    let most = 0.3 + heard.elapsed().as_secs_f64();
    assert!(d >= 0.3 && d <= most + 0.01, "{told:?}, of {most}");
    harness.get_by_label_contains("Level 2 of 10, shuttle 3/8, ");
    harness.get_by_label("Pause");
    live_paused(&f, 83.4, 151, "1:");
    // Paused and rejoined: nothing moved.
    wait(&mut harness, run_settle());
    harness.get_by_label("Pause").click();
    wait(&mut harness, run_settle());
    harness.get_by_label_contains("Rejoin at").click();
    wait(&mut harness, 0.1);
    assert_eq!(
        sent("beeptest-resume"),
        ["\x10GB({\"t\":\"beeptest-resume\",\"n\":2,\"d\":0.00})\n"]
    );
    live_paused(&f, 84.0, 151, "2:");
    // Paused again; a double tap on Finish: stopped and saved, and the
    // second tap doesn't go on to the next thing (the result, or a new
    // test).
    wait(&mut harness, run_settle());
    harness.get_by_label("Pause").click();
    wait(&mut harness, run_settle());
    let finish = harness.get_by_label("Finish").rect().center();
    double_tap(&mut harness, finish);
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
    // The result at the bottom left, New test at the bottom right (Chris, 1 Jan).
    let see = harness.get_by_label("See the result").rect();
    let new = harness.get_by_label("New test").rect();
    assert!(see.center().x < new.center().x && (see.top() - new.top()).abs() < 1.0);
    // Settings over New test, at the top right.
    let settings = harness.get_by_label("Settings").rect();
    assert!((settings.right() - new.right()).abs() < 1.0 && settings.bottom() < new.top());
    wait(&mut harness, run_settle());
    harness.get_by_label("New test").click();
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Ready);

    // Another of the watch's, deleted from here by holding Delete.
    let f = format!("beeptest.{}.csv", health::now_s() + 2);
    live_run(&f, 20.0, 120);
    wait(&mut harness, run_settle());
    harness.get_by_label("Pause").click();
    wait(&mut harness, run_settle());
    hold(&mut harness, "Delete hold", 1.1);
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
    harness.get_by_label("Pause").click();
    wait(&mut harness, run_settle());
    harness.get_by_label("Finish").click();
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
    // Back to the page: a new test, not the one that's over (Chris, 29 Dec).
    harness.state_mut().open(Page::Test);
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Ready);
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
    if phase() == Phase::Countdown {
        harness.get_by_label("Cancel").click();
    } else {
        harness.get_by_label("Pause").click();
        wait(&mut harness, run_settle());
        hold(&mut harness, "Delete hold", 1.1);
    }
    wait(&mut harness, 0.2);
    assert_eq!(phase(), Phase::Ready);
    harness.state_mut().open(Page::Results);
    wait(&mut harness, 0.2);
    assert!(
        harness
            .query_by_label("A test is running on this phone")
            .is_none()
    );
}
