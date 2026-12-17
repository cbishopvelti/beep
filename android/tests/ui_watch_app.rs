//! The Watch page's Watch app row and the update it sends
//! (`egui_kittest`, no pixels, on the demo data with a watch that has never
//! said which Beep Test it has): the button installs, the lines go as the
//! watch asks for them, the sync waits meanwhile and goes again after, a
//! test running on the watch turns the button off, a watch that says no
//! says why, Stop stops it, and a failure is over once the watch has the
//! version after all. What's sent is read back with `platform::take_sent`. A file
//! of its own: the process has one store and one updater.

use beep_android::link::{self, HISTORY};
use beep_android::store::WatchState;
use beep_android::sync::Input;
use beep_android::ui::{App, Page};
use beep_android::watch_app::{self, CLEAR};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

fn extras(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The watch says `state`, with `hist` (what the phone has, unless given)
/// and `run`.
fn watch_says(v: &str, hist: Option<&str>, run: &str) {
    let store = platform::store().unwrap();
    let have = store.watch_history().hist.to_string();
    platform::from_watch(&extras(&[
        ("event", "state"),
        ("v", v),
        ("m", "20"),
        ("gps", "false"),
        ("p", "0"),
        ("run", run),
        ("hist", hist.unwrap_or(&have)),
        ("del", ""),
        ("n", ""),
    ]));
}

/// The watch's answer to the update.
fn updated(ok: bool, resend: &str, why: &str) {
    let version = &watch_app::carried().unwrap().version;
    platform::from_watch(&extras(&[
        ("event", "updated"),
        ("ok", if ok { "true" } else { "false" }),
        ("resend", resend),
        ("why", why),
        ("version", version),
    ]));
}

fn disabled(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

#[test]
fn installing_beep_test_from_the_watch_page() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    // A watch with Beep Test from before 0.05: it has never said.
    store
        .save_watch_state(&WatchState {
            version: None,
            ..store.watch_state()
        })
        .unwrap();
    let payload = watch_app::carried().unwrap();
    let ours = payload.version.clone();
    let again = format!("Reinstall Beep Test {}", watch_app::shown(&ours));
    let mut harness = Harness::builder()
        .with_size([411.0, 1600.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);
    harness.state_mut().open(Page::Status);
    harness.run_steps(5);
    // The Watch box starts shut: open it.
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Watch")
        .click();
    harness.run_steps(3);
    platform::take_sent();

    // Not known: the row is open, with the button that installs it.
    harness.get_by_label("Not known yet");
    // This app's, with when it was made.
    harness.get_by_label_contains(&format!("Beep Test {ours} · "));
    harness
        .get_by_label(&format!("Install Beep Test {ours}"))
        .click();
    harness.run_steps(3);
    assert_eq!(platform::take_sent(), [CLEAR], "Ctrl-C first, on its own");
    harness.get_by_label("Updating...");
    harness.get_by_label(&format!("Sending {ours} to the watch..."));
    harness.get_by_label_contains("Keep this app open");
    assert!(
        harness
            .query_by_label(&format!("Install Beep Test {ours}"))
            .is_none(),
        "no button while it's on its way"
    );
    // The sync waits: Sync watch is off, and the sync's inputs send nothing.
    assert!(disabled(&harness, "Sync watch"));
    platform::dispatch(Input::SyncNow);
    platform::dispatch(Input::SetWatch {
        m: Some(15),
        gps: None,
        p: None,
    });
    assert_eq!(platform::take_sent(), Vec::<String>::new());

    // A moment later, all of it, in one send.
    std::thread::sleep(std::time::Duration::from_millis(
        watch_app::CLEAR_MS as u64 + 50,
    ));
    platform::dispatch(Input::Tick);
    assert_eq!(platform::take_sent(), [payload.text()]);

    // The watch asks for two lines again: those and the end go.
    updated(false, "3,10", "");
    assert_eq!(
        platform::take_sent(),
        [payload.resend_text(&[3, 10]).unwrap()]
    );
    harness.run_steps(3);
    harness.get_by_label("Sending 2 lines again (try 2 of 8)...");

    // A state from the watch meanwhile (a history that changed) is taken,
    // but the get it leads to waits.
    watch_says("0.03", Some("1:1"), "");
    assert_eq!(platform::take_sent(), Vec::<String>::new());

    // Installed: the row says so, and the sync's lines go again (the watch
    // says state by itself once its new boot code is up).
    updated(true, "", "");
    assert_eq!(platform::take_sent(), Vec::<String>::new());
    harness.run_steps(3);
    // The row shuts (nothing wrong): its summary says so, and open, so
    // does the update.
    harness.get_by_label(&format!("Beep Test {ours}, up to date"));
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Watch app")
        .click();
    harness.run_steps(3);
    harness.get_by_label(&format!("Installed {ours}"));
    assert!(!disabled(&harness, "Sync watch"));
    watch_says(&ours, Some("1:1"), "");
    assert_eq!(platform::take_sent(), [link::get_line(HISTORY, 0)]);
    harness.run_steps(3);
    harness.get_by_label(&format!("Beep Test {ours}, up to date"));

    // The same version: it offers to send it again, but not while a test
    // runs on the watch.
    assert!(!disabled(&harness, &again));
    watch_says(&ours, None, &format!("beeptest.{}.csv", health::now_s()));
    harness.run_steps(3);
    assert!(disabled(&harness, &again));
    harness.get_by_label("A test is running on the watch: update it once the test ends.");

    // It ends; sent again, the watch has no room: it says why, and the sync
    // goes at once.
    watch_says(&ours, None, "");
    platform::take_sent();
    harness.run_steps(3);
    harness.get_by_label(&again).click();
    harness.run_steps(3);
    assert_eq!(platform::take_sent(), [CLEAR]);
    updated(false, "", "storage");
    assert_eq!(platform::take_sent(), [link::sync_line(&[], None)]);
    harness.run_steps(3);
    // The row says so, and the Watch box's head with it.
    assert_eq!(harness.query_all_by_label("Update failed").count(), 2);
    harness.get_by_label_contains("the watch hasn't the room for it");
    // It can go again.
    harness.get_by_label(&again);

    // A watch with an older one: an update that's stopped from the page
    // sends nothing more, and the sync goes again at once.
    watch_says("0.03", None, "");
    platform::take_sent();
    harness.run_steps(3);
    harness.get_by_label("Update the watch app").click();
    harness.run_steps(3);
    assert_eq!(platform::take_sent(), [CLEAR]);
    assert!(disabled(&harness, "Sync watch"));
    harness.get_by_label("Stop the update").click();
    harness.run_steps(3);
    assert_eq!(platform::take_sent(), [link::sync_line(&[], None)]);
    std::thread::sleep(std::time::Duration::from_millis(
        watch_app::CLEAR_MS as u64 + 50,
    ));
    platform::dispatch(Input::Tick);
    assert_eq!(platform::take_sent(), Vec::<String>::new(), "nothing more");
    assert!(!disabled(&harness, "Sync watch"));
    harness.get_by_label_contains("Stopped.");
    harness.get_by_label("Update available");
    assert!(harness.query_by_label("Stop the update").is_none());

    // It fails; then the watch says it has this app's version (the App
    // Loader put it on): the failure is over, not red, and its words go.
    harness.get_by_label("Update the watch app").click();
    harness.run_steps(3);
    platform::take_sent();
    updated(false, "", "storage");
    harness.run_steps(3);
    assert_eq!(harness.query_all_by_label("Update failed").count(), 2);
    watch_says(&ours, None, "");
    harness.run_steps(3);
    assert!(harness.query_by_label("Update failed").is_none());
    harness.get_by_label(&format!("Beep Test {ours}, up to date"));
    assert!(
        harness
            .query_by_label_contains("the watch hasn't the room for it")
            .is_none()
    );
}
