//! Interval training (`egui_kittest`, no pixels, the demo data): it's the
//! last of Settings' modes, at the top, in place of a beep test's settings,
//! its stepper's taps go to the watch as one `beeptest-set`, its times are
//! picked on wheels or typed, and another mode is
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

/// Turns the wheel named `name` by `by` points (up for more), slowly enough
/// that it isn't a flick.
fn turn(h: &mut Harness<'_, App>, name: &str, by: f32) {
    let at = h.get_by_label(name).rect().center();
    h.drag_at(at);
    h.run_steps(2);
    for i in 1..=10 {
        h.hover_at(at + egui::vec2(0.0, by * i as f32 / 10.0));
        h.step();
    }
    h.run_steps(10);
    h.drop_at(at + egui::vec2(0.0, by));
    h.run_steps(HOLD);
}

/// A finger held still on the wheel named `name` for 1.5 s (egui lets go of
/// what a finger's on after 0.8 s), then moved by `by` points in three
/// frames and lifted as it goes: a flick.
fn hold_and_flick(h: &mut Harness<'_, App>, name: &str, by: f32) {
    flick(h, name, by, 45, 3);
}

/// What a phone sends as a finger goes down at `at`, moves there, or lifts.
fn finger(phase: egui::TouchPhase, at: egui::Pos2) -> Vec<egui::Event> {
    let touch = egui::Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos: at,
        force: None,
    };
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    match phase {
        egui::TouchPhase::Start => vec![touch, egui::Event::PointerMoved(at), button(true)],
        egui::TouchPhase::Move => vec![touch, egui::Event::PointerMoved(at)],
        _ => vec![touch, button(false), egui::Event::PointerGone],
    }
}

/// A finger lifted at `at`, where egui has the pointer still at `moved`, the
/// last place it was said to move to.
fn lifted(at: egui::Pos2, moved: egui::Pos2) -> Vec<egui::Event> {
    let mut all = finger(egui::TouchPhase::End, moved);
    if let egui::Event::Touch { pos, .. } = &mut all[0] {
        *pos = at;
    }
    all
}

/// A finger on the wheel named `name`, still for `rest` frames, then moved
/// by `by` points in `steps`, lifted in the same frame as the last.
fn flick(h: &mut Harness<'_, App>, name: &str, by: f32, rest: usize, steps: usize) {
    let mut to = h.get_by_label(name).rect().center();
    // (Straight into the frame, several at once, as a phone has them:
    // `Harness::event` gives each a frame of its own.)
    let down = finger(egui::TouchPhase::Start, to);
    h.input_mut().events.extend(down);
    h.step();
    h.run_steps(rest);
    for i in 1..=steps {
        to.y += by / steps as f32;
        let moved = finger(egui::TouchPhase::Move, to);
        h.input_mut().events.extend(moved);
        if i < steps {
            h.step();
        }
    }
    let up = finger(egui::TouchPhase::End, to);
    h.input_mut().events.extend(up);
    h.step();
    h.run_steps(60);
}

/// A swipe on the wheel named `name`, by `by` points in `long` s, as it comes
/// to an app that draws a frame `every` so many seconds: in each, what the
/// finger did since the last. It goes down `late` of a frame after one.
fn swipe(h: &mut Harness<'_, App>, name: &str, by: f32, long: f64, every: f64, late: f64) {
    use egui::TouchPhase::{End, Move, Start};
    let at = h.get_by_label(name).rect().center();
    let steps = (long / 0.005).round() as usize;
    let mut all = vec![(0.0, finger(Start, at))];
    for i in 1..=steps {
        let share = i as f64 / steps as f64;
        let to = at + egui::vec2(0.0, by * share as f32);
        all.push((long * share, finger(Move, to)));
    }
    all.push((long, finger(End, at + egui::vec2(0.0, by))));
    let (start, mut frame) = (h.ctx.input(|i| i.time), 0);
    let mut all = all.into_iter().peekable();
    while all.peek().is_some() {
        frame += 1;
        let now = every * f64::from(frame);
        while let Some((_, events)) = all.next_if(|(t, _)| t + late * every <= now) {
            h.input_mut().events.extend(events);
        }
        h.input_mut().time = Some(start + now);
        h.step();
    }
    h.input_mut().time = None;
    h.run_steps(60);
}

