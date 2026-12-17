//! Settings' switches tapped quickly with a watch that answers slowly
//! (`egui_kittest`, no pixels, the demo data): the page and the engine as
//! they are, and a pretend watch that takes each line the phone sends
//! after a while and answers `state` with its settings then and the `sn`
//! of the last `beeptest-set` it took, as the watch's `sync.js` does. Once
//! the last tap is made, what the page shows must not change again: the
//! watch's answers to the earlier taps say an earlier `sn`, so they aren't
//! changes made on the watch. A file of its own: the process has one
//! store.

use beep_android::link;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, sync, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::{BTreeMap, VecDeque};

/// The pretend watch: its settings, and what's on its way each way (the
/// frame it arrives at).
struct Watch {
    tm: u32,
    gps: bool,
    /// The last `sn` taken.
    sn: String,
    hist: String,
    /// How many frames a line or an answer takes to arrive.
    lag: usize,
    /// Says `state` unasked every so many frames too (0: never), as it
    /// does for a sync or a change of its own.
    chatter: usize,
    /// How many of the phone's next lines are lost on the way.
    lose: usize,
    to_watch: VecDeque<(usize, String)>,
    to_phone: VecDeque<(usize, BTreeMap<String, String>)>,
    /// The `tm` of each `state` the phone has had.
    said: Vec<u32>,
}

impl Watch {
    fn state(&self, n: &str) -> BTreeMap<String, String> {
        [
            ("event", "state".to_string()),
            ("v", "0.0.25".to_string()),
            ("m", "20".to_string()),
            ("gps", self.gps.to_string()),
            ("run", String::new()),
            ("hist", self.hist.clone()),
            ("del", String::new()),
            ("n", n.to_string()),
            ("p", "0".to_string()),
            ("live", "1".to_string()),
            ("police", "1".to_string()),
            ("presets", "5".to_string()),
            ("table", "1".to_string()),
            ("edit", "1".to_string()),
            ("shift", "1".to_string()),
            ("miss", link::DEFAULT_MISS.to_string()),
            ("tm", self.tm.to_string()),
            ("mt", "0".to_string()),
            ("mw", "0".to_string()),
            ("sn", self.sn.clone()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }

    /// One frame: the phone's new lines set off, those that arrive are
    /// taken and answered, and the answers that arrive go to the phone.
    fn frame(&mut self, at: usize) {
        for line in platform::take_sent() {
            if self.lose > 0 {
                self.lose -= 1;
            } else {
                self.to_watch.push_back((at + self.lag, line));
            }
        }
        if self.chatter > 0 && at.is_multiple_of(self.chatter) {
            self.to_phone.push_back((at + self.lag, self.state("")));
        }
        while self.to_watch.front().is_some_and(|(due, _)| *due <= at) {
            let (_, line) = self.to_watch.pop_front().unwrap();
            let json = line
                .trim()
                .trim_start_matches('\u{10}')
                .trim_start_matches("GB(")
                .trim_end_matches(')');
            let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
                continue;
            };
            let n = match v["t"].as_str() {
                Some("beeptest-set") => {
                    if let Some(tm) = v["tm"].as_u64() {
                        self.tm = tm as u32;
                    }
                    if let Some(gps) = v["gps"].as_bool() {
                        self.gps = gps;
                    }
                    if let Some(sn) = v["sn"].as_str() {
                        self.sn = sn.to_string();
                    }
                    String::new()
                }
                Some("beeptest-sync") => v["n"].as_str().unwrap_or_default().to_string(),
                _ => continue,
            };
            self.to_phone.push_back((at + self.lag, self.state(&n)));
        }
        while self.to_phone.front().is_some_and(|(due, _)| *due <= at) {
            let (_, extras) = self.to_phone.pop_front().unwrap();
            self.said.push(extras["tm"].parse().unwrap());
            platform::from_watch(&extras);
        }
    }
}

/// Whether the switch `name` shows on.
fn on(h: &Harness<'_, App>, name: &str) -> bool {
    h.get_by_label(name).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// The page and the pretend watch, a frame at a time.
struct Sim<'a> {
    h: Harness<'a, App>,
    watch: Watch,
    frame: usize,
}

impl Sim<'_> {
    fn run(&mut self, frames: usize) {
        for _ in 0..frames {
            self.h.run_steps(1);
            self.frame += 1;
            self.watch.frame(self.frame);
        }
    }

    fn tap(&mut self, name: &str) {
        self.h.get_by_label(name).click();
        self.run(4);
    }
}

