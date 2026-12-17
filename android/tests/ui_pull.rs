//! Pull down to sync, headlessly (`egui_kittest`, no pixels, at 60 frames
//! a second), on the demo data: pulled far enough down from the top of
//! Results or Watch and let go, it sends the watch the same
//! `beeptest-sync` Sync watch does (read back with `platform::take_sent`);
//! not after a short pull, on Settings, with the menu open, or while the
//! watch app is being updated (when Sync watch is off). A file of its own:
//! the process has one store, one engine and one updater.

use beep_android::link;
use beep_android::ui::{App, Back, Page};
use beep_android::{health, platform, ui};
use egui::{Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use std::collections::BTreeMap;

/// Pulls from `from` down by `dy` over 20 frames: whether the ring showed
/// "Release to sync" before it was let go. Then lets go.
fn pull(harness: &mut Harness<'_, App>, from: Pos2, dy: f32) -> bool {
    harness.drag_at(from);
    for i in 1..=20 {
        harness.hover_at(from + Vec2::new(0.0, dy * i as f32 / 20.0));
    }
    harness.step();
    let ready = harness.query_by_label("Release to sync").is_some();
    harness.drop_at(from + Vec2::new(0.0, dy));
    harness.run_steps(3);
    ready
}

/// What was sent since last asked is one sync, as Sync watch's.
fn synced() -> bool {
    platform::take_sent() == [link::sync_line(&[], None)]
}

/// The watch answers, with the history the phone has: the sync isn't
/// asking any more.
fn watch_answers() {
    let store = platform::store().unwrap();
    let extras: BTreeMap<String, String> = [
        ("event", "state"),
        ("v", "0.05"),
        ("m", "20"),
        ("gps", "false"),
        ("p", "0"),
        ("run", ""),
        ("hist", &store.watch_history().hist.to_string()),
        ("del", ""),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    platform::from_watch(&extras);
}

#[test]
fn pulling_down_from_the_top_syncs_where_sync_now_is_and_only_then() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let mut harness = Harness::builder()
        .with_size([411.0, 1200.0])
        .with_step_dt(1.0 / 60.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    // (The app opens on Test, which has no Sync watch.)
    harness.state_mut().open(Page::Results);
    harness.run_steps(3);
    watch_answers();
    harness.run_steps(3);
    platform::take_sent();
    let from = Pos2::new(200.0, 300.0);

    // A short pull shows how far, and doesn't sync.
    harness.drag_at(from);
    for i in 1..=10 {
        harness.hover_at(from + Vec2::new(0.0, 5.0 * i as f32));
    }
    harness.step();
    harness.get_by_label("Pull down to sync");
    harness.drop_at(from + Vec2::new(0.0, 50.0));
    harness.run_steps(3);
    assert!(harness.query_by_label("Pull down to sync").is_none());
    assert_eq!(platform::take_sent(), Vec::<String>::new());

    // Not with the menu open (and the menu stays).
    harness.state_mut().open_menu();
    harness.run_steps(60);
    assert!(!pull(&mut harness, from, 150.0));
    assert_eq!(harness.state().back_step(), Some(Back::Menu));
    assert!(harness.query_by_label("Syncing...").is_none());
    assert_eq!(platform::take_sent(), Vec::<String>::new());
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(60);

    // Not on Settings, which has no Sync watch.
    harness.state_mut().open(Page::Settings);
    harness.run_steps(3);
    assert!(!pull(&mut harness, from, 150.0));
    assert!(harness.query_by_label("Syncing...").is_none());
    assert_eq!(platform::take_sent(), Vec::<String>::new());

    // Not while the watch app is being updated: Sync watch is off then.
    harness.state_mut().open(Page::Status);
    harness.run_steps(3);
    platform::update_watch_app();
    harness.run_steps(3);
    platform::take_sent();
    assert!(!pull(&mut harness, from, 150.0));
    assert!(harness.query_by_label("Syncing...").is_none());
    assert_eq!(platform::take_sent(), Vec::<String>::new());
    // Stopped, the sync goes again by itself.
    platform::stop_watch_app_update();
    watch_answers();
    harness.run_steps(3);
    platform::take_sent();

    // On Watch: far enough down, let go, and it syncs.
    assert!(pull(&mut harness, from, 150.0));
    assert!(synced(), "Sync watch's line");
    harness.get_by_label("Syncing...");
    // Once the watch has answered and the ring has been seen, it goes.
    watch_answers();
    std::thread::sleep(std::time::Duration::from_millis(650));
    harness.run_steps(3);
    assert!(harness.query_by_label("Syncing...").is_none());
    platform::take_sent();

    // And on Results.
    harness.state_mut().open(Page::Results);
    harness.run_steps(3);
    assert!(pull(&mut harness, from, 150.0));
    assert!(synced(), "Sync watch's line");
    harness.get_by_label("Syncing...");
    // A second pull while it's still syncing doesn't sync again.
    assert!(!pull(&mut harness, from, 150.0));
    assert_eq!(platform::take_sent(), Vec::<String>::new());
}
