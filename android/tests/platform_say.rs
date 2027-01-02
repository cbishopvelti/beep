//! What the phone says at each new level, through `platform::dispatch` as
//! the UI and the watch drive it: a test on the watch followed just before
//! its level 2, the UI's frames, and what `platform::say` was given read
//! back (`platform::take_said`), after the level's beeps. With Settings'
//! "Say at each new level" all on, the level, its speed and the heart rate
//! over level 1; with one off, the rest; all off (and Say each target and
//! new PB), nothing, and no voice got ready for the test. A file of its own: the process has one store
//! and one engine (`platform::open`).

use beep_android::platform;
use beep_android::run::{self, Cue};
use beep_android::store::Say;
use beep_android::sync::Input;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

fn extras(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The watch's `live` for its test `f` on 20 m with the standard speeds,
/// `t` s in, with a heart rate.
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

/// The watch's `live` saying `f` was cancelled.
fn cancelled(f: &str) {
    platform::from_watch(&extras(&[
        ("event", "live"),
        ("st", "idle"),
        ("f", f),
        ("end", "cancelled"),
    ]));
}

/// The watch's test `f` followed from 62.6 s in (level 2 starts at 63 s
/// on 20 m) with heart rate `bpm`, the UI's frames until level 2 has
/// begun: the beeps played, what was said, and whether the voice was got
/// ready as it started.
fn level_two(f: &str, bpm: u32) -> (Vec<Cue>, Vec<String>, bool) {
    platform::take_beeps();
    platform::take_said();
    live_run(f, 62.6, bpm);
    assert!(platform::test_active());
    let ready = platform::voice_ready();
    let start = Instant::now();
    let mut beeps = Vec::new();
    while start.elapsed() < Duration::from_millis(900) {
        platform::dispatch(Input::Test(run::Input::Frame));
        beeps.extend(platform::take_beeps());
        std::thread::sleep(Duration::from_millis(10));
    }
    let said = platform::take_said();
    cancelled(f);
    assert!(!platform::test_active());
    assert!(!platform::voice_ready(), "let go after the test");
    (beeps, said, ready)
}

#[test]
fn a_new_level_is_said_as_settings_have_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = platform::open(dir.path()).unwrap();
    let all = Say::default();
    assert_eq!(store.test_settings().say, all);

    // All on: the level, its speed (9.0, said without ".0") and the heart
    // rate, after the level's beeps.
    let (beeps, said, ready) = level_two("beeptest.1781344800.csv", 152);
    assert_eq!(beeps, [Cue::Level]);
    assert_eq!(said, ["Level 2. 9 kilometres an hour. Heart rate 152."]);
    assert!(ready, "the voice got ready as the test began");

    // Its speed off.
    platform::dispatch(Input::SetSay(Say {
        speed: false,
        ..all
    }));
    let (_, said, ready) = level_two("beeptest.1781344900.csv", 141);
    assert_eq!(said, ["Level 2. Heart rate 141."]);
    assert!(ready);

    // No heart rate from the watch: the rest.
    platform::dispatch(Input::SetSay(all));
    let (_, said, _) = level_two("beeptest.1781345000.csv", 0);
    assert_eq!(said, ["Level 2. 9 kilometres an hour."]);

    // With Beep on the phone off, still said: the watch may be buzzing.
    platform::dispatch(Input::SetTest {
        m: None,
        p: None,
        gps: None,
        beep: Some(false),
    });
    let (beeps, said, _) = level_two("beeptest.1781345100.csv", 130);
    assert_eq!(beeps, []);
    assert_eq!(said, ["Level 2. 9 kilometres an hour. Heart rate 130."]);

    // All off, and Say each target and new PB: nothing said, and no voice
    // got ready (with that one on it is: a personal best may be passed).
    let off = Say {
        level: false,
        speed: false,
        bpm: false,
        role: false,
        coach: false,
    };
    platform::dispatch(Input::SetSay(off));
    assert_eq!(store.test_settings().say, off);
    let (_, said, ready) = level_two("beeptest.1781345200.csv", 130);
    assert_eq!(said, Vec::<String>::new());
    assert!(!ready);
}
