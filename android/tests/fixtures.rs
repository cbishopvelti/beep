//! The files shared with the watch's tests (`tests/fixtures/` at the repo
//! root), as blink's `phone-line.txt`:
//!
//! - `phone-lines.txt` is one of each line the phone sends, exactly as
//!   `link` builds them. This test fails when the file is out of date;
//!   `BEEP_BLESS=1 cargo test --test fixtures` writes it again, and then
//!   the watch's tests (`tests/fixtures.test.js`) check the watch reads
//!   every line.
//! - `watch-lines.txt` is what the watch printed for a scripted exchange
//!   (the watch's tests make it, on the emulator): fed through `link` and
//!   the sync engine, it must leave the store with the results and logs
//!   the exchange carried. A watch whose engine has no speed progressions
//!   (before its Speeds setting) prints its states without `p`, and one
//!   with them with `p`: this test takes either, and checks the phone
//!   kept what the watch said. After the exchange, from the first `live`
//!   event or `state` with `live`, comes a test started from the phone:
//!   the watch's answers to `beeptest-live` and `beeptest-start` (18 m,
//!   custom speeds 8.5 +0.25, GPS), two `live` events while it runs and
//!   the one when it's saved. Fed to the phone's test as they would come,
//!   the phone must follow the watch's timeline.
//! - `update-watch.txt` is what the watch printed for an update from the
//!   phone that lost lines 3 and 10 and corrupted line 20 (the watch's
//!   `tests/update.test.js` makes it): fed to the updater, the first
//!   answer must bring exactly those lines and the end again, the second
//!   leave it installed. The update's own lines need no fixture: the
//!   watch's tests send `android/src/watch-app.json`, the file the app
//!   carries, as it is.

use beep_android::link::{self, Ended, HISTORY, Hist, Live, LiveRun, WatchEvent};
use beep_android::run::{self, Phase, WatchLine};
use beep_android::store::{Entry, LogState, Store, Tombstone};
use beep_android::sync::{Engine, Input, Progress};
use beep_android::tables::Prog;
use beep_android::watch_app::{self, CLEAR, CLEAR_MS, Update, Updater};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/fixtures")
        .join(name)
}

const A: &str = "beeptest.1781344800.csv";
const B: &str = "beeptest.1781258400.csv";
const C: &str = "beeptest.1781172000.csv";
const D: &str = "beeptest.1781085600.csv";
/// The `n` of the sync the phone sends in answer to the exchange's first
/// `state` (the time it handles it, as [`watch_lines_txt_leaves_the_exchanges_results_stored`]
/// runs it): the exchange's own sync carries it (`tests/fixtures.test.js`
/// `N`), so the watch's answer echoes it.
const N: &str = "1781400000050";
/// The test started from the phone, after the exchange.
const T: &str = "beeptest.1781431200.csv";

/// The custom speeds the fixtures use: 8.5 km/h, 0.25 more each level.
fn custom() -> Prog {
    Prog::custom(8.5, 0.25).unwrap()
}

/// One of each line, with the names the watch's fixture test has on the
/// watch (A, B and C; D deleted there).
fn phone_lines() -> String {
    [
        link::sync_line(&[], None),
        link::sync_line(&[C.to_string(), D.to_string()], Some(N)),
        link::get_line(HISTORY, 0),
        link::get_line(A, 0),
        link::get_line(B, 2000),
        link::get_line(C, 0),
        link::get_line(HISTORY, 100_000),
        link::set_line(Some(15), Some(true), None),
        link::set_line(Some(20), None, None),
        link::set_line(None, Some(false), None),
        link::set_line(None, None, None),
        link::set_line(None, None, Some(Prog::Preset(2))),
        link::set_line(Some(15), Some(true), Some(Prog::Preset(1))),
        link::set_line(Some(18), Some(false), Some(custom())),
        link::set_line(Some(40), None, Some(Prog::custom(10.0, 0.0).unwrap())),
        link::live_line(true),
        link::live_line(false),
        link::start_line(20, Prog::STANDARD, false, link::COUNTDOWN),
        link::start_line(18, custom(), true, link::COUNTDOWN),
        link::stop_line(false),
        link::stop_line(true),
    ]
    .concat()
}

