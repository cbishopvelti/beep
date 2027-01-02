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
//!   kept what the watch said. After the exchange (its first [`EXCHANGE`]
//!   lines) comes the live link, with only lines the phone sends: two
//!   tests started from the phone on 18 m with custom speeds 8.5 +0.25, the
//!   first cancelled just after its start, the second with GPS, stopped
//!   and saved, its result and log fetched. Each event must read back to
//!   the values the watch meant, and replayed through the engine with the
//!   phone's own inputs, the phone must send exactly the lines the watch's
//!   script sent, follow the watch's timeline and store the result. Last
//!   comes a score edited on the phone ([`edit_part`]): the watch's answer
//!   to the sync after it, and its history with the edit on A.
//! - `update-watch.txt` is what the watch printed for an update from the
//!   phone that lost lines 3 and 10 and corrupted line 20 (the watch's
//!   `tests/update.test.js` makes it): fed to the updater, the first
//!   answer must bring exactly those lines and the end again, the second
//!   leave it installed. The update's own lines need no fixture: the
//!   watch's tests send `android/src/watch-app.json`, the file the app
//!   carries, as it is.

use beep_android::link::{self, Ended, HISTORY, Hist, Live, LiveRun, State, WatchEvent};
use beep_android::run::{self, Phase, WatchLine};
use beep_android::store::{Edited, Entry, LogState, Store, Tombstone};
use beep_android::sync::{Engine, Input, Progress};
use beep_android::tables::{Intervals, Prog, Score};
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
/// How many of the watch's lines are the sync exchange; the live part
/// follows (`tests/fixtures.test.js` `exchange`).
const EXCHANGE: usize = 21;
/// The live part's tests, both started from the phone: the first cancelled
/// from the phone just after its start, the second stopped and saved.
const L1: &str = "beeptest.1781517603.csv";
const L2: &str = "beeptest.1781517608.csv";
/// The police part's test, run on the watch to its end.
const L3: &str = "beeptest.1781517622.csv";

/// The custom speeds the fixtures use: 8.5 km/h, 0.25 more each level.
fn custom() -> Prog {
    Prog::custom(8.5, 0.25).unwrap()
}

/// The custom tables of the watch's tests (`tests/helpers.js` `TABLES`):
/// three levels, and 21 with uneven shuttles and speeds off the 0.5 grid,
/// which the phone's lines carry; and the short one on 10 m the table part
/// of the watch's lines runs to its end.
const T3: &str = "t8.5x7;9x8;9.5x8";
const T21: &str = "t8.05x7;8.6x1;9.15x8;9.7x12;10.25x9;10.8x9;11.35x10;11.9x3;12.45x11;13x11;\
                   13.55x12;14.1x12;14.65x13;15.2x13;15.75x14;16.3x14;16.85x15;17.4x15;17.95x16;\
                   18.5x16;19.05x99";
const SHORT: &str = "t12x2;14.4x1;18x2";
/// The table part's test, on [`SHORT`], run to its end.
const L4: &str = "beeptest.1781518443.csv";
/// When the edit part's edit is made on the phone (Unix ms), after
/// everything before it: the `n` of the sync that goes with it is this
/// time ([`EDIT_N`]), which the watch's script sends.
const EDIT_AT: i64 = 1_781_600_000_000;
const EDIT_N: &str = "1781600000000";
/// The `sn` of the live part's three `beeptest-set`, the times the phone
/// makes those changes here (Unix ms), which the watch's script sends
/// (`tests/fixtures.test.js` `SN`), so its `state`s say them back: the two
/// before the tests started from the phone, and the table part's.
const SN: [&str; 3] = ["1781400011000", "1781400016300", "1781400014000"];

/// The edit part's score for A (recorded 7.3, 1080 m): 5.2, 680 m.
fn five_two() -> Score {
    Score {
        level: 5,
        shuttle: 2,
    }
}

