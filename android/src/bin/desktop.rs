//! The Android app's UI and store in a desktop window, for development:
//! `cargo run`, with the data in `./beep-data` (or `$BEEP_DATA`). There's
//! no watch on the desktop: the lines for it are logged (`RUST_LOG=info`),
//! so a sync asks and then says the watch isn't answering.
//!
//! **Demo data**, to look at the pages without a watch:
//!
//! ```sh
//! BEEP_DATA=/tmp/beep-demo cargo run -- --demo            # fills it, then runs
//! BEEP_DATA=/tmp/beep-demo cargo run -- --demo --running  # with a test running on the watch
//! ```
//!
//! `--demo` adds a dozen results over the last five months on both courses
//! to the data directory (`beep_android::ui::demo::fill`: heart rate logs
//! as the watch writes them, one with GPS speed, the newest one's log still
//! arriving, an old one with none), so use a directory of its own. Its
//! watch has the live link: Start on the Test page runs the phone's test
//! (alone, as no watch answers here). With `--running` a stand-in for the
//! watch ([`FakeWatch`]) sends the `live` events of the test it's running,
//! one a second, half way through level 8 with a heart rate (the whole
//! test's ring 7 levels and a half of its 10), as a watch in step with the
//! Test page would.
//!
//! **Screenshots**, for checking the pages without looking (under
//! `xvfb-run` on a machine with no display):
//!
//! - `BEEP_PAGE`: the page to open: `results`, `progress` (Results' chart
//!   on its own page), `progress-3m` (that over the last 3 months, the
//!   newest result's dot tapped), `progress-shared` (over all time, with
//!   tests over one another, which share a dot), `result` (the newest with
//!   its log), `result-gps`, `result-arriving`, `result-nolog`, `delete`
//!   (a result with Delete's confirm), `menu`, `watch`, `watch-app` (a
//!   watch that has never said which Beep Test it has, with the button
//!   that installs it), `watch-updating` (that, pressed), `test` (the Test
//!   page: ready, or with `--running` the watch's test), `test-countdown`
//!   (Start pressed, the watch answering), `test-done` (the watch's test
//!   just saved; with `BEEP_HEART`, its heart rate heard on the way), `settings`, `technical` (Technical settings), `servers` (the Servers page; `servers-edit`, `servers-add`, `servers-delete` and `servers-link` with a form, Delete's question or a sign-in link's open), `settings-custom` (an 18 m course and
//!   custom speeds, 8.5 km/h and 0.25 more a level), `settings-preset4`
//!   (8.5, 9.0, 9.5...), `settings-police` (the UK police test, which
//!   fixes the distance at 15 m; `settings-police-printed` on its printed
//!   times), `levels` (Settings with every level of
//!   the standard test on 20 m open), `levels-police` (the police
//!   test's; `levels-police-printed` on its printed times), `settings-table` (Settings with a table of the user's own: 8.5
//!   km/h and 0.5 more a level on 20 m, level 2 given 4 more shuttles, on
//!   a watch with tables, 0.0.10), `levels-table` (that, with its levels
//!   open to edit), `level-edit` (custom speeds 8.5 +0.5 with their
//!   levels open to edit and the level editor on level 2, 4 more shuttles
//!   given and not yet Done), `test-police` (the Test page with the UK
//!   police test set, the roles' standards on its rings: ready, or with
//!   `--running` the watch running it, part way through level 5, just
//!   past 5.4), `result-edit` (`result` with the score editor open, a
//!   level down and two shuttles up from the recorded score, not yet
//!   Done) or `result-edited` (`result` with that score saved, on a watch
//!   that keeps edits, 0.0.11, not synced yet), `settings-alternating`,
//!   `levels-alternating` and `test-alternating` (alternating levels on the
//!   standard speeds, 2 back for 50%; with `--running` the watch in the
//!   step back to level 5 after level 7), `results-alternating` and
//!   `result-alternating` (a test of them kept), `result-note` (`result`
//!   with a note saved on it, which Results then shows too), or `settings-heart`
//!   (Settings with the maximum heart rate's box tapped: with
//!   `BEEP_KEYBOARD=<px>`, a keyboard that tall is pretended).
//! - `BEEP_PAGE=settings-intervals`, `settings-interval-time` (the pop-up
//!   for how long the hard part is, its box tapped with `BEEP_KEYBOARD`), `test-intervals` (interval training:
//!   ready, or with `--running` the watch half way through the second hard
//!   part, or `BEEP_AT` seconds in), `done-intervals` (that, just saved),
//!   `results-intervals`, `result-intervals` and `progress-intervals`
//!   (sessions kept). `BEEP_METRIC` is what the progress chart goes up by:
//!   `levels`, `time`, `average`, `hard` or `max`.
//! - `BEEP_INTERVALS`: how the intervals pages' go, `i4x480x180` (4 x 8 min,
//!   3 min between); `i4x240x180` unset. `BEEP_BPM`: the heart rate the
//!   pretend watch says from then on.
//! - `BEEP_ALT`: how the alternating pages' levels alternate, `2x200` (2
//!   back for 200%); `2x50` unset.
//! - `BEEP_TARGETS`: the runner's own targets, saved as the Levels pop-up
//!   would: `9.5 My best;5.2 Warm up`. With a levels page, `BEEP_OPEN_LEVEL`
//!   opens a level's row to its targets, and `BEEP_TARGET_EDIT` the target
//!   editor: on a new target (`5 PB`: on level 5, named PB) or on one of
//!   the runner's own (`#0`: the first).
//! - `BEEP_HEART`: the runner's heart, saved as Settings would: an age
//!   (`35`: both rates from it), or `min,max` (`60,150`: with the demo's
//!   results past 150, the question whether to update it opens).
//! - `BEEP_TREADMILL`: Settings' Treadmill turned on, as Settings would; a
//!   number above 1 is the whole `tm` setting (its options too).
//! - `BEEP_AT`: with `test` and `--running`, how many seconds into the test
//!   it is, instead of half way through level 8.
//! - `BEEP_AUTO_STOP`: how Settings' Auto stop counts, as Settings would:
//!   `test` (late beeps in the whole test) or `warn` (warnings only).
//! - `BEEP_COUNTDOWN`: Technical settings' Countdown, s.
//! - `BEEP_DAYS`: with `--demo`, more tests on 20 m at the standard speeds,
//!   as "days ago:shuttles" (`0:66,3:70`: today's best and the last day's
//!   on the Test page's rings).
//! - `BEEP_THEME`: `light` or `dark` (saved, as Settings would).
//! - `BEEP_NOTICE=off`: Android hides the test's notification (Technical
//!   settings says Hidden, with Allow).
//! - `BEEP_SIZE`: the window, `WxH` points (411x891 by default, a phone's).
//! - `BEEP_PAUSED`: the running test is paused as soon as it shows (with
//!   `BEEP_SHOT_AFTER=30`, Rejoin is a shuttle or more on).
//! - `BEEP_ROUND=off`: Technical settings' Rounder test buttons is off.
//! - `BEEP_LATE`: the pretend watch's turn detection says this many beeps
//!   late (in a row, or with `BEEP_AUTO_STOP` as it says; `0`: turning in
//!   time; unset: it can't tell yet).
//! - `BEEP_STATUS_OPEN`: the Status page's boxes to start open, by name
//!   (`Watch,Servers`), or `all`; they start shut otherwise.
//! - `BEEP_SHOT`: a PNG to write a second after it opens (`BEEP_SHOT_AFTER`
//!   s), then it quits.
//! - `BEEP_PAGE=test-phone`: a test started on the phone alone, with no
//!   watch. `BEEP_PHONE_RUNNER` pretends a runner has the phone
//!   (`beep_android::turns::pretend`: `late`, `stop`, `still`, or one in
//!   time), and `BEEP_FAST=<n>` runs the phone's clock n times as fast, so
//!   a minute of it is in a screenshot.
//!
//! ```sh
//! BEEP_DATA=/tmp/beep-demo BEEP_PAGE=status BEEP_THEME=dark BEEP_SHOT=status-dark.png \
//!   xvfb-run -a cargo run -- --demo
//! ```