#[test]
fn a_slow_watchs_answers_dont_replay_quick_taps() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let hist = store.watch_history().hist;
    let mut h = Harness::builder()
        .with_size([411.0, 2400.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);
    h.state_mut().open(Page::Settings);
    h.run_steps(5);
    platform::take_sent();
    let set = store.test_settings();
    let watch = Watch {
        tm: set.tm,
        gps: set.gps,
        sn: String::new(),
        hist: format!("{}:{}", hist.len, hist.crc),
        lag: 0,
        chatter: 0,
        lose: 0,
        to_watch: VecDeque::new(),
        to_phone: VecDeque::new(),
        said: Vec::new(),
    };
    let mut sim = Sim { h, watch, frame: 0 };
    // Treadmill on, so its switches are there.
    sim.tap("Treadmill");
    sim.run(10);
    let settled = |sim: &Sim, what: &str| {
        assert!(!store.test_settings_pending().1.any(), "{what}: pending");
        assert_eq!(sim.watch.tm, store.test_settings().tm, "{what}: the watch");
    };
    // An answer a fifteenth of a second to most of a second after the tap
    // (each way: `lag` frames), 2 to 5 taps 4 frames apart.
    for (lag, chatter) in [(1, 0), (4, 0), (11, 0), (4, 3), (11, 7)] {
        sim.watch.lag = lag;
        sim.watch.chatter = chatter;
        for taps in 2..=5 {
            for name in ["Fixed incline", "Shuttle beeps"] {
                let what = format!("{name}, {taps} taps, lag {lag}");
                settled(&sim, &what);
                sim.watch.said.clear();
                let was = on(&sim.h, name);
                for _ in 0..taps {
                    sim.tap(name);
                }
                let want = was ^ (taps % 2 == 1);
                for i in 0..(6 * lag + 20) {
                    let said = &sim.watch.said;
                    assert_eq!(on(&sim.h, name), want, "{what}: frame {i}, {said:?}");
                    sim.run(1);
                }
            }
        }
        // One switch after another: each stays as tapped.
        let names = ["Fixed incline", "Shuttle beeps", "Treadmill"];
        let what = format!("each in turn, lag {lag}");
        settled(&sim, &what);
        let mut want = names.map(|n| on(&sim.h, n));
        for i in [0, 1, 0, 1, 1, 0, 2] {
            sim.tap(names[i]);
            want[i] = !want[i];
        }
        for i in 0..(6 * lag + 20) {
            // (With Treadmill off, only its own switch is there.)
            assert_eq!(on(&sim.h, names[2]), want[2], "{what}: frame {i}");
            sim.run(1);
        }
        sim.tap("Treadmill");
        sim.run(6 * lag + 20);
        assert_eq!(names.map(|n| on(&sim.h, n)), [want[0], want[1], true]);
    }
    settled(&sim, "at the end");

    // A line in the middle lost: the last one's answer still settles it.
    sim.watch.lag = 4;
    sim.watch.chatter = 0;
    let was = on(&sim.h, "Shuttle beeps");
    sim.tap("Shuttle beeps");
    sim.watch.lose = 1;
    sim.tap("Shuttle beeps");
    sim.tap("Shuttle beeps");
    for _ in 0..40 {
        sim.run(1);
        assert_eq!(on(&sim.h, "Shuttle beeps"), !was);
    }
    settled(&sim, "after a line in the middle was lost");

    // The last tap's line lost: the phone's stands, and the watch's next
    // `state` (unasked, without it) has it sent again.
    sim.tap("Shuttle beeps");
    sim.tap("Shuttle beeps");
    sim.watch.lose = 1;
    sim.tap("Shuttle beeps");
    sim.run(40);
    assert_eq!(on(&sim.h, "Shuttle beeps"), was);
    assert!(store.test_settings_pending().1.tm, "not on the watch yet");
    sim.watch.chatter = 5;
    for _ in 0..60 {
        sim.run(1);
        assert_eq!(on(&sim.h, "Shuttle beeps"), was);
    }
    assert_eq!(sim.watch.lose, 0);

    // A line lost and a later one, of another setting, taken: the lost
    // one goes again, and the watch's old value doesn't come back.
    sim.watch.chatter = 0;
    let gps = sim.watch.gps;
    sim.watch.lose = 1;
    sim.tap("Shuttle beeps");
    platform::dispatch(sync::Input::SetTest {
        m: None,
        p: None,
        gps: Some(!gps),
        beep: None,
    });
    sim.run(4);
    for _ in 0..60 {
        sim.run(1);
        assert_eq!(on(&sim.h, "Shuttle beeps"), !was);
    }
    assert_eq!(sim.watch.gps, !gps);
    settled(&sim, "after the lost line went again");
}
