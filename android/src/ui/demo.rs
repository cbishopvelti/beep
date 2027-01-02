//! Believable demo data, for looking at the pages without a phone or a
//! watch: the desktop app's `--demo` (see `src/bin/desktop.rs`) and the UI
//! tests. Never called on the phone.
//!
//! [`fill`] writes, through the store's own calls, a dozen results over the
//! last five months on both courses (two of them on the faster speeds,
//! 8.5, 9.5, 10.0... km/h), getting better, each with a heart rate log a
//! line a second as the watch's `lib.js` writes it (heart rate rising
//! through the levels, a few low-confidence readings, one test with GPS
//! speed), the newest one's log still arriving, and an old one the watch
//! had no log for; what the watch last said (version, 20 m, GPS off, the
//! standard speeds, optionally a test running) and when it was heard from
//! and synced.

use crate::health::{self, Link};
use crate::link::Hist;
use crate::store::{Entry, Store, WatchState};
use crate::tables::{self, Prog};
use std::io;
use std::path::Path;

/// What's in the demo: (days ago, course, speed progression, shuttles
/// completed in all, with GPS). Oldest first.
const TESTS: [(i64, u32, Prog, u32, bool); 12] = [
    (150, 20, STD, 52, false),
    (136, 20, STD, 55, false),
    (121, 15, STD, 64, false),
    (107, 20, STD, 58, false),
    (93, 20, STD, 57, false),
    (80, 15, STD, 70, false),
    (66, 20, STD, 63, true),
    (52, 20, FAST, 58, false),
    (38, 15, STD, 75, false),
    (24, 20, FAST, 62, false),
    (10, 20, STD, 73, false),
    (1, 15, STD, 79, false),
];
const STD: Prog = Prog::STANDARD;
/// 8.5, 9.5, 10.0... km/h.
const FAST: Prog = Prog::Preset(2);

/// Which of [`TESTS`] the watch had no log for (`logend` -1).
const NO_LOG: usize = 1;
/// Which one's log is still arriving (half of it here).
const ARRIVING: usize = 11;

/// Adds tests that land on the demo's dots on the progress chart: another
/// 20 m one on the newest 20 m's, a police test on the newest of all (15
/// m), and two on the first of the faster ones, one of each type.
pub fn share_dots(store: &Store, now_s: i64) -> io::Result<()> {
    for (test, minutes, m, p, target) in [
        (10, 40, 20, STD, 73),
        (11, 30, 15, Prog::POLICE, 58),
        (7, 40, 20, FAST, 58),
        (7, 80, 20, STD, 59),
    ] {
        let day = now_s - TESTS[test].0 * 86_400;
        let start = day - day.rem_euclid(86_400) + 18 * 3600 + minutes * 60;
        let (log, mut entry) = test_log(start, m, p, target, false, 40 + minutes as u64);
        entry.f = crate::run::phone_log_name(start * 1000);
        store.add_phone_result(&entry, &log)?;
    }
    Ok(())
}

/// Adds tests on days of their own, on 20 m at the standard speeds:
/// `days` is a list of "days ago:shuttles completed", "0:66,3:70".
pub fn add_days(store: &Store, now_s: i64, days: &str) -> io::Result<()> {
    let tests = days.split(',').filter_map(|d| {
        let (ago, shuttles) = d.split_once(':')?;
        Some((ago.parse::<i64>().ok()?, shuttles.parse::<u32>().ok()?))
    });
    for (i, (ago, shuttles)) in tests.enumerate() {
        let start = now_s - ago * 86_400 - i as i64;
        let (log, mut entry) = test_log(start, 20, STD, shuttles, false, 90 + i as u64);
        entry.f = crate::run::phone_log_name(start * 1000);
        store.add_phone_result(&entry, &log)?;
    }
    Ok(())
}

/// A small deterministic noise, so the demo looks the same each time.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as f64) / f64::from(1u32 << 31)
    }
}

/// A believable heart rate `t` seconds into interval training `iv`, by a
/// maximum of `max`: it climbs over a hard part's first minute and a half to
/// about 92% of it, a little higher each interval, and drops over the
/// recovery to about 70%. (The warm-up before them brings it there.)
pub fn interval_bpm(iv: tables::Intervals, max: u32, t: f64) -> f64 {
    let max = f64::from(max);
    let (work, each) = (f64::from(iv.work), f64::from(iv.each()));
    let (mut bpm, mut at) = (max * 0.5, 0.0);
    let warm = f64::from(iv.warm);
    while at < t {
        let k = ((at - warm) / each).floor();
        let (want, tau) = if at < warm {
            (max * (0.6 + 0.1 * at / warm), 60.0)
        } else if at - warm - k * each < work {
            (max * (0.915 + 0.006 * k.min(4.0)), 42.0)
        } else {
            (max * (0.67 + 0.01 * k.min(4.0)), 50.0)
        };
        let dt = (t - at).min(1.0);
        bpm += (want - bpm) * (dt / tau);
        at += dt;
    }
    bpm + 1.4 * (t / 9.0).sin()
}