use beep_android::link::{Ended, Live, LiveRun, PauseState, WatchEvent};
use beep_android::platform;
use beep_android::run;
use beep_android::store::{LogState, Store, Theme};
use beep_android::sync::Input;
use beep_android::tables::{self, Prog};
use beep_android::ui::chart::Metric;
use beep_android::ui::{App, Page};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() -> eframe::Result {
    env_logger::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(std::env::var_os("BEEP_DATA").unwrap_or_else(|| "beep-data".into()));
    if args.iter().any(|a| a == "--demo") {
        let running = args.iter().any(|a| a == "--running");
        if let Err(e) = beep_android::ui::demo::fill(&dir, beep_android::health::now_s(), running) {
            eprintln!("can't fill {}: {e}", dir.display());
            std::process::exit(1);
        }
        if let Ok(days) = std::env::var("BEEP_DAYS") {
            let added = beep_android::store::Store::open(&dir).and_then(|store| {
                let now = beep_android::health::now_s();
                beep_android::ui::demo::add_days(&store, now, &days)
            });
            if let Err(e) = added {
                eprintln!("can't add {days}: {e}");
                std::process::exit(1);
            }
        }
    }
    let size = std::env::var("BEEP_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some([w.parse().ok()?, h.parse().ok()?])
        })
        .unwrap_or([411.0, 891.0]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size),
        ..Default::default()
    };
    let running = args.iter().any(|a| a == "--running");
    eframe::run_native(
        "Beep Test",
        options,
        Box::new(move |_cc| {
            let store = beep_android::platform::open(&dir)?;
            match std::env::var("BEEP_THEME").as_deref() {
                Ok("light") => store.set_theme(Theme::Light)?,
                Ok("dark") => store.set_theme(Theme::Dark)?,
                _ => {}
            }
            let mut app = beep_android::app(&dir)?;
            // As android_main: the direct link if that's on (which the
            // desktop says it can't do).
            beep_android::platform::keep_watch();
            let page = std::env::var("BEEP_PAGE").unwrap_or_default();
            open(&mut app, &store, &page);
            // The watch's side of the live link, for the Test page.
            let fake = if page == "test-phone" {
                // The phone alone: no watch (`BEEP_PHONE_RUNNER` pretends
                // one has it, `BEEP_FAST` hurries it on).
                platform::dispatch(Input::Test(run::Input::Start));
                None
            } else if page == "test-countdown" {
                platform::dispatch(Input::Test(run::Input::Start));
                let s = store.test_settings();
                // The watch heard the start 0.1 s after it was sent.
                Some(FakeWatch::new(
                    &store,
                    s.m,
                    s.p,
                    s.gps,
                    -(f64::from(s.cd) - 0.1),
                ))
            } else if running && page == "test-police" {
                Some(FakeWatch::new(&store, 15, Prog::POLICE, false, past_5_4()))
            } else if running && page == "test-alternating" {
                Some(FakeWatch::new(
                    &store,
                    20,
                    alternating(),
                    false,
                    step_back(),
                ))
            } else if running && page == "test-intervals" {
                let t = at().unwrap_or(540.0);
                if let (Some(iv), Some(max)) = (
                    intervals().intervals(),
                    beep_android::heart::load(&store).max,
                ) {
                    app.demo_interval_trail(iv, max, t);
                }
                Some(FakeWatch::new(&store, 20, intervals(), false, t))
            } else if running && page != "test-done" {
                Some(FakeWatch::new(
                    &store,
                    20,
                    Prog::STANDARD,
                    false,
                    mid_level(),
                ))
            } else if matches!(
                page.as_str(),
                "test" | "test-police" | "test-alternating" | "test-intervals"
            ) {
                // There, with no test.
                Some(FakeWatch::idle())
            } else {
                None
            };
            // With the runner's heart set, the rings of the running test
            // get a heart rate for the part before this window opened.
            if running
                && page != "test-done"
                && !page.ends_with("-intervals")
                && std::env::var_os("BEEP_HEART").is_some()
            {
                // (Up to what the pretend watch says at its level: 5 of
                // the police test, 8 of the standard one.)
                let (t, bpm) = if page == "test-police" {
                    (past_5_4(), 112 + 7 * 5)
                } else if page == "test-alternating" {
                    (step_back(), 112 + 7 * 7)
                } else {
                    (mid_level(), 112 + 7 * 8)
                };
                app.demo_heart_trail(t, bpm);
            }
            // What a page opens a moment after the first (a pop-up on top
            // of another: two shown in the same frame have no order).
            let later: Option<Later> = match page.as_str() {
                "level-edit" => Some(Box::new(|app: &mut App| app.edit_level(2, 4))),
                _ if std::env::var_os("BEEP_TARGET_EDIT").is_some() => {
                    Some(Box::new(|app: &mut App| {
                        let v = std::env::var("BEEP_TARGET_EDIT").unwrap_or_default();
                        match v.strip_prefix('#').map(str::parse::<usize>) {
                            Some(Ok(i)) => app.edit_target(0, Some(i), ""),
                            _ => {
                                let (level, name) = v.split_once(' ').unwrap_or((&v, ""));
                                app.edit_target(level.parse().unwrap_or(1), None, name);
                            }
                        }
                    }))
                }
                _ if std::env::var_os("BEEP_OPEN_LEVEL").is_some() => {
                    Some(Box::new(|app: &mut App| {
                        let level = std::env::var("BEEP_OPEN_LEVEL").unwrap_or_default();
                        app.open_level(level.parse().unwrap_or(1));
                    }))
                }
                "result-edit" => Some(Box::new(|app: &mut App| app.edit_score(-1, 2))),
                _ => None,
            };
            Ok(Box::new(Desktop {
                app,
                later,
                fake,
                shot: std::env::var_os("BEEP_SHOT").map(PathBuf::from),
                started: Instant::now(),
                asked: false,
            }))
        }),
    )
}

