//! The phone's test through `platform::dispatch`, as the UI drives it: the
//! cues it plays (only with "Beep on the phone" on), the screen kept on
//! while it counts down or runs, and the frames the UI gives it. A file of
//! its own: the process has one store and one engine (`platform::open`).

use beep_android::platform;
use beep_android::run::{self, Cue, Phase, WatchLine};
use beep_android::sync::Input;
use beep_android::ui::App;
use egui_kittest::Harness;

fn snapshot() -> run::Snapshot {
    let store = platform::store().unwrap();
    platform::test_snapshot(&store.watch_state(), &store.test_settings())
}

#[test]
fn a_test_beeps_keeps_the_screen_on_and_gets_frames() {
    let dir = tempfile::tempdir().unwrap();
    let store = platform::open(dir.path()).unwrap();
    let mut harness = Harness::builder()
        .with_size([411.0, 900.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);
    platform::take_sent();
    platform::take_beeps();
    assert!(!platform::test_active());
    assert_eq!(snapshot().phase, Phase::Ready);
    // No watch heard: the phone would run it alone.
    assert_eq!(snapshot().watch, WatchLine::NotConnected);

    // Start: the countdown's first tick at once, and the screen stays on.
    platform::dispatch(Input::Test(run::Input::Start));
    assert!(platform::test_active());
    assert!(platform::screen_kept_on());
    assert_eq!(platform::take_beeps(), [Cue::Tick]);
    // Nothing for a watch that hasn't said it has the live link.
    assert!(
        platform::take_sent()
            .iter()
            .all(|l| !l.contains("beeptest-")),
        "nothing to the watch"
    );
    // The UI gives it frames while it runs.
    harness.run_steps(5);
    let s = snapshot();
    assert_eq!(s.phase, Phase::Countdown);
    assert!(s.t < 0.0 && s.t > -run::COUNTDOWN_S, "{}", s.t);
    // Cancelled: no result, the screen may go off.
    platform::dispatch(Input::Test(run::Input::Stop { cancel: true }));
    assert!(!platform::test_active());
    assert!(!platform::screen_kept_on());
    assert_eq!(snapshot().phase, Phase::Ready);
    assert!(store.results().is_empty());

    // With "Beep on the phone" off: silent, the screen still kept on.
    platform::dispatch(Input::SetTest {
        m: None,
        p: None,
        gps: None,
        beep: Some(false),
    });
    assert!(!store.test_settings().beep);
    platform::dispatch(Input::Test(run::Input::Start));
    harness.run_steps(5);
    assert!(platform::screen_kept_on());
    assert_eq!(platform::take_beeps(), []);
    platform::dispatch(Input::Test(run::Input::Stop { cancel: true }));
    assert!(!platform::screen_kept_on());

    // The app kept running while a test is on (so that swiping it away
    // stops it), and closing it stops the test: kept as the phone's result.
    assert!(!platform::kept_running());
    platform::closing();
    assert!(store.results().is_empty(), "no test: nothing");
    platform::dispatch(Input::Test(run::Input::Start));
    assert!(platform::kept_running());
    std::thread::sleep(std::time::Duration::from_millis(3100));
    platform::closing();
    assert!(!platform::test_active());
    assert!(!platform::kept_running() && !platform::screen_kept_on());
    assert_eq!(store.results().len(), 1);
    assert_eq!(platform::take_beeps(), [], "nothing played as it closes");
}

/// The test's clock goes on with time (on Linux and Android it's
/// `CLOCK_BOOTTIME`, which also counts the time the phone was asleep).
#[test]
fn the_tests_clock_goes_on_with_time() {
    let a = platform::mono_s();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let b = platform::mono_s();
    assert!(b - a >= 0.049 && b - a < 2.0, "{a} {b}");
}