/// An interval session's log and entry, as [`test_log`]'s: `p` stopped `t`
/// seconds in.
pub fn interval_log(start_s: i64, p: Prog, max: u32, t_end: f64) -> Option<(String, Entry)> {
    let iv = p.intervals()?;
    let tz = -watch_offset_min(start_s);
    let mut text = format!("start,{},{tz},20,{p}\n", start_s * 1000);
    let (mut sum, mut n, mut high, mut t) = (0, 0, 0, 0.0);
    while t <= t_end {
        let at = tables::position(20, t, p);
        let bpm = interval_bpm(iv, max, t).round() as u32;
        (sum, n, high) = (sum + bpm, n + 1, high.max(bpm));
        text += &format!("{t:.1},{bpm},95,{},{},0.0\n", at.level, at.shuttle);
        t += 1.0;
    }
    let r = tables::result(20, &tables::position(20, t_end, p), p);
    let avg = sum / n.max(1);
    text += &format!("end,{t_end:.1},{},{},0,{high},{avg}\n", r.level, r.shuttle);
    let entry = Entry {
        f: format!("beeptest.{start_s}.csv"),
        t: start_s * 1000,
        m: 20,
        p,
        l: r.level,
        s: r.shuttle,
        d: 0,
        dur: t_end.round() as u32,
        max: high,
        avg,
        late: None,
        tm: 0,
    };
    Some((text, entry))
}

/// One test's log, as `lib.js` writes it (with the Speeds setting: the
/// start line ends with the progression `p`), and its history entry.
pub fn test_log(
    start_s: i64,
    m: u32,
    p: Prog,
    target: u32,
    gps: bool,
    seed: u64,
) -> (String, Entry) {
    let mut noise = Noise(seed);
    // When the target shuttle ends, and a little into the next.
    let mut t_end = 0.0;
    while tables::position(m, t_end, p).total < target {
        t_end += 0.5;
    }
    t_end += 2.0 + 3.0 * noise.next();
    let tz = -watch_offset_min(start_s);
    let mut text = format!("start,{},{tz},{m},{p}\n", start_s * 1000);
    let (mut hr_sum, mut hr_n, mut hr_max) = (0.0, 0u32, 0u32);
    let mut bpm: f64 = 88.0 + 6.0 * noise.next();
    let peak = 186.0 + 8.0 * noise.next();
    let mut low_left = 0;
    let mut t = 0.0;
    while t <= t_end {
        let at = tables::position(m, t, p);
        let into = ((t - at.shuttle_start) / (at.next_at - at.shuttle_start)).clamp(0.0, 1.0);
        let dist = f64::from(at.total * m) + into * f64::from(m);
        let want = (110.0 + 6.5 * f64::from(at.level) + t / 40.0).min(peak);
        bpm += (want - bpm) * 0.06 + (noise.next() - 0.5) * 3.0;
        // Now and then the sensor loses the wrist for a few seconds.
        if low_left == 0 && noise.next() < 0.015 {
            low_left = 3 + (noise.next() * 6.0) as u32;
        }
        let conf = if low_left > 0 {
            low_left -= 1;
            (10.0 + 30.0 * noise.next()).round()
        } else {
            (70.0 + 30.0 * noise.next()).round()
        };
        let read = bpm.round().max(0.0) as u32;
        hr_sum += f64::from(read);
        hr_n += 1;
        hr_max = hr_max.max(read);
        text += &format!("{t:.1},{read},{conf},{},{},{dist:.1}", at.level, at.shuttle);
        if gps {
            // Running up and down a 20 m line, slowing at each turn.
            let speed =
                tables::speed(at.level, p) * (0.75 + 0.35 * (into * std::f64::consts::PI).sin());
            let along = if at.total.is_multiple_of(2) {
                into
            } else {
                1.0 - into
            };
            let lat = 51.500_500 + along * 0.000_18;
            let lon = -0.120_900 + (noise.next() - 0.5) * 0.000_01;
            text += &format!(",{speed:.1},{lat:.6},{lon:.6}");
        }
        text.push('\n');
        t += 1.0;
    }
    let end = tables::position(m, t_end, p);
    let r = tables::result(m, &end, p);
    let avg = if hr_n > 0 {
        (hr_sum / f64::from(hr_n)).round() as u32
    } else {
        0
    };
    let d = end.total * m;
    text += &format!(
        "end,{t_end:.1},{},{},{d},{hr_max},{avg}\n",
        r.level, r.shuttle
    );
    let entry = Entry {
        f: format!("beeptest.{start_s}.csv"),
        t: start_s * 1000,
        m,
        p,
        l: r.level,
        s: r.shuttle,
        d,
        dur: t_end.round() as u32,
        max: hr_max,
        avg,
        late: None,
        tm: 0,
    };
    (text, entry)
}