/// Opens the page `BEEP_PAGE` names.
fn open(app: &mut App, store: &Arc<Store>, page: &str) {
    // The runner's own targets: "9.5 My best;5.2 Warm up".
    if let Ok(list) = std::env::var("BEEP_TARGETS") {
        let targets = list
            .split(';')
            .filter_map(|t| {
                let (at, name) = t.trim().split_once(' ')?;
                let (l, s) = at.split_once('.')?;
                beep_android::targets::Target::new(l.parse().ok()?, s.parse().ok()?, name)
            })
            .collect();
        platform::dispatch(Input::SetTargets(targets));
    }
    if let Some(tm) = std::env::var_os("BEEP_TREADMILL") {
        let on = beep_android::link::DEFAULT_TM | beep_android::link::TM_ON;
        let tm = tm.to_str().and_then(|t| t.parse().ok()).filter(|&t| t > 1);
        platform::dispatch(Input::SetTreadmill(tm.unwrap_or(on)));
    }
    match std::env::var("BEEP_AUTO_STOP").as_deref() {
        Ok("test") => platform::dispatch(Input::SetLate {
            mt: true,
            mw: false,
        }),
        Ok("warn") => platform::dispatch(Input::SetLate {
            mt: false,
            mw: true,
        }),
        _ => {}
    }
    if std::env::var("BEEP_ROUND").as_deref() == Ok("off") {
        platform::dispatch(Input::SetRound(false));
    }
    if let Some(cd) = std::env::var("BEEP_COUNTDOWN")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        platform::dispatch(Input::SetCountdown(cd));
    }
    if let Ok(h) = std::env::var("BEEP_HEART") {
        use beep_android::heart::{self, Heart};
        let n = |s: &str| s.trim().parse::<u32>().ok();
        let heart = match h.split_once(',') {
            Some((min, max)) => Heart {
                age: None,
                min: n(min),
                max: n(max),
            },
            None => n(&h).map_or_else(Heart::default, |age| Heart::default().with_age(age)),
        };
        if let Err(e) = heart::save(store, heart) {
            eprintln!("can't save the heart rates: {e}");
        }
    }
    let results = store.results();
    let gps = |f: &str| {
        store
            .log(f)
            .is_some_and(|l| l.samples.iter().any(|s| !s.gps_speed.is_nan()))
    };
    let find = |want: &dyn Fn(&beep_android::store::TestResult) -> bool| {
        results.iter().find(|r| want(r)).map(|r| r.entry.f.clone())
    };
    let result = match page {
        "result" | "delete" | "result-edit" | "result-edited" | "result-note" => {
            find(&|r| r.log == LogState::Complete)
        }
        "result-gps" => find(&|r| gps(&r.entry.f)),
        "result-arriving" => find(&|r| matches!(r.log, LogState::Missing | LogState::Partial(_))),
        "result-nolog" => find(&|r| r.log == LogState::NoLog),
        _ => None,
    };
    app.set_progress_metric(match std::env::var("BEEP_METRIC").as_deref() {
        Ok("levels") => Metric::Levels,
        Ok("time") => Metric::Time,
        Ok("average") => Metric::Average,
        Ok("hard") => Metric::Hard,
        Ok("max") => Metric::Max,
        _ => Metric::Level,
    });
    match page {
        "status" | "watch" => app.open(Page::Status),
        "settings" => app.open(Page::Settings),
        "technical" => app.open(Page::Technical),
        "servers" => app.open(Page::Status),
        // The Servers page with its second server's edit form open, the
        // add form, or Delete's question about its first.
        "servers-edit" => app.edit_server(Some(2)),
        "servers-add" => app.edit_server(None),
        "servers-delete" => app.ask_delete_server(1),
        "servers-link" => app.ask_sign_in_link("http://beep.example.org", "WXYZ2345"),
        "settings-heart" => {
            app.open(Page::Settings);
            app.focus_heart_box("Max heart rate, bpm");
        }
        "settings-custom" => {
            platform::dispatch(Input::SetTest {
                m: Some(18),
                p: Prog::custom(8.5, 0.25),
                gps: None,
                beep: None,
            });
            app.open(Page::Settings);
        }
        "settings-preset4" => {
            platform::dispatch(Input::SetTest {
                m: None,
                p: Some(Prog::Preset(4)),
                gps: None,
                beep: None,
            });
            app.open(Page::Settings);
        }
        "settings-police" | "settings-police-printed" => {
            let p = if page == "settings-police" {
                Prog::POLICE
            } else {
                Prog::POLICE_DOC
            };
            platform::dispatch(Input::SetTest {
                m: None,
                p: Some(p),
                gps: None,
                beep: None,
            });
            app.open(Page::Settings);
        }
        // Settings with every level open: the standard test on 20 m, or the
        // UK police test.
        "levels" | "levels-police" | "levels-police-printed" => {
            let p = match page {
                "levels" => Prog::STANDARD,
                "levels-police" => Prog::POLICE,
                _ => Prog::POLICE_DOC,
            };
            platform::dispatch(Input::SetTest {
                m: Some(20),
                p: Some(p),
                gps: None,
                beep: None,
            });
            app.open(Page::Settings);
            app.show_levels(20, p);
        }
        "results" => app.open(Page::Results),
        // Results showing the 15 m standard test's alone.
        "results-15" => {
            app.open(Page::Results);
            app.set_results_filter(vec![(15, beep_android::tables::Prog::STANDARD, 0)]);
        }
        // Results showing two types, the 20 m and the 15 m standard tests'.
        "results-two" => {
            app.open(Page::Results);
            let std = beep_android::tables::Prog::STANDARD;
            app.set_results_filter(vec![(20, std, 0), (15, std, 0)]);
        }
        // The progress chart on its own page, over all the results, or
        // the last 3 months with the newest one's dot tapped.
        "progress" => app.show_progress(beep_android::ui::progress::Range::All, false),
        // It with tests over one another, which share a dot.
        "progress-shared" => {
            let now = beep_android::health::now_s();
            let _ = beep_android::ui::demo::share_dots(store, now);
            app.show_progress(beep_android::ui::progress::Range::All, true);
        }
        "progress-3m" => app.show_progress(beep_android::ui::progress::Range::Months3, true),
        "menu" => {
            app.open(Page::Results);
            app.open_menu();
        }
        // A table of the user's own (and a watch that runs them), or
        // custom speeds with their levels open to edit.
        "settings-table" | "levels-table" | "level-edit" => {
            let custom = Prog::custom(8.5, 0.5).unwrap_or_default();
            let p = if page == "level-edit" {
                custom
            } else {
                let t = tables::Table::of(20, custom);
                let n = t.shuttles(2) + 4;
                t.with_level(2, t.speed(2), n).map_or(custom, Prog::Table)
            };
            let watch = store.watch_state();
            let _ = store.save_watch_state(&beep_android::store::WatchState {
                version: Some("0.0.10".into()),
                table: true,
                alt: 0,
                ..watch
            });
            platform::dispatch(Input::SetTest {
                m: Some(20),
                p: Some(p),
                gps: None,
                beep: None,
            });
            app.open(Page::Settings);
            if page != "settings-table" {
                app.edit_levels(20, p);
            }
        }
        "test" | "test-countdown" | "test-phone" => app.open(Page::Test),
        "settings-alternating" | "levels-alternating" | "test-alternating" => {
            let watch = store.watch_state();
            let _ = store.save_watch_state(&beep_android::store::WatchState { alt: 200, ..watch });
            platform::dispatch(Input::SetTest {
                m: Some(20),
                p: Some(alternating()),
                gps: None,
                beep: None,
            });
            if page == "test-alternating" {
                // A best stopped 3 shuttles into the step back after level
                // 8, for its line on the ring.
                keep_alternating(store, 86_400, 101);
                app.open(Page::Test);
            } else {
                app.open(Page::Settings);
            }
            if page == "levels-alternating" {
                app.show_levels(20, alternating());
            }
        }
        "settings-intervals" | "settings-interval-time" | "test-intervals" => {
            platform::dispatch(Input::SetTest {
                m: None,
                p: Some(intervals()),
                gps: None,
                beep: None,
            });
            app.open(if page == "test-intervals" {
                Page::Test
            } else {
                Page::Settings
            });
            app.reload();
            if page == "settings-interval-time" {
                app.pick_hard_part(std::env::var("BEEP_KEYBOARD").is_ok());
            }
        }
        // Sessions kept: the last with one more than planned.
        "results-intervals" | "result-intervals" | "done-intervals" | "progress-intervals" => {
            let max = beep_android::heart::load(store).max.unwrap_or(185);
            let p = intervals();
            let (each, warm) = p
                .intervals()
                .map_or((0.0, 0.0), |iv| (f64::from(iv.each()), f64::from(iv.warm)));
            let now = beep_android::health::now_s();
            let mut last = None;
            for (days, t) in [
                (8, warm + 3.0 * each + 200.0),
                (4, warm + 4.0 * each),
                (0, warm + 5.0 * each - 20.0),
            ] {
                let start = now - days * 86_400 - t as i64;
                let kept = beep_android::ui::demo::interval_log(start, p, max, t);
                if let Some((log, entry)) = kept {
                    let _ = store.merge_history(
                        std::slice::from_ref(&entry),
                        beep_android::link::Hist::of(b"[]"),
                    );
                    let _ = store.drop_part(&entry.f);
                    let _ = store.append_part(&entry.f, log.as_bytes());
                    let _ = store.finish_log(&entry.f);
                    last = Some(entry);
                }
            }
            match (page, last) {
                ("result-intervals", Some(e)) => app.open(Page::Result(e.f)),
                ("done-intervals", Some(e)) => {
                    just_saved(&e);
                    if let Some(iv) = p.intervals() {
                        app.demo_interval_trail(iv, max, f64::from(e.dur));
                    }
                    app.open(Page::Test);
                }
                ("progress-intervals", _) => {
                    app.show_progress(beep_android::ui::progress::Range::All, true);
                }
                _ => app.open(Page::Results),
            }
        }
        // A test of alternating levels kept, stopped in the step back
        // after level 7.
        "results-alternating" | "result-alternating" => {
            let f = keep_alternating(store, 3600, 85);
            app.open(if page == "results-alternating" {
                Page::Results
            } else {
                Page::Result(f)
            });
        }
        // The UK police test, its roles' standards on the rings.
        "test-police" => {
            platform::dispatch(Input::SetTest {
                m: None,
                p: Some(Prog::POLICE),
                gps: None,
                beep: None,
            });
            app.open(Page::Test);
        }
        // The newest result with its log, as if the watch had just run it
        // with the page open.
        "test-done" => {
            if let Some(r) = results.iter().find(|r| r.log == LogState::Complete) {
                let e = &r.entry;
                just_saved(e);
                // With the runner's heart set, the heart rate the page
                // heard through it, which the whole test's ring keeps.
                if std::env::var_os("BEEP_HEART").is_some() {
                    app.demo_heart_trail(f64::from(e.dur), e.max);
                }
            }
            app.open(Page::Test);
        }
        // A watch that has never said which Beep Test it has (one from
        // before 0.0.5), and the update to it on its way.
        "watch-app" | "watch-updating" => {
            let watch = store.watch_state();
            let _ = store.save_watch_state(&beep_android::store::WatchState {
                version: None,
                ..watch
            });
            app.open(Page::Status);
            if page == "watch-updating" {
                beep_android::platform::update_watch_app();
            }
        }
        _ => {}
    }
    if page.starts_with("result-edit") {
        // A watch that keeps edits.
        let watch = store.watch_state();
        let _ = store.save_watch_state(&beep_android::store::WatchState {
            version: Some("0.0.11".into()),
            edit: true,
            ..watch
        });
    }
    if page == "result-edited"
        && let Some(r) = result
            .as_ref()
            .and_then(|f| results.iter().find(|r| &r.entry.f == f))
    {
        // As the editor's steppers have it on `result-edit`.
        let (m, p) = (r.entry.m, r.entry.p);
        let s = r.score();
        let down = tables::clamp_score(
            m,
            tables::Score {
                level: s.level.saturating_sub(1),
                ..s
            },
            p,
        );
        let up = tables::clamp_score(
            m,
            tables::Score {
                shuttle: down.shuttle + 2,
                ..down
            },
            p,
        );
        platform::dispatch(Input::Edit {
            f: r.entry.f.clone(),
            score: Some(up),
        });
    }
    if page == "result-note"
        && let Some(f) = &result
    {
        platform::dispatch(Input::Note {
            f: f.clone(),
            note: "Sports hall, a bit slippy by the far line.\nFelt strong to level 8, \
                   then my calves went."
                .into(),
        });
    }
    if let Some(f) = result {
        app.open(Page::Result(f));
        if page == "delete" {
            app.ask_delete();
        }
    }
}