fn table(text: &str) -> Prog {
    Prog::parse_text(text).unwrap_or_else(|| panic!("the phone reads {text}"))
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
        link::set_line(Some(15), Some(false), Some(Prog::POLICE)),
        link::set_line(Some(15), None, Some(Prog::POLICE_DOC)),
        link::set_line(Some(20), None, Some(Prog::Preset(4))),
        link::set_line(None, None, Some(Prog::Intervals(Intervals::default()))),
        link::set_line(Some(18), Some(false), Some(table(T21))),
        link::set_line(Some(20), None, Some(table(T3))),
        // Auto stop off, then after 3 late (the tests below run with it).
        link::miss_line(0),
        link::miss_line(3),
        // Treadmill on and off again (the tests below run off it).
        link::tm_line(link::TM_ON | link::DEFAULT_TM),
        // (Named, as each `beeptest-set` to a watch that says `sn` is.)
        link::tagged(&link::tm_line(link::DEFAULT_TM), "1781400000123"),
        // Auto stop warning only, in the whole test, then as at first.
        link::late_line(true, true),
        link::late_line(false, false),
        // The countdown (a start's own `cd` goes before it).
        link::cd_line(10),
        // A's score edited (it recorded 7.3: 5.2), and the edit taken off.
        link::edit_line(A, Some(five_two())),
        link::edit_line(A, None),
        // In an order the watch's test can follow: each stop ends the
        // test started just before (the first after its start, so it's
        // saved; the second in its countdown, cancelled).
        link::live_line(true),
        link::start_line(20, Prog::STANDARD, false, link::COUNTDOWN),
        link::stop_line(false),
        link::start_line(18, custom(), true, link::COUNTDOWN),
        // (Its start moved to the phone's, in its countdown.)
        link::shift_line(-0.08, 1),
        link::stop_line(true),
        // The police test, saved after its start; 8.5, 9.0, 9.5... on
        // 18 m, cancelled in its countdown.
        // (Paused twice as it starts: gone on with where it was paused, its
        // start moved, and then where it is by then.)
        link::start_line(15, Prog::POLICE, false, link::COUNTDOWN),
        link::pause_line(1, 0.5),
        link::resume_line(1, 0.1),
        link::pause_line(2, 0.6),
        link::resume_line(2, 0.0),
        link::stop_line(false),
        link::start_line(18, Prog::Preset(4), false, link::COUNTDOWN),
        link::stop_line(true),
        // A custom table of 21 levels on 18 m, saved after its start.
        link::start_line(18, table(T21), false, link::COUNTDOWN),
        link::stop_line(false),
        link::live_line(false),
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
/// The sync exchange (the first [`EXCHANGE`]), the live part after it, the
/// police part ([`police_part`]) and the table part ([`table_part`]).
fn watch_events() -> (Vec<Input>, Vec<Input>, Vec<Input>) {
    let (exchange, live, police, _) = watch_parts();
    (exchange, live, police)
}

/// [`watch_events`], with the table part last.
fn watch_parts() -> (Vec<Input>, Vec<Input>, Vec<Input>, Vec<Input>) {
    let (exchange, live, police, table, _) = watch_all_parts();
    (exchange, live, police, table)
}

/// The watch's lines, part by part: the exchange, then the live, police,
/// table and edit parts.
type Parts = (Vec<Input>, Vec<Input>, Vec<Input>, Vec<Input>, Vec<Input>);

/// [`watch_parts`], with the edit part after the table part.
fn watch_all_parts() -> Parts {
    let extras = watch_extras();
    let all: Vec<Input> = extras
        .iter()
        .map(|extras| {
            let event = link::parse_event(extras)
                .unwrap_or_else(|why| panic!("refused ({why}): {extras:?}"));
            Input::Watch(event)
        })
        .collect();
    assert!(all.len() > EXCHANGE, "a live part after the exchange");
    let (exchange, rest) = all.split_at(EXCHANGE);
    let (live, rest) = rest.split_at(police_part(&extras) - EXCHANGE);
    let (police, rest) = rest.split_at(table_part(&extras) - police_part(&extras));
    let (table, edit) = rest.split_at(edit_part(&extras) - table_part(&extras));
    (
        exchange.to_vec(),
        live.to_vec(),
        police.to_vec(),
        table.to_vec(),
        edit.to_vec(),
    )
}

/// Where the edit part of the watch's lines starts, after the table
/// part: the `state` answering the sync the phone sent after editing A's
/// score ([`EDIT_N`]), then the watch's history, with the edit on A.
fn edit_part(extras: &[std::collections::BTreeMap<String, String>]) -> usize {
    extras
        .iter()
        .position(|e| {
            e.get("event").map(String::as_str) == Some("state")
                && e.get("n").map(String::as_str) == Some(EDIT_N)
        })
        .expect("an edit part")
}

/// Where the police part of the watch's lines starts: the UK police 15 m
/// test set from the phone (the first `state` with `p` `"3"`), started from
/// it, run to its end on the watch with the Test page closed, and its
/// history and log fetched (`tests/fixtures.test.js` `exchange`).
fn police_part(extras: &[std::collections::BTreeMap<String, String>]) -> usize {
    extras
        .iter()
        .position(|e| {
            e.get("event").map(String::as_str) == Some("state")
                && e.get("p").map(String::as_str) == Some("3")
        })
        .expect("a police part")
}

/// Where the table part of the watch's lines starts, after the police
/// part: a custom table set from the phone (the first `state` whose `p` is
/// one, `"t..."`), a test on it started from the phone and run to its end
/// with the Test page open (`tests/fixtures.test.js` `exchange`).
fn table_part(extras: &[std::collections::BTreeMap<String, String>]) -> usize {
    extras
        .iter()
        .position(|e| {
            e.get("event").map(String::as_str) == Some("state")
                && e.get("p").is_some_and(|p| p.starts_with('t'))
        })
        .expect("a table part")
}

/// The extras of each of the watch's lines, as Gadgetbridge would give them.
fn watch_extras() -> Vec<std::collections::BTreeMap<String, String>> {
    let text = std::fs::read(fixture("watch-lines.txt")).expect("tests/fixtures/watch-lines.txt");
    let text: String = text.iter().map(|&b| char::from(b)).collect();
    text.lines()
        .map(|line| {
            link::extras_from_line(line)
                .unwrap_or_else(|| panic!("not a message for the phone: {line:.80}"))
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
    let (events, _, _) = watch_events();
    assert_eq!(events.len(), EXCHANGE);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut engine = Engine::new();
    let (_, sent) = run_exchange(&store, &mut engine, &events);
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
    check_exchange_stored(&store, &events);
    // Every state from a watch with the live link and all six presets
    // (the police test both ways, 8.5, 9.0, 9.5...), custom tables and edits, as
    // 0.0.11 on is.
    assert!(events.iter().all(|e| match e {
        Input::Watch(WatchEvent::State(s)) => s.live && s.presets == 6 && s.table && s.edit,
        _ => true,
    }));
}

/// The phone's side of the exchange: the phone had C and the user deleted
/// it there; the app opens (a sync deleting C) and the watch's lines come,
/// 50 ms apart. The time after the last, ms, and the lines sent.
fn run_exchange(store: &Store, engine: &mut Engine, events: &[Input]) -> (i64, Vec<String>) {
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
        late: None,
        tm: 0,
    };
    store
        .merge_history(std::slice::from_ref(&c), Hist { len: 1, crc: 1 })
        .unwrap();
    assert!(store.delete(C).unwrap());

    let mut now = 1_781_400_000_000;
    let mut sent = Vec::new();
    // The app opens: the sync deleting C, as in the exchange.
    sent.extend(engine.handle(store, Input::Opened, now).lines);
    assert_eq!(sent, vec![link::sync_line(&[C.into()], None)]);
    for event in events.iter().cloned() {
        now += 50;
        sent.extend(engine.handle(store, event, now).lines);
    }
    (now, sent)
}

/// What the exchange (`events`) left stored: A and B with their logs, C and
/// D tombstones, the watch's history and settings as it last said.
fn check_exchange_stored(store: &Store, events: &[Input]) {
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
            late: None,
            tm: 0,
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
        assert_eq!(bytes, pieces_of(events, f), "{f}");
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
        (w.version.as_deref(), w.m, w.gps, w.run, w.miss, w.tm),
        (
            Some("0.0.38"),
            Some(15),
            Some(true),
            None,
            Some(2),
            Some(link::DEFAULT_TM)
        )
    );
    assert_eq!((w.mt, w.mw), (Some(false), Some(false)));
    // The emulator's battery: empty, and on its charger.
    assert_eq!(
        w.battery,
        Some(link::Battery {
            percent: 0,
            charging: true
        })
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

#[test]
fn watch_lines_txt_live_events_are_read_as_the_watch_meant_them() {
    let extras = watch_extras();
    let (_, events, _) = watch_events();
    // Byte for byte, as the watch writes them: t with 2 decimals (negative
    // in the countdown), gs with 1 or none, p's text form, bpm a whole
    // number.
    for e in &extras[EXCHANGE..police_part(&extras)] {
        let x = |k: &str| e.get(k).map(String::as_str).unwrap_or("?");
        match x("event") {
            "live" if x("st") == "run" => {
                let t = x("t");
                let (whole, part) = t.trim_start_matches('-').split_once('.').unwrap();
                assert!(
                    !whole.is_empty()
                        && part.len() == 2
                        && t.bytes()
                            .all(|b| b == b'-' || b == b'.' || b.is_ascii_digit()),
                    "t {t}"
                );
                let gs = x("gs");
                assert!(
                    gs.is_empty() || gs.split_once('.').is_some_and(|(_, d)| d.len() == 1),
                    "gs {gs}"
                );
                assert_eq!((x("m"), x("p")), ("18", custom().text().as_str()));
                assert!(x("bpm").bytes().all(|b| b.is_ascii_digit()), "bpm");
                // sh only on the answer to a move: its n, and the move
                // with 2 decimals.
                assert!(matches!(x("sh"), "?" | "1:-0.08" | "1:-0.10"), "sh");
            }
            "live" => {
                // idle: only these
                let keys: Vec<&str> = e.keys().map(String::as_str).collect();
                assert_eq!(keys, ["end", "event", "f", "st"]);
            }
            "state" => assert_eq!(
                (x("live"), x("police"), x("presets"), x("p"), x("shift")),
                ("1", "1", "6", "8.5+0.25", "1")
            ),
            _ => {}
        }
    }
    assert_eq!(custom().text(), "8.5+0.25");

    let watch: Vec<&WatchEvent> = events
        .iter()
        .map(|e| match e {
            Input::Watch(w) => w,
            _ => unreachable!(),
        })
        .collect();
    type Said<'a> = (u32, bool, Option<Prog>, Option<&'a str>, bool);
    let states: Vec<Said> = watch
        .iter()
        .filter_map(|w| match w {
            WatchEvent::State(s) => Some((s.m, s.gps, s.p, s.run.as_deref(), s.live)),
            _ => None,
        })
        .collect();
    let c = Some(custom());
    assert_eq!(
        states,
        [
            // the set: any course, custom speeds
            (18, false, c, None, true),
            // the first test started, then cancelled
            (18, false, c, Some(L1), true),
            (18, false, c, None, true),
            // GPS on, the second test started, then saved
            (18, true, c, None, true),
            (18, true, c, Some(L2), true),
            (18, true, c, None, true),
        ]
    );
    let moved = |f: &str, gps: bool, t: f64, bpm: u32, gs: Option<f64>, d: f64| {
        Live::Run(LiveRun {
            mt: false,
            mw: false,
            f: f.into(),
            m: 18,
            p: custom(),
            gps,
            t,
            bpm,
            gs,
            sh: (d != 0.0).then_some((1, d)),
            miss: Some(2),
            late: None,
            tm: 0,
            ps: None,
        })
    };
    let run =
        |f: &str, gps: bool, t: f64, bpm: u32, gs: Option<f64>| moved(f, gps, t, bpm, gs, 0.0);
    let idle = |f: Option<&str>, end: Option<Ended>| Live::Idle {
        f: f.map(String::from),
        end,
    };
    let g = Some(11.3);
    let lives: Vec<&Live> = watch
        .iter()
        .filter_map(|w| match w {
            WatchEvent::Live(l) => Some(l),
            _ => None,
        })
        .collect();
    let want = [
        idle(None, None),
        run(L1, false, -3.0, 0, None),
        // the answer to the phone's move: the start 0.08 s sooner
        moved(L1, false, -2.77, 150, None, -0.08),
        run(L1, false, -1.77, 150, None),
        run(L1, false, -0.77, 150, None),
        run(L1, false, 0.0, 150, None),
        run(L1, false, 1.0, 150, None),
        idle(Some(L1), Some(Ended::Cancelled)),
        idle(None, None),
        // No heart rate until the sensor gives one, nor GPS speed: the
        // last test's aren't this one's.
        run(L2, true, -3.0, 0, None),
        // moved 0.1 s sooner
        moved(L2, true, -2.7, 162, g, -0.1),
        run(L2, true, -1.7, 162, g),
        run(L2, true, -0.7, 162, g),
        run(L2, true, 0.0, 162, g),
        run(L2, true, 1.0, 162, g),
        // the answer to the page's repeat, at once
        run(L2, true, 1.95, 162, g),
        run(L2, true, 2.0, 162, g),
        run(L2, true, 3.0, 171, g),
        run(L2, true, 4.0, 171, g),
        run(L2, true, 5.0, 171, g),
        run(L2, true, 6.0, 171, g),
        run(L2, true, 6.95, 171, g),
        run(L2, true, 7.0, 171, g),
        run(L2, true, 8.0, 171, g),
        idle(Some(L2), Some(Ended::Saved)),
    ];
    assert_eq!(lives, want.iter().collect::<Vec<_>>());
}

/// The phone, as `watch_lines_txt_has_tests_started_from_the_phone` drives
/// it: the engine and the store, the time (s, the monotonic clock and the
/// wall clock alike), and what it sent and played.
struct Phone<'a> {
    store: &'a Store,
    engine: Engine,
    sent: Vec<String>,
    cues: Vec<(f64, run::Cue)>,
}

impl Phone<'_> {
    fn go(&mut self, s: f64, input: Input) {
        let out = self
            .engine
            .handle(self.store, input, (s * 1000.0).round() as i64);
        self.sent.extend(out.lines);
        self.cues.extend(out.cues.into_iter().map(|c| (s, c)));
    }

    /// Frames every 50 ms from `from` to before `to`, as the Test page's.
    fn frames(&mut self, from: f64, to: f64) {
        let mut s = from;
        while s < to - 1e-9 {
            self.go(s, Input::Test(run::Input::Frame));
            s += 0.05;
        }
    }

    fn snap(&self, s: f64) -> run::Snapshot {
        self.engine
            .test_snapshot(s, &self.store.watch_state(), &self.store.test_settings())
    }

    fn take_cues(&mut self) -> Vec<run::Cue> {
        self.cues.drain(..).map(|(_, c)| c).collect()
    }
}