#[test]
fn phone_lines_txt_is_what_the_phone_sends() {
    let path = fixture("phone-lines.txt");
    let lines = phone_lines();
    assert!(
        lines
            .split('\n')
            .all(|l| l.is_empty() || (l.starts_with("\u{10}GB(") && l[1..].is_ascii())),
        "GB() lines, ASCII after the \\x10"
    );
    if std::env::var_os("BEEP_BLESS").is_some() {
        std::fs::write(&path, &lines).unwrap();
        eprintln!("wrote {}", path.display());
        return;
    }
    let on_file = std::fs::read_to_string(&path).unwrap_or_default();
    if on_file != lines {
        let i = lines
            .split('\n')
            .zip(on_file.split('\n').chain(std::iter::repeat("")))
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "tests/fixtures/phone-lines.txt is out of date (line {} differs: now {:?}, file has {:?}). \
             If the change is meant, run BEEP_BLESS=1 cargo test --test fixtures, then the watch's \
             tests (node tests/run.js tests/fixtures.test.js), which read it.",
            i + 1,
            lines.split('\n').nth(i),
            on_file.split('\n').nth(i)
        );
    }
}

/// The watch's lines, as the phone would get them: each read off the
/// console ([`link::extras_from_line`]) and checked ([`link::parse_event`]).
/// The sync exchange, and the live part after it (from the first `live`
/// event or `state` with `live`).
fn watch_events() -> (Vec<Input>, Vec<Input>) {
    let all = all_watch_events();
    let live = all
        .iter()
        .position(|e| {
            matches!(
                e,
                Input::Watch(WatchEvent::Live(_))
                    | Input::Watch(WatchEvent::State(link::State { live: true, .. }))
            )
        })
        .unwrap_or(all.len());
    let (exchange, live) = all.split_at(live);
    (exchange.to_vec(), live.to_vec())
}

fn all_watch_events() -> Vec<Input> {
    let text = std::fs::read(fixture("watch-lines.txt")).expect("tests/fixtures/watch-lines.txt");
    let text: String = text.iter().map(|&b| char::from(b)).collect();
    text.lines()
        .map(|line| {
            let extras = link::extras_from_line(line)
                .unwrap_or_else(|| panic!("not a message for the phone: {line:.80}"));
            let event = link::parse_event(&extras)
                .unwrap_or_else(|why| panic!("refused ({why}): {line:.80}"));
            Input::Watch(event)
        })
        .collect()
}

/// The pieces of `f` in the watch's lines, in order, joined.
fn pieces_of(events: &[Input], f: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for e in events {
        if let Input::Watch(link::WatchEvent::Log(p)) = e
            && p.f == f
        {
            assert_eq!(p.at as usize, out.len(), "{f}'s pieces follow on");
            assert!(p.crc_ok(), "{f} at {}: the watch's CRC is zlib's", p.at);
            out.extend_from_slice(&p.d);
        }
    }
    out
}