/// Types `text` into the box named `name`, then Done on the keyboard.
fn type_into(h: &mut Harness<'_, App>, name: &str, text: &str) {
    let node = |h: &Harness<'_, App>, text: Option<&str>| {
        let all = h.get_all_by_label(name);
        let node = all.into_iter().find(|n| n.value().is_some()).unwrap();
        match text {
            Some(t) => node.type_text(t),
            None => node.click(),
        }
    };
    node(h, None);
    h.run_steps(2);
    node(h, Some(text));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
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
    h.get_by_label_contains("35 min planned. Then it goes on to another each time");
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
    let sent = || -> Vec<String> {
        let all = platform::take_sent().into_iter();
        all.filter(|l| l.contains("beeptest-set")).collect()
    };
    h.get_by_label("More intervals").click();
    h.run_steps(2);
    h.get_by_label("More intervals").click();
    h.run_steps(HOLD);
    assert_eq!(p(), set(6, 240, 180, 600));
    let one = sent();
    assert_eq!(one.len(), 1, "{one:?}");
    assert!(one[0].contains("\"i6x240x180x600\""), "{one:?}");
    // The hard part, typed; nothing goes until Done.
    click(&mut h, "Hard part, 4:00");
    h.get_by_label("0:30 to 20:00.");
    type_into(&mut h, "Minutes", "7");
    type_into(&mut h, "Seconds", "52");
    assert_eq!(p(), set(6, 240, 180, 600));
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 472, 180, 600));
    assert!(sent()[0].contains("\"i6x472x180x600\""));
    // Its wheels: a row's the next minute, and the seconds' by five.
    click(&mut h, "Hard part, 7:52");
    turn(&mut h, "Minutes wheel", -40.0);
    turn(&mut h, "Seconds wheel", 80.0);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 525, 180, 600));
    // Past 55 it's the next minute's 0, and back past that the one before.
    click(&mut h, "Hard part, 8:45");
    turn(&mut h, "Seconds wheel", -160.0);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 545, 180, 600));
    click(&mut h, "Hard part, 9:05");
    turn(&mut h, "Seconds wheel", 520.0);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 480, 180, 600));
    // Flicked too, and no further than the time can go.
    click(&mut h, "Hard part, 8:00");
    hold_and_flick(&mut h, "Seconds wheel", 90.0);
    click(&mut h, "Done");
    let work = p().intervals().unwrap().work;
    assert!(work < 465 && work.is_multiple_of(5), "{work}");
    click(
        &mut h,
        &format!("Hard part, {}:{:02}", work / 60, work % 60),
    );
    turn(&mut h, "Seconds wheel", 9000.0);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 30, 180, 600));
    click(&mut h, "Hard part, 0:30");
    turn(&mut h, "Seconds wheel", -9999.0);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 1200, 180, 600));
    click(&mut h, "Hard part, 20:00");
    type_into(&mut h, "Minutes", "8");
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 480, 180, 600));
    // The recovery: past its range it rolls back into it.
    click(&mut h, "Recovery, 3:00");
    turn(&mut h, "Minutes wheel", 1000.0);
    assert!(h.query_all_by_value("30").next().is_some());
    turn(&mut h, "Minutes wheel", -80.0);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 480, 150, 600));
    // Flicked, a wheel rolls on past where the finger left it.
    click(&mut h, "Hard part, 8:00");
    hold_and_flick(&mut h, "Minutes wheel", -90.0);
    click(&mut h, "Done");
    let work = p().intervals().unwrap().work;
    assert!(work > 660 && work.is_multiple_of(60), "{work}");
    click(&mut h, &format!("Hard part, {}:00", work / 60));
    type_into(&mut h, "Minutes", "8");
    click(&mut h, "Done");
    // A row tapped is the one.
    click(&mut h, "Hard part, 8:00");
    let at = h.get_by_label("Minutes wheel").rect().center() + egui::vec2(0.0, 80.0);
    h.drag_at(at);
    h.run_steps(3);
    h.drop_at(at);
    h.run_steps(HOLD);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 600, 150, 600));
    click(&mut h, "Hard part, 10:00");
    type_into(&mut h, "Minutes", "8");
    click(&mut h, "Done");
    // However quick, and however few frames it comes in: a phone that's slow
    // to draw has the whole of a flick in one.
    for every in [0.008, 0.016, 0.033, 0.07, 0.12] {
        for late in [0.1, 0.5, 0.9] {
            for long in [0.05, 0.1] {
                let was = p().intervals().unwrap().work;
                click(&mut h, &format!("Hard part, {}:00", was / 60));
                type_into(&mut h, "Minutes", "2");
                swipe(&mut h, "Minutes wheel", -120.0, long, every, late);
                click(&mut h, "Done");
                let rows = p().intervals().unwrap().work / 60 - 2;
                assert!(
                    (7..=18).contains(&rows),
                    "{rows} rows: {long} s, a frame every {every} s, {late} of one late"
                );
            }
        }
    }
    let work = p().intervals().unwrap().work;
    click(&mut h, &format!("Hard part, {}:00", work / 60));
    type_into(&mut h, "Minutes", "15");
    click(&mut h, "Done");
    let work = 15 * 60;
    // And one whose moves the phone never told of, but for where it went down
    // and was lifted (`adb shell input swipe` on a slow emulator), or for one
    // on the way.
    for (on_the_way, frames) in [(0.0, 0), (0.0, 2), (0.4, 0), (0.4, 2)] {
        click(&mut h, "Hard part, 15:00");
        type_into(&mut h, "Minutes", "3");
        let at = h.get_by_label("Minutes wheel").rect().center() + egui::vec2(0.0, 40.0);
        let to = egui::vec2(0.0, -80.0);
        let mut events = finger(egui::TouchPhase::Start, at);
        if on_the_way > 0.0 {
            events.extend(finger(egui::TouchPhase::Move, at + to * on_the_way));
        }
        h.input_mut().events.extend(events);
        for _ in 0..frames {
            h.step();
        }
        let events = lifted(at + to, at + to * on_the_way);
        h.input_mut().events.extend(events);
        h.step();
        h.run_steps(60);
        click(&mut h, "Done");
        let rows = p().intervals().unwrap().work / 60 - 3;
        assert!(rows >= 6, "{rows} rows, {on_the_way} {frames}");
        click(&mut h, &format!("Hard part, {}:00", rows + 3));
        type_into(&mut h, "Minutes", "15");
        click(&mut h, "Done");
    }
    click(&mut h, "Hard part, 15:00");
    // But not from a finger that stopped before it was lifted.
    turn(&mut h, "Minutes wheel", 80.0);
    click(&mut h, "Done");
    assert_eq!(p(), set(6, work - 120, 150, 600));
    click(&mut h, &format!("Hard part, {}:00", work / 60 - 2));
    type_into(&mut h, "Minutes", "8");
    click(&mut h, "Done");
    // Dropped by Cancel. And a warm-up of none.
    click(&mut h, "Warm-up, 10:00");
    type_into(&mut h, "Minutes", "3");
    click(&mut h, "Cancel");
    assert_eq!(p(), set(6, 480, 150, 600));
    click(&mut h, "Warm-up, 10:00");
    type_into(&mut h, "Minutes", "0");
    click(&mut h, "Done");
    assert_eq!(p(), set(6, 480, 150, 0));
    click(&mut h, "Warm-up, Off");
    type_into(&mut h, "Minutes", "9");
    click(&mut h, "Done");
    click(&mut h, "Fewer intervals");
    assert_eq!(p(), set(5, 480, 150, 540));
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
