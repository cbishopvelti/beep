//! What the phone says as a police role's standard is reached, through
//! `platform::dispatch` as the UI and the watch drive it: the watch's UK
//! police test followed just before 6.3 (PSU), the UI's frames, and what
//! `platform::say` was given read back (`platform::take_said`), after the
//! bell. With Police role levels on the rings and Say each role reached
//! on, "PSU level achieved."; with Say each role reached off, or the roles
//! off the rings, nothing (the bell still rings with the roles on). With
//! the roles on and Say at each new level all off, the voice is still got
//! ready for the test. A file of its own: the process has one store and
//! one engine (`platform::open`).

use beep_android::platform;
use beep_android::run::{self, Cue};
use beep_android::store::Say;
use beep_android::sync::Input;
use beep_android::tables::{self, Prog};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

fn extras(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The watch's `live` for its police test `f`, `t` s in.
fn live_run(f: &str, t: f64) {
    platform::from_watch(&extras(&[
        ("event", "live"),
        ("st", "run"),
        ("f", f),
        ("m", "15"),
        ("p", "3"),
        ("gps", "false"),
        ("t", &format!("{t:.2}")),
        ("bpm", "150"),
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

/// The watch's police test `f` followed from 0.4 s before 6.3 is
/// completed, the UI's frames until just after: the beeps played, what was
/// said, and whether the voice was got ready as it started.
fn psu(f: &str) -> (Vec<Cue>, Vec<String>, bool) {
    let at =
        tables::level_start(15, 6, Prog::POLICE) + 3.0 * tables::shuttle_time(15, 6, Prog::POLICE);
    platform::take_beeps();
    platform::take_said();
    live_run(f, at - 0.4);
    assert!(platform::test_active());
    let ready = platform::voice_ready();
    let start = Instant::now();
    let mut beeps = Vec::new();
    while start.elapsed() < Duration::from_millis(700) {
        platform::dispatch(Input::Test(run::Input::Frame));
        beeps.extend(platform::take_beeps());
        std::thread::sleep(Duration::from_millis(10));
    }
    let said = platform::take_said();
    cancelled(f);
    assert!(!platform::test_active());
    (beeps, said, ready)
}

#[test]
fn a_role_reached_is_said_as_settings_have_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = platform::open(dir.path()).unwrap();
    assert!(store.test_settings().say.role, "on at first");
    // The police test turns the roles on the rings on.
    platform::dispatch(Input::SetTest {
        m: Some(15),
        p: Some(Prog::POLICE),
        gps: None,
        beep: None,
    });
    assert!(store.test_settings().roles);

    // On: the bell in the shuttle's beep's place, then the roles said.
    let (beeps, said, ready) = psu("beeptest.1781344800.csv");
    assert_eq!(beeps, [Cue::Bell]);
    assert_eq!(said, ["PSU level achieved."]);
    assert!(ready);

    // Say at each new level all off: still said, and the voice got ready.
    let all = Say::default();
    platform::dispatch(Input::SetSay(Say {
        level: false,
        speed: false,
        bpm: false,
        ..all
    }));
    let (_, said, ready) = psu("beeptest.1781344900.csv");
    assert_eq!(said, ["PSU level achieved."]);
    assert!(ready, "the voice got ready for the roles alone");

    // Say each role reached off: the bell alone.
    platform::dispatch(Input::SetSay(Say { role: false, ..all }));
    assert!(!store.test_settings().say.role);
    let (beeps, said, _) = psu("beeptest.1781345000.csv");
    assert_eq!(beeps, [Cue::Bell]);
    assert_eq!(said, Vec::<String>::new());

    // Bell at each role's level off: the shuttle's beep, as ever.
    platform::dispatch(Input::SetBell(false));
    let (beeps, _, _) = psu("beeptest.1781345050.csv");
    assert_eq!(beeps, [Cue::Shuttle]);
    platform::dispatch(Input::SetBell(true));

    // On again, with the roles off the rings: neither.
    platform::dispatch(Input::SetSay(all));
    platform::dispatch(Input::SetRoles(false));
    let (beeps, said, _) = psu("beeptest.1781345100.csv");
    assert_eq!(beeps, [Cue::Shuttle]);
    assert_eq!(said, Vec::<String>::new());
}