#[test]
fn watch_lines_txt_leaves_the_exchanges_results_stored() {
    let (events, _) = watch_events();
    assert_eq!(events.len(), 21);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    // Before the exchange: the phone had C, and the user deleted it there.
    let c = Entry {
        f: C.into(),
        t: 1_781_172_000_000,
        m: 20,
        p: Prog::STANDARD,
        l: 1,
        s: 3,
        d: 60,
        dur: 30,
        max: 139,
        avg: 120,
    };
    store
        .merge_history(std::slice::from_ref(&c), Hist { len: 1, crc: 1 })
        .unwrap();
    assert!(store.delete(C).unwrap());

    let mut engine = Engine::new();
    let mut now = 1_781_400_000_000;
    let mut sent = Vec::new();
    // The app opens: the sync deleting C, as in the exchange.
    sent.extend(engine.handle(&store, Input::Opened, now).lines);
    assert_eq!(sent, vec![link::sync_line(&[C.into()], None)]);
    for event in events.iter().cloned() {
        now += 50;
        sent.extend(engine.handle(&store, event, now).lines);
    }
    // What the phone asked for along the way: C's delete again after the
    // first state (sent unasked, on connecting, so it says nothing about
    // C), with an n; the history after the second, which echoes it; then
    // A, then B.
    assert_eq!(
        sent[1..],
        [
            link::sync_line(&[C.into()], Some(N)),
            link::get_line(HISTORY, 0),
            link::get_line(A, 0),
            link::get_line(B, 0),
        ]
    );
    assert!(
        matches!(engine.progress(), Progress::Done { failed, .. } if failed.is_empty()),
        "{:?}",
        engine.progress()
    );

    let results = store.results();
    let names: Vec<&str> = results.iter().map(|r| r.entry.f.as_str()).collect();
    assert_eq!(names, vec![A, B]);
    assert_eq!(
        results[0].entry,
        Entry {
            f: A.into(),
            t: 1_781_344_800_000,
            m: 20,
            p: Prog::STANDARD,
            l: 7,
            s: 3,
            d: 1080,
            dur: 400,
            max: 139,
            avg: 120,
        }
    );
    // B ran on speed progression 1, its entry and log as an engine with
    // the Speeds setting writes them (A as one from before it: no p).
    assert_eq!(
        (
            results[1].entry.m,
            results[1].entry.p,
            results[1].entry.l,
            results[1].entry.s,
            results[1].entry.d
        ),
        (15, Prog::Preset(1), 3, 5, 360)
    );
    // The logs, byte for byte what the watch sent.
    for (f, len) in [(A, 9140), (B, 3363)] {
        assert_eq!(store.log_state(f), LogState::Complete, "{f}");
        let bytes = std::fs::read(store.log_path(f)).unwrap();
        assert_eq!(bytes.len(), len, "{f}");
        assert_eq!(bytes, pieces_of(&events, f), "{f}");
        assert_eq!(store.part_len(f), 0);
    }
    let a = store.log(A).unwrap();
    assert_eq!(
        (a.course, a.end.unwrap().level, a.end.unwrap().shuttle),
        (20.0, 7.0, 3.0)
    );
    let b = store.log(B).unwrap();
    assert_eq!(
        (a.progression, b.course, b.progression),
        (Prog::STANDARD, 15.0, Prog::Preset(1))
    );
    // C (deleted here, then gone from the watch's history) and D (deleted
    // on the watch) are tombstones, done.
    let tombstones = store.tombstones();
    assert_eq!(tombstones.get(C), Some(&Tombstone::Done));
    assert_eq!(tombstones.get(D), Some(&Tombstone::Done));
    assert_eq!(store.pending_deletes(), Vec::<String>::new());
    // The history as fetched, and the watch's settings as it last said.
    assert_eq!(
        store.watch_history().hist,
        Hist::parse("222:1581965620").unwrap()
    );
    assert_eq!(store.watch_history().listed, vec![A, B]);
    let w = store.watch_state();
    assert_eq!(
        (w.version.as_deref(), w.m, w.gps, w.run),
        (Some("0.0.6"), Some(15), Some(true), None)
    );
    // The speeds: the exchange sets p 1, which a watch without the Speeds
    // setting ignores (its states have no p), and one with it says.
    let ps: Vec<Option<Prog>> = events
        .iter()
        .filter_map(|e| match e {
            Input::Watch(link::WatchEvent::State(s)) => Some(s.p),
            _ => None,
        })
        .collect();
    if ps.iter().any(Option::is_some) {
        let [p0, p1] = [0, 1].map(|p| Some(Prog::Preset(p)));
        assert_eq!(ps, [p0, p0, p1]);
        assert_eq!(w.p, p1);
    } else {
        assert_eq!(ps, [None, None, None]);
        assert_eq!(w.p, None);
    }
    // Only the answer to the phone's sync echoes its n.
    let ns: Vec<Option<&str>> = events
        .iter()
        .filter_map(|e| match e {
            Input::Watch(link::WatchEvent::State(s)) => Some(s.n.as_deref()),
            _ => None,
        })
        .collect();
    assert_eq!(ns, [Some(""), Some(N), Some("")]);
}