/// The watch has just run `e` and saved it, with the Test page open.
fn just_saved(e: &beep_android::store::Entry) {
    let live = |live| platform::dispatch(Input::Watch(WatchEvent::Live(live)));
    live(Live::Run(LiveRun {
        mt: false,
        mw: false,
        f: e.f.clone(),
        m: e.m,
        p: e.p,
        gps: false,
        t: f64::from(e.dur) - 0.5,
        bpm: e.max,
        gs: None,
        sh: None,
        ps: None,
        miss: None,
        late: None,
        tm: e.tm,
    }));
    live(Live::Idle {
        f: Some(e.f.clone()),
        end: Some(Ended::Saved),
    });
}

/// `BEEP_AT`, seconds into the test.
fn at() -> Option<f64> {
    std::env::var("BEEP_AT").ok()?.parse().ok()
}

/// Interval training, as `BEEP_INTERVALS` says or 4 x 4 minutes.
fn intervals() -> Prog {
    let iv = std::env::var("BEEP_INTERVALS").ok();
    let iv = iv.and_then(|s| tables::Intervals::parse(&s));
    Prog::Intervals(iv.unwrap_or_default())
}

/// Seconds into a test on 20 m at the standard speeds that are half way
/// through level 8 (of the 10 on the whole test's ring, and its 11
/// shuttles: the rings fill differently), a shuttle part run.
///
/// `BEEP_AT` is another moment, in seconds.
fn mid_level() -> f64 {
    if let Some(t) = at() {
        return t;
    }
    let p = Prog::STANDARD;
    let half = tables::shuttles(20, p)[7] / 2;
    tables::level_start(20, 8, p) + (f64::from(half) + 0.35) * tables::shuttle_time(20, 8, p)
}

