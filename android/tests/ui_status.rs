//! The Status page (the Watch page before it), headlessly (`egui_kittest`,
//! no pixels): Status in the menu, the watch in a box whose head (a dot,
//! "Watch", a few words, a chevron) opens and shuts it, and a Phone app box
//! with the app's version and build date, the Beep server it syncs with
//! (none, one not signed in, one signed in), the build that server offers
//! (newer than this one), and the way to the Servers page. A file of its own: the
//! store is the process's.

use beep_android::ui::{App, Page};
use beep_android::{health, platform, server, ui};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

#[test]
fn status_page_boxes() {
    let dir = tempfile::tempdir().unwrap();
    let dir_path = dir.path().to_path_buf();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let mut h = Harness::builder()
        .with_size([411.0, 2400.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);

    // Status in the menu, where Watch was.
    assert!(Page::MENU.contains(&Page::Status));
    assert_eq!(Page::Status.title(), "Status");
    h.get_by_label("Menu").click();
    h.run_steps(15);
    h.get_by_label_contains("   Status").click();
    h.run_steps(15);
    assert_eq!(h.state().page(), &Page::Status);

    // Both boxes, open: the watch's rows and Sync watch, and the app's
    // version and server.
    h.get_by_role_and_label(Role::Button, "Watch");
    h.get_by_role_and_label(Role::Button, "Phone app");
    h.get_by_role_and_label(Role::Button, "Connection");
    h.get_by_label("Sync watch");
    h.get_by_role_and_label(Role::Button, "This app");
    h.get_by_role_and_label(Role::Button, "Server");
    // No server: the head says the version and when it was built, the row
    // None, and there's no build on a server to say.
    let ours = h
        .query_all_by_label_contains(&format!("{} · ", beep_android::VERSION))
        .count();
    assert_eq!(ours, 2, "the head and This app");
    h.get_by_label("None");
    h.get_by_label("No servers");
    assert!(
        h.query_by_role_and_label(Role::Button, "On the server")
            .is_none()
    );

    // The Watch box shuts and opens again; the Phone app box stays open.
    h.get_by_role_and_label(Role::Button, "Watch").click();
    h.run_steps(3);
    assert!(h.query_by_label("Sync watch").is_none());
    assert!(
        h.query_by_role_and_label(Role::Button, "Connection")
            .is_none()
    );
    h.get_by_role_and_label(Role::Button, "Server");
    h.get_by_role_and_label(Role::Button, "Watch").click();
    h.run_steps(3);
    h.get_by_label("Sync watch");

    // The Server row opens: how to get one.
    h.get_by_role_and_label(Role::Button, "Server").click();
    h.run_steps(3);
    h.get_by_label_contains("add one under Servers below");

    // A server, not signed in: amber, in the head as well as the row (and
    // its card under Servers).
    server::add(&store, "Home", "192.168.1.2:2022");
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("Not signed in").count(), 3);
    assert_eq!(
        h.query_all_by_label("Home").count(),
        2,
        "the row and the card"
    );
    h.get_by_label_contains("sign in under Servers below");

    // The Phone app box shut: its rows go, its head stays.
    h.get_by_role_and_label(Role::Button, "Phone app").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, "Server").is_none());
    assert_eq!(h.query_all_by_label("Not signed in").count(), 2);
    h.get_by_role_and_label(Role::Button, "Phone app").click();
    h.run_steps(3);

    // Signed in, with a newer build on the server than this one: its
    // version and date, amber, and what to do.
    let path = dir_path.join("server.json");
    let mut state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let entry = &mut state["servers"][0];
    entry["device_id"] = "d1".into();
    entry["device_key"] = "k1".into();
    entry["user_id"] = "5f0c3a52-8d3e-4a8e-9a3b-2f5d1c7e9b10".into();
    entry["email"] = "me@example.com".into();
    entry["synced_at"] = (platform::now_ms() - 120_000).into();
    entry["app"] = serde_json::json!({"version": "0.1.99999", "built": health::now_s() - 60, "watch": "0.0.30"});
    std::fs::write(&path, state.to_string()).unwrap();
    h.run_steps(3);
    h.get_by_label("Synced 2 min ago");
    // The head and the row both say the server's build.
    assert_eq!(h.query_all_by_label_contains("0.1.99999 · ").count(), 2);
    h.get_by_role_and_label(Role::Button, "On the server")
        .click();
    h.run_steps(3);
    h.get_by_label_contains("Newer than this one");
    h.get_by_label("Beep Test 0.0.30");

    // The servers themselves are in a box of their own under the others,
    // where their page was: its head says which is in use, and it shuts.
    assert!(!Page::MENU.iter().any(|p| p.title() == "Servers"));
    h.get_by_label("Using Home");
    h.get_by_label("Add a server");
    h.get_by_role_and_label(Role::Button, "Edit");
    h.get_by_role_and_label(Role::Button, "Servers").click();
    h.run_steps(3);
    assert!(h.query_by_label("Add a server").is_none());
    assert!(h.query_by_role_and_label(Role::Button, "Edit").is_none());
    h.get_by_label("Using Home");
    h.get_by_role_and_label(Role::Button, "Servers").click();
    h.run_steps(3);
    h.get_by_label("Add a server");
}