/// `input` handled at `s` seconds (the monotonic clock and the wall
/// clock alike), the live link's lines (and `beeptest-set`'s) it sent kept
/// in `sent`; the watch's state and the test settings after.
fn go(
    engine: &mut Engine,
    store: &Store,
    sent: &mut Vec<String>,
    input: Input,
    s: f64,
) -> (
    beep_android::store::WatchState,
    beep_android::store::TestSettings,
) {
    let out = engine.handle(store, input, (s * 1000.0).round() as i64);
    sent.extend(out.lines.into_iter().filter(|l| {
        [
            "beeptest-live",
            "beeptest-start",
            "beeptest-stop",
            "beeptest-set",
        ]
        .iter()
        .any(|t| l.contains(t))
    }));
    (store.watch_state(), store.test_settings())
}

#[test]
fn watch_lines_txt_has_a_test_started_from_the_phone() {
    let (_, events) = watch_events();
    let watch: Vec<&WatchEvent> = events
        .iter()
        .map(|e| match e {
            Input::Watch(w) => w,
            _ => unreachable!(),
        })
        .collect();
    let run = |t: f64, bpm: u32, gs: Option<f64>| {
        WatchEvent::Live(Live::Run(LiveRun {
            f: T.into(),
            m: 18,
            p: custom(),
            gps: true,
            t,
            bpm,
            gs,
        }))
    };
    let states: Vec<&link::State> = watch
        .iter()
        .filter_map(|w| match w {
            WatchEvent::State(s) => Some(s),
            _ => None,
        })
        .collect();
    let lives: Vec<&WatchEvent> = watch
        .iter()
        .copied()
        .filter(|w| matches!(w, WatchEvent::Live(_)))
        .collect();
    // A watch with the live link says so, and its settings as the start
    // set them: any course, custom speeds.
    assert_eq!(states.len(), 2);
    assert!(states.iter().all(|s| s.live));
    assert_eq!(
        (states[0].m, states[0].p, states[0].run.as_deref()),
        (15, Some(Prog::Preset(1)), None)
    );
    assert_eq!(
        (
            states[1].m,
            states[1].gps,
            states[1].p,
            states[1].run.as_deref()
        ),
        (18, true, Some(custom()), Some(T))
    );
    assert_eq!(
        lives,
        [
            &WatchEvent::Live(Live::Idle { f: None, end: None }),
            &run(-2.31, 0, None),
            &run(83.07, 152, Some(11.3)),
            &WatchEvent::Live(Live::Idle {
                f: Some(T.into()),
                end: Some(Ended::Saved),
            }),
        ]
    );

    // Through the phone, as they would come: the Test page opens on a
    // watch with live, the settings change, Start; the watch's answers.
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut engine = Engine::new();
    let mut sent = Vec::new();
    let mut it = events.iter().cloned();
    go(&mut engine, &store, &mut sent, it.next().unwrap(), 1000.0);
    go(
        &mut engine,
        &store,
        &mut sent,
        Input::Test(run::Input::Page(true)),
        1000.0,
    );
    go(&mut engine, &store, &mut sent, it.next().unwrap(), 1000.05);
    go(
        &mut engine,
        &store,
        &mut sent,
        Input::SetTest {
            m: Some(18),
            p: Some(custom()),
            gps: Some(true),
            beep: None,
        },
        1000.1,
    );
    go(
        &mut engine,
        &store,
        &mut sent,
        Input::Test(run::Input::Start),
        1000.2,
    );
    // The state and the countdown's live, in the order the watch sent them.
    go(&mut engine, &store, &mut sent, it.next().unwrap(), 1000.3);
    go(&mut engine, &store, &mut sent, it.next().unwrap(), 1000.35);
    let (watch, settings) = go(&mut engine, &store, &mut sent, it.next().unwrap(), 1085.83);
    assert_eq!(
        sent,
        [
            link::live_line(true),
            link::set_line(Some(18), Some(true), Some(custom())),
            link::start_line(18, custom(), true, link::COUNTDOWN),
            // Its repeat, due with the first input 5 s on.
            link::live_line(true),
        ]
    );
    assert!(!store.test_settings_pending().1.any(), "the watch has them");
    assert!(watch.live);
    // The watch's timeline: started 2.31 s after the countdown's live came
    // (1002.66), the earliest estimate; then 83.17 s in.
    let snap = engine.test_snapshot(1085.83, &watch, &settings);
    assert_eq!(
        (snap.phase, snap.watch, snap.anchored, snap.from_phone),
        (Phase::Running, WatchLine::InStep, true, true)
    );
    assert!((snap.t - 83.17).abs() < 1e-6, "{}", snap.t);
    assert_eq!(
        (
            snap.m,
            snap.p,
            snap.level,
            snap.shuttle,
            snap.total,
            snap.dist
        ),
        (18, custom(), 2, 2, 10, 180)
    );
    assert_eq!(snap.speed, 8.75);
    assert_eq!((snap.bpm, snap.gps_speed), (Some(152), Some(11.3)));
    // Saved on the watch: done, its result to come through the sync.
    let (watch, settings) = go(&mut engine, &store, &mut sent, it.next().unwrap(), 1090.0);
    assert!(it.next().is_none());
    let snap = engine.test_snapshot(1090.0, &watch, &settings);
    assert_eq!(snap.phase, Phase::Done);
    let done = snap.result.unwrap();
    assert_eq!(
        (
            done.f.as_deref(),
            done.on_phone,
            done.completed,
            done.score.text()
        ),
        (Some(T), false, false, "2.3".to_string())
    );
    assert!(store.results().is_empty());
}