/// Alternating levels on the standard speeds, as `BEEP_ALT` says or 2 back for
/// 50%.
fn alternating() -> Prog {
    let alt = std::env::var("BEEP_ALT").ok();
    let alt = alt.and_then(|a| tables::Alt::parse(&a));
    Prog::STANDARD.with_alt(alt.or(tables::Alt::new(2, 50)))
}

/// Keeps a 20 m test of [`alternating`] run `ago` seconds ago, stopped after
/// `shuttles`: its log's name.
fn keep_alternating(store: &beep_android::store::Store, ago: i64, shuttles: u32) -> String {
    let start = beep_android::health::now_s() - ago;
    let (log, mut entry) =
        beep_android::ui::demo::test_log(start, 20, alternating(), shuttles, false, 7);
    entry.f = run::phone_log_name(start * 1000);
    let _ = store.add_phone_result(&entry, &log);
    entry.f
}

/// Seconds into a 20 m test of [`alternating`] that are in the step back to
/// level 5 after level 7: its 3rd shuttle, of 5.
fn step_back() -> f64 {
    let p = alternating();
    tables::level_end(20, 7, p) + 2.4 * tables::shuttle_time(20, 5, p)
}

/// Seconds into the UK police test that are just past 5.4 (the standard
/// for officers): half way through level 5's 5th shuttle, of 9.
fn past_5_4() -> f64 {
    let p = Prog::POLICE;
    let m = tables::POLICE_COURSE;
    tables::level_start(m, 5, p) + 4.5 * tables::shuttle_time(m, 5, p)
}

