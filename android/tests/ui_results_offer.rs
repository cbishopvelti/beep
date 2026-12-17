//! Results with no results yet, on a new phone whose watch may need Beep
//! Test (`egui_kittest`, no pixels): the button that puts it on the watch
//! shows only when the watch needs it (it never said which it has, or it
//! has an older one), not "Reinstall Beep Test" to a watch that has this one
//! (that's the Watch page's). A file of its own: the process has one
//! store.

use beep_android::store::WatchState;
use beep_android::ui::{App, Page};
use beep_android::{platform, watch_app};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

#[test]
fn results_offers_beep_test_only_to_a_watch_that_needs_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = platform::open(dir.path()).unwrap();
    let ours = watch_app::carried().unwrap().version.clone();
    let mut harness = Harness::builder()
        .with_size([360.0, 1400.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.state_mut().open(Page::Results);
    let with = |version: Option<&str>, harness: &mut Harness<'_, App>| {
        store
            .save_watch_state(&WatchState {
                version: version.map(str::to_string),
                ..WatchState::default()
            })
            .unwrap();
        platform::changed();
        harness.run_steps(4);
        harness.get_by_label("No results yet");
    };

    // Never heard from: install.
    with(None, &mut harness);
    harness.get_by_label(&format!("Install Beep Test {ours}"));
    // An older one: update.
    with(Some("0.03"), &mut harness);
    harness.get_by_label("Update the watch app");
    // The 0.05 this app installed before versions were 0.0.x: older too.
    with(Some("0.05"), &mut harness);
    harness.get_by_label("Update the watch app");
    // This one: nothing to send from here.
    with(Some(&ours), &mut harness);
    assert!(
        harness
            .query_by_label_contains("Reinstall Beep Test")
            .is_none()
    );
    assert!(harness.query_by_label("Update the watch app").is_none());
    assert!(
        harness
            .query_by_label(&format!("Install Beep Test {ours}"))
            .is_none()
    );
    harness.get_by_label(&format!("Beep Test {} or later on the watch", "0.0.5"));
}