/// The live part through the phone, as it would come: after the exchange
/// (A and B stored), Settings set an 18 m course with custom speeds, the
/// Test page opens, Start; the phone keeps its own time and has the watch
/// move its start to it (`beeptest-shift`, answered); Cancel just after
/// the start; GPS turned on, Start
/// again, Stop & save 9 s in; the watch's result and log come through the
/// sync; the Test page closes. What the phone sends is exactly what the
/// watch's test sent the emulator for these lines.
#[test]
fn watch_lines_txt_has_tests_started_from_the_phone() {
    let (exchange, events, _) = watch_events();
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut engine = Engine::new();
    let (end_ms, _) = run_exchange(&store, &mut engine, &exchange);
    check_exchange_stored(&store, &exchange);
    let mut phone = Phone {
        store: &store,
        engine,
        sent: Vec::new(),
        cues: Vec::new(),
    };
    let p0 = (end_ms / 1000 + 10) as f64;
    let mut it = events.into_iter();
    let mut next = |phone: &mut Phone, at: f64| phone.go(p0 + at, it.next().unwrap());
    // The live part's events as numbered in watch-lines.txt (22 on).

    // Settings: 18 m, custom speeds, no GPS.
    phone.go(
        p0,
        Input::SetTest {
            m: Some(18),
            p: Some(custom()),
            gps: Some(false),
            beep: None,
        },
    );
    next(&mut phone, 0.05); // 22 state
    assert!(!store.test_settings_pending().1.any(), "the watch has them");
    phone.go(p0 + 0.10, Input::Test(run::Input::Page(true)));
    next(&mut phone, 0.15); // 23 live idle
    let snap = phone.snap(p0 + 0.15);
    assert_eq!(
        (snap.phase, snap.watch, snap.m, snap.p, snap.gps),
        (Phase::Ready, WatchLine::InStep, 18, custom(), false)
    );
    phone.go(p0 + 0.20, Input::Test(run::Input::Start));
    assert_eq!(
        phone.take_cues(),
        [run::Cue::Tick],
        "the countdown's first second"
    );
    assert_eq!(phone.snap(p0 + 0.25).watch, WatchLine::Joining);
    next(&mut phone, 0.30); // 24 state, L1 running
    // 25: the watch's first live 0.15 s after Start (it got the start 0.10
    // s on, so its own start is 3.30 s on; its live took 0.05 s). The
    // phone's time stays its own, the start 3.20 s on, and it asks the
    // watch to start 0.08 s sooner (half of what it can't tell apart).
    next(&mut phone, 0.35);
    let snap = phone.snap(p0 + 0.35);
    assert_eq!(
        (snap.phase, snap.watch, snap.anchored, snap.from_phone),
        (Phase::Countdown, WatchLine::InStep, true, true)
    );
    assert!((snap.t + 2.85).abs() < 1e-6, "{}", snap.t);
    // 26: the watch's answer (it moved its start, 3.22 s on now), then
    // 27-30, its live a second apart, each late by its own: none of them
    // moves the phone's time.
    let ts = [-2.77, -1.77, -0.77, 0.0, 1.0];
    let late = [0.05, 0.06, 0.02, 0.08, 0.05];
    let mut at = 0.35;
    for (t, d) in ts.iter().zip(late) {
        let recv = 3.22 + t + d;
        phone.frames(p0 + at + 0.05, p0 + recv);
        next(&mut phone, recv);
        at = recv;
        let snap = phone.snap(p0 + recv);
        assert!((snap.t - (recv - 3.20)).abs() < 1e-6, "{}", snap.t);
        assert_eq!(snap.watch, WatchLine::InStep);
    }
    let snap = phone.snap(p0 + 5.0);
    assert!((snap.t - (5.0 - 3.20)).abs() < 1e-6, "{}", snap.t);
    assert_eq!(
        (snap.phase, snap.bpm, snap.gps_speed),
        (Phase::Running, Some(150), None)
    );
    // the countdown's seconds and the start, each once
    assert_eq!(
        phone.take_cues(),
        [run::Cue::Tick, run::Cue::Tick, run::Cue::Level]
    );
    // Cancel, just under 2 s in; the page's repeat is due with it.
    phone.go(p0 + 5.10, Input::Test(run::Input::Stop { cancel: true }));
    assert_eq!(phone.snap(p0 + 5.10).phase, Phase::Ready);
    next(&mut phone, 5.15); // 31 state, none running
    next(&mut phone, 5.20); // 32 live idle L1 cancelled
    next(&mut phone, 5.25); // 33 live idle (the repeat's answer)
    assert_eq!(phone.snap(p0 + 5.25).phase, Phase::Ready);

    // GPS on, Start again.
    phone.go(
        p0 + 5.30,
        Input::SetTest {
            m: None,
            p: None,
            gps: Some(true),
            beep: None,
        },
    );
    next(&mut phone, 5.35); // 34 state, GPS on
    phone.go(p0 + 5.40, Input::Test(run::Input::Start));
    next(&mut phone, 5.50); // 35 state, L2 running
    // 36: the watch's first live 0.20 s after Start (its own start 8.55 s
    // on, 0.15 s after the phone's 8.40): the phone asks it to start 0.10
    // s sooner. 37: its answer; 38-50: its live from its moved start, 8.45
    // s on, each 0.05 s late; the page's repeats are due 10.10 and 15.10 s
    // on, answered at once (1.95 and 6.95).
    next(&mut phone, 5.60);
    let origin = 8.45;
    let mut at = 5.60;
    for t in [
        -2.7, -1.7, -0.7, 0.0, 1.0, 1.95, 2.0, 3.0, 4.0, 5.0, 6.0, 6.95, 7.0, 8.0,
    ] {
        let recv = origin + t + 0.05;
        phone.frames(p0 + at + 0.05, p0 + recv);
        next(&mut phone, recv);
        at = recv;
    }
    // (The phone's time is its own: its start 8.40 s on.)
    let snap = phone.snap(p0 + 8.40 + 8.1);
    assert_eq!(
        (snap.phase, snap.watch, snap.anchored, snap.gps),
        (Phase::Running, WatchLine::InStep, true, true)
    );
    assert!((snap.t - 8.1).abs() < 1e-6, "{}", snap.t);
    // 18 m at 8.5 km/h: 7.62 s a shuttle, the first done
    assert_eq!(
        (snap.level, snap.shuttle, snap.total, snap.dist, snap.speed),
        (1, 1, 1, 18, 8.5)
    );
    assert_eq!((snap.bpm, snap.gps_speed), (Some(171), Some(11.3)));
    let cues = phone.take_cues();
    assert_eq!(
        cues,
        [
            run::Cue::Tick,
            run::Cue::Tick,
            run::Cue::Tick,
            run::Cue::Level,
            run::Cue::Shuttle
        ]
    );
    // Stop & save, 9 s in (8.9 s on the watch, which gets it 0.15 s
    // on): done at once, the watch's result to come.
    phone.go(p0 + 17.20, Input::Test(run::Input::Stop { cancel: false }));
    let done = phone.snap(p0 + 17.20).result.unwrap();
    assert_eq!(
        (
            done.f.as_deref(),
            done.on_phone,
            done.completed,
            done.score.text(),
            done.dist
        ),
        (Some(L2), false, false, "1.1".to_string(), 18)
    );
    assert_eq!(phone.take_cues(), [run::Cue::End]);
    // 51 state (none running, a new history), 52 live idle L2 saved, then
    // the history and L2's log, asked for
    let mut at = 17.40;
    for _ in 51..=56 {
        next(&mut phone, at);
        at += 0.05;
    }
    assert_eq!(phone.snap(p0 + at).phase, Phase::Done);
    phone.go(p0 + at, Input::Test(run::Input::Page(false)));

    // Exactly the lines the watch's test sent the emulator, in order (and
    // nothing else).
    assert_eq!(
        phone.sent,
        [
            link::tagged(
                &link::set_line(Some(18), Some(false), Some(custom())),
                SN[0]
            ),
            link::live_line(true),
            link::start_line(18, custom(), false, link::COUNTDOWN),
            link::shift_line(-0.08, 1),
            link::stop_line(true),
            link::live_line(true),
            link::tagged(&link::set_line(None, Some(true), None), SN[1]),
            link::start_line(18, custom(), true, link::COUNTDOWN),
            link::shift_line(-0.1, 1),
            link::live_line(true),
            link::live_line(true),
            link::stop_line(false),
            link::get_line(HISTORY, 0),
            link::get_line(L2, 0),
            link::live_line(false),
        ]
    );
    // The watch's result, stored with its log; L1 never was.
    let results = store.results();
    let names: Vec<&str> = results.iter().map(|r| r.entry.f.as_str()).collect();
    assert_eq!(names, [L2, A, B]);
    let e = &results[0].entry;
    assert_eq!(
        (e.t, e.m, e.p, e.l, e.s, e.d, e.dur, e.max),
        (1_781_517_608_050, 18, custom(), 1, 1, 18, 9, 171)
    );
    assert!(!e.on_phone());
    assert_eq!(store.log_state(L2), LogState::Complete);
    let log = store.log(L2).unwrap();
    assert_eq!((log.course, log.progression), (18.0, custom()));
    let w = store.watch_state();
    assert_eq!(
        (w.m, w.gps, w.p, w.live),
        (Some(18), Some(true), Some(custom()), true)
    );
    let set = store.test_settings();
    assert_eq!((set.m, set.p, set.gps), (18, custom(), true));
    assert!(!store.test_settings_pending().1.any());
    assert!(it.next().is_none());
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

/// The police part of the watch's lines (after the exchange and the live
/// part, which the phone's sync engine takes as they come): the UK police
/// 15 m test set from the phone, started from it, run on the watch to its
/// end after level 17, its history and log fetched. Every event reads back
/// as the watch meant it, and the phone keeps the result (17.14, 2670 m, on
/// 15 m and progression 3) and its log, and that the watch has the police
/// test.
#[test]
fn watch_lines_txt_has_a_police_test_run_to_its_end() {
    let (exchange, live, police) = watch_events();
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut engine = Engine::new();
    let (mut now, _) = run_exchange(&store, &mut engine, &exchange);
    for e in live {
        now += 50;
        engine.handle(&store, e, now);
    }
    // What the watch said: its settings (15 m, the police test), the test
    // running, then over; one live, for its countdown.
    let watch: Vec<&WatchEvent> = police
        .iter()
        .map(|e| match e {
            Input::Watch(w) => w,
            _ => unreachable!(),
        })
        .collect();
    let states: Vec<&State> = watch
        .iter()
        .filter_map(|w| match w {
            WatchEvent::State(s) => Some(s),
            _ => None,
        })
        .collect();
    assert!(states.iter().all(|s| s.live && s.presets == 6 && s.table));
    let states: Vec<(u32, bool, Option<Prog>, Option<&str>)> = states
        .iter()
        .map(|s| (s.m, s.gps, s.p, s.run.as_deref()))
        .collect();
    let pol = Some(Prog::POLICE);
    assert_eq!(
        states,
        [
            (15, false, pol, None),
            (15, false, pol, Some(L3)),
            (15, false, pol, None),
        ]
    );
    let lives: Vec<&Live> = watch
        .iter()
        .filter_map(|w| match w {
            WatchEvent::Live(l) => Some(l),
            _ => None,
        })
        .collect();
    assert_eq!(
        lives,
        [&Live::Run(LiveRun {
            mt: false,
            mw: false,
            f: L3.into(),
            m: 15,
            p: Prog::POLICE,
            gps: false,
            t: -3.0,
            bpm: 0,
            gs: None,
            sh: None,
            miss: Some(2),
            late: None,
            tm: 0,
            ps: None,
        })]
    );
    // Through the phone's sync engine as they come: it asks for the new
    // history, then the police test's log, and keeps both.
    let mut sent = Vec::new();
    for e in police.iter().cloned() {
        now += 50;
        sent.extend(engine.handle(&store, e, now).lines);
    }
    assert_eq!(
        sent,
        [link::get_line(HISTORY, 0), link::get_line(L3, 0)],
        "the history, then the log"
    );
    let r = store.result(L3).expect("the police test's result");
    let e = &r.entry;
    assert_eq!(
        (e.m, e.p, e.l, e.s, e.d, e.dur),
        (15, Prog::POLICE, 17, 14, 2670, 813)
    );
    assert_eq!(e.total_shuttles(), 178);
    assert_eq!(store.log_state(L3), LogState::Complete);
    let log = store.log(L3).unwrap();
    assert_eq!((log.course, log.progression), (15.0, Prog::POLICE));
    let end = log.end.unwrap();
    assert_eq!((end.level, end.shuttle, end.dist), (17.0, 14.0, 2670.0));
    // Its own best: it compares only with police tests.
    assert_eq!(
        store
            .bests()
            .get(&(15, Prog::POLICE, 0))
            .map(|b| b.as_str()),
        Some(L3)
    );
    // (B, on 15 m too, stays the best of its own speeds: 3.5 to 13.12.)
    assert_eq!(
        store
            .bests()
            .get(&(15, Prog::Preset(1), 0))
            .map(|b| b.as_str()),
        Some(B)
    );
    let w = store.watch_state();
    assert_eq!((w.m, w.p, w.live, w.presets), (Some(15), pol, true, 6));
}

/// The table part of the watch's lines (after the police part): a watch
/// that says `table`, set from the phone to the custom table [`SHORT`] on
/// 10 m, the Test page opened, a test on it started from the phone and
/// run on the watch to its end after level 3 (12.5 s: 2 shuttles of 3 s,
/// 1 of 2.5 s, 2 of 2 s), its history and log fetched, the page closed.
/// Every event reads back as the watch meant it (the table in its one
/// form in `state`, `live`, the history and the log, the same string the
/// phone sends). Replayed through the phone with its own inputs, the
/// phone sends the lines the watch's script sent, follows the watch's
/// test level by level on the table's own times, ends it with the watch
/// and keeps the result (3.2, 50 m, on 10 m and the table) and its log.
#[test]
fn watch_lines_txt_has_a_table_test() {
    let (exchange, live, police, table_events) = watch_parts();
    let short = table(SHORT);
    assert_eq!(short.text(), SHORT);
    let extras = watch_extras();
    // As the watch writes them: p the table's text, as the phone sent it.
    for e in &extras[table_part(&extras)..] {
        let x = |k: &str| e.get(k).map(String::as_str).unwrap_or("?");
        match x("event") {
            "state" => assert_eq!(
                (x("live"), x("presets"), x("table"), x("m"), x("p")),
                ("1", "6", "1", "10", SHORT)
            ),
            "live" if x("st") == "run" => assert_eq!((x("m"), x("p")), ("10", SHORT)),
            _ => {}
        }
    }
    let watch: Vec<&WatchEvent> = table_events
        .iter()
        .map(|e| match e {
            Input::Watch(w) => w,
            _ => unreachable!(),
        })
        .collect();
    let states: Vec<&State> = watch
        .iter()
        .filter_map(|w| match w {
            WatchEvent::State(s) => Some(s),
            _ => None,
        })
        .collect();
    assert!(states.iter().all(|s| s.table && s.live && s.presets == 6));
    let states: Vec<(u32, bool, Option<Prog>, Option<&str>)> = states
        .iter()
        .map(|s| (s.m, s.gps, s.p, s.run.as_deref()))
        .collect();
    let t = Some(short);
    assert_eq!(
        states,
        [
            (10, false, t, None),
            (10, false, t, Some(L4)),
            (10, false, t, None),
        ]
    );
    let runs: Vec<(f64, u32)> = watch
        .iter()
        .filter_map(|w| match w {
            WatchEvent::Live(Live::Run(r)) => {
                assert_eq!((r.f.as_str(), r.m, r.p, r.gps), (L4, 10, short, false));
                Some((r.t, r.bpm))
            }
            _ => None,
        })
        .collect();
    let ts: Vec<f64> = runs.iter().map(|r| r.0).collect();
    assert_eq!(
        ts,
        [
            -3.0, -2.0, -1.0, 0.0, 1.0, 1.05, 2.0, 3.0, 4.0, 5.0, 5.1, 6.0, 7.0, 8.0, 9.0, 9.15,
            10.0, 11.0, 12.0
        ]
    );
    assert!(runs[1..].iter().all(|r| r.1 == 165), "{runs:?}");
    let idles: Vec<&WatchEvent> = watch
        .iter()
        .copied()
        .filter(|w| matches!(w, WatchEvent::Live(Live::Idle { .. })))
        .collect();
    assert_eq!(idles.len(), 3);
    assert!(matches!(
        idles[1],
        WatchEvent::Live(Live::Idle { f: Some(f), end: Some(Ended::Saved) }) if f == L4
    ));

    // Through the phone, after everything before.
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut engine = Engine::new();
    let (mut now, _) = run_exchange(&store, &mut engine, &exchange);
    for e in live.into_iter().chain(police) {
        now += 50;
        engine.handle(&store, e, now);
    }
    let mut phone = Phone {
        store: &store,
        engine,
        sent: Vec::new(),
        cues: Vec::new(),
    };
    let p0 = (now / 1000 + 10) as f64;
    let mut it = table_events.into_iter();
    let mut next = |phone: &mut Phone, at: f64| phone.go(p0 + at, it.next().unwrap());
    phone.go(
        p0,
        Input::SetTest {
            m: Some(10),
            p: Some(short),
            gps: Some(false),
            beep: None,
        },
    );
    next(&mut phone, 0.05); // state: the table set
    assert!(!store.test_settings_pending().1.any(), "the watch has it");
    phone.go(p0 + 0.10, Input::Test(run::Input::Page(true)));
    next(&mut phone, 0.15); // live idle
    let snap = phone.snap(p0 + 0.15);
    assert_eq!(
        (snap.phase, snap.watch, snap.m, snap.p, snap.gps),
        (Phase::Ready, WatchLine::InStep, 10, short, false)
    );
    phone.go(p0 + 0.20, Input::Test(run::Input::Start));
    next(&mut phone, 0.25); // state, L4 running
    // The watch's start 3.20 s on; each live 0.05 s late.
    let origin = 3.20;
    let mut at = 0.25;
    // Where the phone has the test a moment before each live: (t, level,
    // shuttles done in it, in all, metres, km/h), on the table's times.
    let want = |t: f64| -> (u32, u32, u32, u32, f64) {
        match t {
            t if t < 3.0 => (1, 0, 0, 0, 12.0),
            t if t < 6.0 => (1, 1, 1, 10, 12.0),
            t if t < 8.5 => (2, 0, 2, 20, 14.4),
            t if t < 10.5 => (3, 0, 3, 30, 18.0),
            _ => (3, 1, 4, 40, 18.0),
        }
    };
    for (t, _) in &runs {
        let recv = origin + t + 0.05;
        phone.frames(p0 + at + 0.05, p0 + recv);
        next(&mut phone, recv);
        at = recv;
        if *t > 0.0 {
            let s = phone.snap(p0 + recv);
            assert_eq!(
                (s.phase, s.watch, s.anchored),
                (Phase::Running, WatchLine::InStep, true),
                "at {t}"
            );
            // (The phone's own time: the live took 0.05 s to come.)
            assert!((s.t - (t + 0.05)).abs() < 1e-6, "{} at {t}", s.t);
            assert_eq!(
                (s.level, s.shuttle, s.total, s.dist, s.speed),
                want(*t),
                "at {t}"
            );
            assert_eq!(s.bpm, Some(165));
        }
    }
    // Its end after level 3, 12.5 s in, as the watch's: the phone has the
    // score from the table at once, and the watch's result comes after.
    phone.frames(p0 + at + 0.05, p0 + origin + 12.55);
    let done = phone.snap(p0 + origin + 12.55);
    assert_eq!(done.phase, Phase::Done);
    let r = done.result.unwrap();
    assert_eq!(
        (r.m, r.p, r.score.text(), r.dist, r.completed),
        (10, short, "3.2".to_string(), 50, true)
    );
    let mut at = origin + 12.60;
    // State (none running, the new history), live idle saved, the
    // answer to the script's last repeat, then the history and the log,
    // each a piece and its end.
    for _ in 0..7 {
        next(&mut phone, at);
        at += 0.05;
    }
    assert!(it.next().is_none());
    phone.go(p0 + at, Input::Test(run::Input::Page(false)));
    // The lines the watch's script sent, in order; the page's repeats of
    // live on come as the phone's own timer has them.
    let live_on = link::live_line(true);
    let repeats = phone.sent[2..].iter().filter(|l| **l == live_on).count();
    assert!(repeats >= 2, "{:?}", phone.sent);
    let sent: Vec<String> = phone
        .sent
        .iter()
        .enumerate()
        .filter(|(i, l)| *i < 2 || **l != live_on)
        .map(|(_, l)| l.clone())
        .collect();
    assert_eq!(
        sent,
        [
            link::tagged(&link::set_line(Some(10), Some(false), Some(short)), SN[2]),
            live_on.clone(),
            link::start_line(10, short, false, link::COUNTDOWN),
            link::get_line(HISTORY, 0),
            link::get_line(L4, 0),
            link::live_line(false),
        ]
    );
    // The watch's result, on the table, with its log.
    let res = store.result(L4).expect("the table test's result");
    let e = &res.entry;
    assert_eq!(
        (e.t, e.m, e.p, e.l, e.s, e.d, e.dur, e.max),
        (1_781_518_443_800, 10, short, 3, 2, 50, 13, 165)
    );
    assert_eq!(e.total_shuttles(), 5);
    assert_eq!(store.log_state(L4), LogState::Complete);
    let log = store.log(L4).unwrap();
    assert_eq!((log.course, log.progression), (10.0, short));
    let end = log.end.unwrap();
    assert_eq!((end.level, end.shuttle, end.dist), (3.0, 2.0, 50.0));
    assert_eq!(
        store.bests().get(&(10, short, 0)).map(|b| b.as_str()),
        Some(L4)
    );
    let w = store.watch_state();
    assert!(w.table && w.takes(10, short));
    assert_eq!((w.m, w.p), (Some(10), Some(short)));
    let (set, pending) = store.test_settings_pending();
    assert_eq!((set.m, set.p), (10, short));
    assert!(!pending.any());
}

/// The edit part of the watch's lines (after the table part): A's score
/// edited on the phone (it recorded 7.3, 1080 m: 5.2), the line and a sync
/// with [`EDIT_N`] sent, the watch's answer echoing it (a `state` whose
/// `hist` has the edit, from a watch that says `edit`), and its history
/// fetched, with A's entry carrying `el`, `es` and `ed` beside its
/// recorded `l`, `s` and `d`. Replayed through the phone after everything
/// before: it sends the edit and the sync, then asks for the history, and
/// ends with A's edited score settled (not pending), its recorded one
/// beside it. A phone from before the edits reads the same history with
/// A's recorded score, and nothing else in it changed.
#[test]
fn watch_lines_txt_has_a_score_edited_on_the_phone() {
    let (exchange, live, police, table_events, edit) = watch_all_parts();
    let extras = watch_extras();
    let states: Vec<&State> = edit
        .iter()
        .filter_map(|e| match e {
            Input::Watch(WatchEvent::State(s)) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(states.len(), 1, "the answer to the sync");
    assert!(states[0].edit && states[0].run.is_none());
    assert_eq!(states[0].n.as_deref(), Some(EDIT_N));
    let hist = states[0].hist;
    let history = pieces_of(&edit, HISTORY);
    assert_eq!(Hist::of(&history), hist, "the history its hist says");
    let edited = link::parse_history_edited(&history).unwrap();
    let names: Vec<&str> = edited.iter().map(|(e, _)| e.f.as_str()).collect();
    assert_eq!(names, [L4, L3, L2, A, B]);
    let (a, a_edit) = &edited[3];
    assert_eq!(
        (a.l, a.s, a.d),
        (7, 3, 1080),
        "A's recorded score, as it was"
    );
    assert_eq!(*a_edit, Some(five_two()));
    assert!(
        edited
            .iter()
            .filter(|(e, _)| e.f != A)
            .all(|(_, s)| s.is_none())
    );
    // The watch's own fields, as it writes them: el, es and ed (680 m).
    let text = String::from_utf8(history.clone()).unwrap();
    assert!(
        text.contains(&format!(
            r#""l":7,"s":3,"d":1080,"dur":400,"max":139,"avg":120,"f":"{A}","el":5,"es":2,"ed":680}}"#
        )),
        "{text}"
    );
    // A phone from before the edits reads every entry, A's as recorded.
    let old = link::parse_history(&history).unwrap();
    assert_eq!(
        old,
        edited.iter().map(|(e, _)| e.clone()).collect::<Vec<_>>()
    );
    assert!(
        extras[edit_part(&extras)..]
            .iter()
            .all(|e| e.get("event").map(String::as_str) != Some("state")
                || e.get("edit").map(String::as_str) == Some("1"))
    );

    // Through the phone, after everything before.
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let mut engine = Engine::new();
    let (mut now, _) = run_exchange(&store, &mut engine, &exchange);
    for e in live.into_iter().chain(police).chain(table_events) {
        now += 50;
        engine.handle(&store, e, now);
    }
    assert!(now < EDIT_AT);
    assert!(store.watch_state().edit, "the watch says it takes edits");
    let before = store.result(B).unwrap();
    let out = engine.handle(
        &store,
        Input::Edit {
            f: A.into(),
            score: Some(five_two()),
        },
        EDIT_AT,
    );
    assert_eq!(
        out.lines,
        [
            link::edit_line(A, Some(five_two())),
            link::sync_line(&[], Some(EDIT_N)),
        ]
    );
    assert_eq!(store.pending_edits(), [(A.to_string(), Some(five_two()))]);
    let mut sent = Vec::new();
    let mut now = EDIT_AT;
    for e in edit {
        now += 50;
        sent.extend(engine.handle(&store, e, now).lines);
    }
    assert_eq!(sent, [link::get_line(HISTORY, 0)]);
    assert!(
        matches!(engine.progress(), Progress::Done { failed, .. } if failed.is_empty()),
        "{:?}",
        engine.progress()
    );
    assert!(store.pending_edits().is_empty(), "the watch has it");
    let r = store.result(A).unwrap();
    assert_eq!((r.entry.l, r.entry.s, r.entry.d), (5, 2, 680));
    assert_eq!(
        r.edited,
        Some(Edited {
            score: Score {
                level: 7,
                shuttle: 3
            },
            d: 1080,
            pending: false,
        })
    );
    assert_eq!((r.entry.dur, r.entry.max, r.entry.avg), (400, 139, 120));
    assert_eq!(store.result(B).unwrap(), before);
    assert_eq!(store.watch_history().hist, hist);
    // The log as it was: its end line says what was recorded.
    let end = store.log(A).unwrap().end.unwrap();
    assert_eq!((end.level, end.shuttle, end.dist), (7.0, 3.0, 1080.0));
}

/// What the phone's `WatchReceiver` reads off Gadgetbridge's broadcast is
/// only the extras in [`link::EXTRAS`]: every line of the watch's reads the
/// same through it as whole (a `state`'s `police`, `presets` and `table`
/// too, or the phone would think the watch app can't run what it can).
#[test]
fn watch_lines_txt_reads_the_same_through_the_receivers_extras() {
    for extras in watch_extras() {
        let read: std::collections::BTreeMap<String, String> = extras
            .iter()
            .filter(|(k, _)| link::EXTRAS.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        assert_eq!(
            link::parse_event(&read),
            link::parse_event(&extras),
            "{extras:?}"
        );
    }
}