/// A stand-in for the watch's side of the live link: the `live` events of
/// the test it runs, one a second, with a heart rate that climbs with the
/// levels.
struct FakeWatch {
    /// Its test; none: it says so every few seconds.
    run: Option<LiveRun>,
    /// When its test's `t` is 0, on the phone's monotonic clock.
    origin: f64,
    next: f64,
}

impl FakeWatch {
    /// Its test (`m`, `p`, `gps`) is at `t` now: the one the demo's
    /// watch is running, or a new one.
    fn new(store: &Store, m: u32, p: Prog, gps: bool, t: f64) -> FakeWatch {
        let f = store
            .watch_state()
            .run
            .unwrap_or_else(|| format!("beeptest.{}.csv", beep_android::health::now_s()));
        FakeWatch {
            run: Some(LiveRun {
                // How its Auto stop counts, as the phone's Settings have it.
                mt: store.test_settings().mt,
                mw: store.test_settings().mw,
                f,
                m,
                p,
                gps,
                t,
                bpm: 0,
                gs: None,
                sh: None,
                ps: None,
                // Its turn detection: Auto stop as the phone's Settings
                // have it, and `BEEP_LATE` beeps missed in a row (none:
                // it can't tell the runner's turns yet).
                // (None on a treadmill.)
                miss: Some(store.test_settings().miss)
                    .filter(|&n| n > 0 && !store.test_settings().treadmill()),
                late: std::env::var("BEEP_LATE").ok().and_then(|v| v.parse().ok()),
                // Treadmill mode as the phone's Settings have it.
                tm: Some(store.test_settings())
                    .filter(|s| s.treadmill())
                    .map_or(0, |s| s.tm),
            }),
            origin: platform::mono_s() - t,
            next: 0.0,
        }
    }