#[test]
fn update_watch_txt_asks_for_the_lost_lines_then_says_installed() {
    let text = std::fs::read_to_string(fixture("update-watch.txt"))
        .expect("tests/fixtures/update-watch.txt");
    let answers: Vec<link::Updated> = text
        .lines()
        .map(|line| {
            let extras = link::extras_from_line(line)
                .unwrap_or_else(|| panic!("not a message for the phone: {line:.80}"));
            match link::parse_event(&extras) {
                Ok(link::WatchEvent::Updated(u)) => u,
                other => panic!("not an update's answer ({other:?}): {line:.80}"),
            }
        })
        .collect();
    assert_eq!(answers.len(), 2);
    let payload = watch_app::carried().expect("the app carries the watch app");
    assert_eq!(
        answers[0].version, payload.version,
        "the fixture is about the version the app carries: run BEEP_BLESS=1 node tests/run.js \
         tests/update.test.js"
    );
    let mut up = Updater::new(payload.clone());
    let mut now = 1_781_400_000_000;
    assert_eq!(up.start(now, None).texts, [CLEAR]);
    now += CLEAR_MS;
    assert_eq!(up.tick(now).texts, [payload.text()]);
    now += 5000;
    let out = up.answer(&answers[0], now);
    assert_eq!(answers[0].resend, [3, 10, 20]);
    assert_eq!(out.texts, [payload.resend_text(&[3, 10, 20]).unwrap()]);
    let end = payload.lines.len() - 1;
    assert_eq!(
        out.texts[0],
        [3, 10, 20, end].map(|i| payload.lines[i].as_str()).concat(),
        "those three lines and the end, nothing else"
    );
    assert!(!out.sync);
    now += 3000;
    let out = up.answer(&answers[1], now);
    assert!(answers[1].ok);
    assert!(out.texts.is_empty());
    assert_eq!(
        up.status(),
        &Update::Installed {
            version: payload.version.clone()
        }
    );
    assert!(!up.in_flight());
}