/// The watch's `getTimezoneOffset()` for the phone's zone then: minutes
/// behind UTC.
fn watch_offset_min(unix: i64) -> i64 {
    i64::from(crate::watch_ble::utc_offset(unix)) / 60
}

/// The history the watch would send for `entries` (newest first), as
/// `JSON.stringify` writes it.
fn history_json(entries: &[Entry]) -> String {
    let list: Vec<serde_json::Value> = entries
        .iter()
        .map(|e| {
            serde_json::json!({
                "t": e.t, "m": e.m, "p": e.p.json(), "l": e.l, "s": e.s, "d": e.d,
                "dur": e.dur, "max": e.max, "avg": e.avg, "f": e.f,
            })
        })
        .collect();
    serde_json::Value::Array(list).to_string()
}

/// Fills the store in `dir` with the demo, as of `now_s`; with `running`, a
/// test is running on the watch. What was there is added to.
pub fn fill(dir: &Path, now_s: i64, running: bool) -> io::Result<()> {
    let store = Store::open(dir)?;
    let mut entries = Vec::new();
    let mut logs = Vec::new();
    for (i, &(days, m, p, target, gps)) in TESTS.iter().enumerate() {
        // Early evening, on the day.
        let day = now_s - days * 86_400;
        let start = day - day.rem_euclid(86_400) + 17 * 3600 + 1800 + (i as i64 * 7 * 60) % 3600
            - i64::from(crate::watch_ble::utc_offset(day));
        let start = start.min(now_s - 3600);
        let (text, entry) = test_log(start, m, p, target, gps, 7 + i as u64);
        logs.push((entry.f.clone(), text));
        entries.push(entry);
    }
    entries.reverse();
    logs.reverse();
    let json = history_json(&entries);
    store.merge_history(&entries, Hist::of(json.as_bytes()))?;
    let last = TESTS.len() - 1;
    for (i, (f, text)) in logs.iter().enumerate() {
        let i = last - i;
        if i == NO_LOG {
            store.set_no_log(f)?;
        } else if i == ARRIVING {
            store.drop_part(f)?;
            store.append_part(f, &text.as_bytes()[..text.len() / 2])?;
        } else {
            store.drop_part(f)?;
            store.append_part(f, text.as_bytes())?;
            store.finish_log(f)?;
        }
    }
    // The watch has the Beep Test this app carries.
    let version = crate::watch_app::carried().map_or("0.0.6", |c| c.version.as_str());
    store.save_watch_state(&WatchState {
        version: Some(version.into()),
        m: Some(20),
        gps: Some(false),
        p: Some(Prog::STANDARD),
        // The live link came with 0.0.7.
        live: crate::watch_app::newer(version, "0.0.6"),
        // The police test came with 0.0.8, and 8.5, 9.0, 9.5... with 0.0.9.
        presets: if crate::watch_app::newer(version, "0.0.8") {
            crate::tables::PRESETS
        } else if crate::watch_app::newer(version, "0.0.7") {
            crate::tables::POLICE + 1
        } else {
            crate::tables::CLASSIC_PRESETS
        },
        // Custom tables came with 0.0.10.
        table: crate::watch_app::newer(version, "0.0.9"),
        // Alternating levels, with 0.0.27; longer than a level, 0.0.32.
        alt: if crate::watch_app::newer(version, "0.0.31") {
            crate::tables::Alt::PCT.1
        } else if crate::watch_app::newer(version, "0.0.26") {
            crate::tables::Alt::PCT_AT_FIRST
        } else {
            0
        },
        // Interval training, with 0.0.37.
        iv: crate::watch_app::newer(version, "0.0.36"),
        // Edited scores, with 0.0.11.
        edit: crate::watch_app::newer(version, "0.0.10"),
        // Moving a test's start to the phone's, with 0.0.14.
        shift: crate::watch_app::newer(version, "0.0.13"),
        pause: true,
        // Turn detection (Auto stop), with 0.0.15.
        miss: crate::watch_app::newer(version, "0.0.14").then_some(crate::link::DEFAULT_MISS),
        run: running.then(|| format!("beeptest.{}.csv", now_s - 95)),
        // Saying which of the phone's changes it has taken, with 0.0.25.
        sn: crate::watch_app::newer(version, "0.0.24").then(String::new),
        // Its battery, with 0.0.30.
        battery: crate::watch_app::newer(version, "0.0.29").then_some(crate::link::Battery {
            percent: 82,
            charging: false,
        }),
        heard: Some(now_s - 240),
        // Treadmill mode, with 0.0.16.
        tm: crate::watch_app::newer(version, "0.0.15").then_some(crate::link::DEFAULT_TM),
        // How Auto stop counts, with 0.0.17.
        mt: crate::watch_app::newer(version, "0.0.16").then_some(false),
        mw: crate::watch_app::newer(version, "0.0.16").then_some(false),
        // The countdown, with 0.0.29.
        cd: crate::watch_app::newer(version, "0.0.28").then_some(crate::link::COUNTDOWN),
    })?;
    health::seen(dir, Link::Watch, now_s - 240);
    health::seen(dir, Link::Synced, now_s - 26 * 3600);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beeplog;
    use crate::store::LogState;

    #[test]
    fn a_demo_log_reads_as_the_watch_s_would() {
        let (text, entry) = test_log(1_790_000_000, 20, STD, 63, true, 3);
        let log = beeplog::parse(&text);
        let end = log.end.expect("an end line");
        assert_eq!(
            (end.level, end.shuttle),
            (f64::from(entry.l), f64::from(entry.s))
        );
        assert_eq!(entry.total_shuttles(), 63);
        assert_eq!(end.dist, f64::from(entry.d));
        assert!(log.samples.len() as u32 >= entry.dur - 1);
        assert!(log.samples.iter().all(|s| !s.gps_speed.is_nan()));
        assert!(beeplog::to_tcx(&log, 50.0).is_ok());
        let rows = beeplog::level_rows(&log, 0.0);
        assert!(rows.last().unwrap().level >= entry.l);
        assert!(entry.max > entry.avg && entry.avg > 100, "{entry:?}");
        // On other speeds: its own tables, and the start line says which.
        let (text, entry) = test_log(1_790_000_000, 15, Prog::Preset(1), 63, false, 3);
        assert!(text.starts_with("start,1790000000000,"));
        assert!(text.lines().next().unwrap().ends_with(",15,1"));
        assert_eq!((entry.p, entry.total_shuttles()), (Prog::Preset(1), 63));
        assert_eq!(beeplog::parse(&text).progression, Prog::Preset(1));
        // Any course, custom speeds: the start line has their text form.
        let custom = Prog::custom(8.5, 0.25).unwrap();
        let (text, entry) = test_log(1_790_000_000, 18, custom, 40, false, 3);
        assert!(text.lines().next().unwrap().ends_with(",18,8.5+0.25"));
        assert_eq!((entry.m, entry.p, entry.total_shuttles()), (18, custom, 40));
        assert_eq!(beeplog::parse(&text).progression, custom);
    }

    #[test]
    fn the_demo_fills_a_store() {
        let dir = tempfile::tempdir().unwrap();
        fill(dir.path(), 1_795_000_000, true).unwrap();
        let store = Store::open(dir.path()).unwrap();
        let results = store.results();
        assert_eq!(results.len(), 12);
        assert!(results.windows(2).all(|w| w[0].entry.t > w[1].entry.t));
        assert!(matches!(results[0].log, LogState::Partial(n) if n > 0));
        assert_eq!(results[10].log, LogState::NoLog);
        assert_eq!(
            results
                .iter()
                .filter(|r| r.log == LogState::Complete)
                .count(),
            10
        );
        // 20 m and 15 m on the standard speeds, and 20 m on the faster.
        assert_eq!(store.bests().len(), 3);
        assert_eq!(results.iter().filter(|r| r.entry.p == FAST).count(), 2);
        assert!(store.watch_state().run.is_some());
        // Filling again leaves it as it was.
        fill(dir.path(), 1_795_000_000, false).unwrap();
        assert_eq!(store.results().len(), 12);
        assert_eq!(store.watch_state().run, None);
    }
}