    /// A watch with no test.
    fn idle() -> FakeWatch {
        FakeWatch {
            run: None,
            origin: 0.0,
            next: 0.0,
        }
    }

    /// Sends the next `live` when it's due.
    fn tick(&mut self) {
        let now = platform::mono_s();
        if now < self.next {
            return;
        }
        let Some(mut run) = self.run.clone() else {
            self.next = now + 5.0;
            let idle = Live::Idle { f: None, end: None };
            return platform::dispatch(Input::Watch(WatchEvent::Live(idle)));
        };
        self.next = now + 1.0;
        let t = now - self.origin;
        let level = tables::position(run.m, t, run.p).level;
        let store = platform::store().expect("open");
        let max = beep_android::heart::load(&store).max.unwrap_or(185);
        let said = std::env::var("BEEP_BPM").ok().and_then(|v| v.parse().ok());
        let bpm = match (said, run.p.intervals()) {
            (Some(bpm), _) => bpm,
            (None, Some(iv)) => beep_android::ui::demo::interval_bpm(iv, max, t.max(0.0)),
            _ => 112.0 + 7.0 * f64::from(level) + 3.0 * (t / 7.0).sin(),
        };
        run.t = (t * 100.0).round() / 100.0;
        run.bpm = bpm.round() as u32;
        if run.gps {
            run.gs = Some(tables::speed(level, run.p) * 0.95);
        }
        platform::dispatch(Input::Watch(WatchEvent::Live(Live::Run(run))));
        // Paused on the phone, as the watch then says it is.
        if std::env::var_os("BEEP_PAUSED").is_some()
            && let Some(run) = self.run.as_mut().filter(|r| r.ps.is_none())
        {
            platform::dispatch(Input::Test(run::Input::Pause));
            let store = platform::store().expect("open");
            let s = platform::test_snapshot(&store.watch_state(), &store.test_settings());
            run.ps = Some(PauseState {
                n: 1,
                at: Some(s.t),
            });
        }
    }
}

