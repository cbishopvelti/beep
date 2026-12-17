//! The Status page (the Watch page before it), headlessly (`egui_kittest`,
//! no pixels): Status in the menu, the watch in a box whose head (a dot,
//! "Watch", a few words, a chevron) opens and shuts it, and a Phone app box
//! with the app's version and the Beep server it syncs with: none, one not
//! signed in, and the way to the Servers page. A file of its own: the
//! store is the process's.

use beep_android::ui::{App, Page};
use beep_android::{health, platform, server, ui};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

#[test]
fn status_page_boxes() {
    let dir = tempfile::tempdir().unwrap();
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
    h.get_by_role_and_label(Role::Button, "Version");
    h.get_by_role_and_label(Role::Button, "Server");
    // No server: the head says the version, the row None.
    assert_eq!(h.query_all_by_label(beep_android::VERSION).count(), 2);
    h.get_by_label("None");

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
    h.get_by_label_contains("add one on the Servers page");

    // A server, not signed in: amber, in the head as well as the row.
    server::add(&store, "Home", "192.168.1.2:2022");
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("Not signed in").count(), 2);
    h.get_by_label("Home");
    h.get_by_label_contains("sign in on the Servers page");

    // The Phone app box shut: its rows go, its head stays.
    h.get_by_role_and_label(Role::Button, "Phone app").click();
    h.run_steps(3);
    assert!(h.query_by_role_and_label(Role::Button, "Server").is_none());
    assert_eq!(h.query_all_by_label("Not signed in").count(), 1);
    h.get_by_role_and_label(Role::Button, "Phone app").click();
    h.run_steps(3);

    // Servers takes you to the Servers page.
    h.get_by_label("Servers").click();
    h.run_steps(3);
    assert_eq!(h.state().page(), &Page::Servers);
}
