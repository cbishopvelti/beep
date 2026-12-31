//! Technical settings' Countdown (`egui_kittest`, no pixels, the demo data): 3 s at
//! first, stepped or typed from 1 to 60, sent to the watch as one
//! `beeptest-set`, and what the Test page then counts down from; a watch
//! app without it is told to update, and counts from 10 s at most. A file
//! of its own: the process has one store.

use beep_android::link;
use beep_android::run::{self, Phase};
use beep_android::store::WatchState;
use beep_android::sync::Input;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const BOX: &str = "Countdown, seconds";

/// Frames past the page's hold on a stepper's taps (0.7 s at 30 a second).
const HOLD: usize = 25;

fn harness(page: Page) -> Harness<'static, App> {
    let store = platform::store().unwrap();
    let mut h = Harness::builder()
        .with_size([411.0, 2400.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    h.run_steps(3);
    h.state_mut().open(page);
    h.run_steps(5);
    h
}

/// The lines sent, a `beeptest-set` without its `sn`.
fn sent(what: &str) -> Vec<String> {
    platform::take_sent()
        .into_iter()
        .filter(|l| l.contains(what))
        .map(|l| link::untagged(&l))
        .collect()
}

/// Types `text` into the box, then Done.
fn type_into(h: &mut Harness<'_, App>, text: &str) {
    let node = |h: &Harness<'_, App>, text: Option<&str>| {
        let node = h
            .get_all_by_label(BOX)
            .find(|n| n.value().is_some())
            .unwrap();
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

/// Start on the Test page: the `beeptest-start` sent, and the countdown's
/// number shown. Cancelled after.
fn start(shows: &str) -> Vec<String> {
    let mut h = harness(Page::Test);
    platform::take_sent();
    platform::dispatch(Input::Test(run::Input::Start));
    h.run_steps(2);
    let store = platform::store().unwrap();
    let s = platform::test_snapshot(&store.watch_state(), &store.test_settings());
    assert_eq!(s.phase, Phase::Countdown);
    h.get_by_label_contains(&format!("Get ready: {shows}"));
    let lines = sent("beeptest-start");
    platform::dispatch(Input::Test(run::Input::Stop { cancel: true }));
    lines
}

#[test]
fn the_countdown_is_set_and_used() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    assert_eq!(store.watch_state().cd, Some(3), "the demo's watch has it");

    let h = harness(Page::Settings);
    assert!(
        h.query_all_by_label(BOX).next().is_none(),
        "not on Settings"
    );
    drop(h);
    let mut h = harness(Page::Technical);
    let shown = |h: &Harness<'_, App>| h.get_all_by_label(BOX).find_map(|n| n.value()).unwrap();
    assert_eq!(shown(&h), "3");
    // Quick taps: shown at once, sent as one.
    platform::take_sent();
    for _ in 0..2 {
        h.get_by_label("Longer countdown").click();
        h.run_steps(3);
    }
    assert_eq!(shown(&h), "5");
    h.run_steps(HOLD);
    assert_eq!(sent("beeptest-set"), [link::cd_line(5)]);
    assert_eq!(store.test_settings().cd, 5);
    h.get_by_label_contains("The countdown: not on the watch yet");
    h.state_mut().open(Page::Settings);
    h.run_steps(5);
    assert!(
        h.query_all_by_label_contains("not on the watch yet")
            .next()
            .is_none(),
        "said on its own page alone"
    );
    h.state_mut().open(Page::Technical);
    h.run_steps(5);
    // Typed, within its range.
    type_into(&mut h, "99");
    assert_eq!(store.test_settings().cd, 60);
    let more = h.get_by_label("Longer countdown");
    assert!(more.accesskit_node().is_disabled());
    type_into(&mut h, "20");
    assert_eq!(store.test_settings().cd, 20);
    // Stepped, then the page left before the hold: sent as it's left.
    h.get_by_label("Longer countdown").click();
    h.run_steps(2);
    h.state_mut().open(Page::Test);
    h.run_steps(2);
    assert_eq!(store.test_settings().cd, 21);
    platform::dispatch(Input::SetCountdown(20));
    drop(h);
    let lines = start("20");
    assert!(
        lines.len() == 1 && lines[0].contains("\"cd\":20"),
        "{lines:?}"
    );

    // A watch app without it.
    store
        .save_watch_state(&WatchState {
            version: Some("0.0.27".into()),
            cd: None,
            ..store.watch_state()
        })
        .unwrap();
    // (The engine keeps what the watch last said: a change here has it
    // read again.)
    platform::dispatch(Input::SetCountdown(30));
    let h = harness(Page::Technical);
    h.get_by_label_contains("counts down 10 s at most");
    drop(h);
    let lines = start("10");
    assert!(
        lines.len() == 1 && lines[0].contains("\"cd\":10"),
        "{lines:?}"
    );
}