/// What a page does a moment after it opens.
type Later = Box<dyn FnOnce(&mut App)>;

/// The app, and the screenshot it was asked to take.
struct Desktop {
    app: App,
    later: Option<Later>,
    fake: Option<FakeWatch>,
    shot: Option<PathBuf>,
    started: Instant,
    asked: bool,
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(fake) = &mut self.fake {
            fake.tick();
        }
        if self.started.elapsed() >= Duration::from_millis(300)
            && let Some(later) = self.later.take()
        {
            later(&mut self.app);
        }
        self.app.update(ctx, frame);
        let Some(path) = self.shot.clone() else {
            return;
        };
        let image = ctx.input(|i| {
            i.raw.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = image {
            if let Err(e) = write_png(&path, &image) {
                eprintln!("can't write {}: {e}", path.display());
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if !self.asked && self.started.elapsed() >= shot_after() {
            self.asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.app.raw_input_hook(ctx, raw_input);
        // A screenshot's window (under xvfb-run, with no window manager)
        // never has focus, and egui takes it from a field in a window
        // without it: a box shown tapped keeps it as on the phone.
        if self.shot.is_some() {
            raw_input.focused = true;
        }
    }
}

/// How long after it opens the screenshot is taken: `BEEP_SHOT_AFTER` s,
/// or a second.
fn shot_after() -> Duration {
    std::env::var("BEEP_SHOT_AFTER")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .map_or(Duration::from_secs(1), Duration::from_secs_f64)
}

/// Writes `image` as an RGBA PNG: zlib with stored blocks, which every
/// reader takes, so no image crate is needed.
fn write_png(path: &Path, image: &egui::ColorImage) -> std::io::Result<()> {
    let [w, h] = image.size;
    let mut raw = Vec::with_capacity(h * (1 + 4 * w));
    for row in image.pixels.chunks(w) {
        raw.push(0); // no filter
        for p in row {
            raw.extend_from_slice(&p.to_srgba_unmultiplied());
        }
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        png.extend_from_slice(&body);
        png.extend_from_slice(&beep_android::link::crc32(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::write(path, png)
}
