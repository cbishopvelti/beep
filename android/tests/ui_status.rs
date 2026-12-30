//! The Status page (the Watch page before it), headlessly (`egui_kittest`,
//! no pixels): Status in the menu under Settings, above Technical settings; three boxes
//! whose heads (a dot, a name, a few words, a chevron) open and shut them,
//! all shut at first: the watch (without its settings, with the
//! Gadgetbridge / Direct switch on its Connection row and when its app was
//! built), the Phone app (its version and build date, the build the server
//! offers, the same as this one, the same version of different code, or
//! newer, and Update), and the Servers (the one in
//! use with its dot, none, one not signed in, one signed in). A file of its
//! own: the store is the process's.

use beep_android::ui::{App, Page};
use beep_android::{health, platform, server, ui, watch_ble};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// Taps the head of the box (or row) called `name`.
fn tap(h: &mut Harness<'_, App>, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(3);
}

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

    // Status in the menu between Settings and Technical settings.
    assert_eq!(Page::MENU.last(), Some(&Page::Technical));
    assert_eq!(Page::Status.title(), "Status");
    h.get_by_label("Menu").click();
    h.run_steps(15);
    let top = |h: &Harness<'_, App>, name: &str| h.get_by_label_contains(name).rect().top();
    assert!(top(&h, "   Settings") < top(&h, "   Status"));
    assert!(top(&h, "   Status") < top(&h, "   Technical settings"));
    h.get_by_label_contains("   Status").click();
    h.run_steps(15);
    assert_eq!(h.state().page(), &Page::Status);

    // The three boxes, shut: their heads, none of their rows.
    for name in ["Watch", "Phone app", "Servers"] {
        h.get_by_role_and_label(Role::Button, name);
    }
    assert!(
        h.query_by_role_and_label(Role::Button, "Connection")
            .is_none()
    );
    assert!(h.query_by_label("Sync watch").is_none());
    assert!(
        h.query_by_role_and_label(Role::Button, "This app")
            .is_none()
    );
    assert!(h.query_by_label("Add a server").is_none());
    // No server: the Phone app head says the version and when it was
    // built, the Servers head that there are none.
    h.get_by_label_contains(&format!("{} · ", beep_android::VERSION));
    h.get_by_label("No servers");

    // The Watch box opens: its rows and Sync watch, not its settings.
    tap(&mut h, "Watch");
    h.get_by_role_and_label(Role::Button, "Connection");
    h.get_by_label("Sync watch");
    assert!(h.query_by_label("Change in Settings").is_none());
    // The Connection row: Gadgetbridge or Direct, switched here.
    tap(&mut h, "Connection");
    assert!(!watch_ble::direct());
    h.get_by_label("Direct").click();
    h.run_steps(3);
    assert!(watch_ble::direct(), "switched to the direct link");
    // With no watch picked yet, the picker opens, as from Technical
    // settings; back shuts it.
    h.key_press(egui::Key::BrowserBack);
    h.run_steps(3);
    h.get_by_label("Gadgetbridge").click();
    h.run_steps(3);
    assert!(!watch_ble::direct(), "and back");
    // The Battery row: how full, and when the watch said so.
    h.get_by_label("82%");
    tap(&mut h, "Battery");
    h.get_by_label("Charging");
    h.get_by_label("As of");
    tap(&mut h, "Battery");
    // The Watch app row: the one on the watch (the same here) and the one
    // this app carries, each with when it was made.
    tap(&mut h, "Watch app");
    let ours = beep_android::watch_app::carried().unwrap().version.clone();
    let when = beep_android::watch_app::built_of(&ours).expect("dated");
    assert!(when > 0);
    let dated = format!("Beep Test {} · ", beep_android::watch_app::shown(&ours));
    assert_eq!(h.query_all_by_label_contains(&dated).count(), 2);
    // It shuts again.
    tap(&mut h, "Watch");
    assert!(h.query_by_label("Sync watch").is_none());

    // The Phone app box: this app, and no build on a server to say.
    tap(&mut h, "Phone app");
    h.get_by_role_and_label(Role::Button, "This app");
    assert_eq!(
        h.query_all_by_label_contains(&format!("{} · ", beep_android::VERSION))
            .count(),
        2,
        "the head and This app"
    );
    assert!(
        h.query_by_role_and_label(Role::Button, "On the server")
            .is_none()
    );
    assert!(h.query_by_label_contains("Update to").is_none());

    // The Servers box: none yet, then one not signed in, with its dot.
    tap(&mut h, "Servers");
    h.get_by_label("No servers yet.");
    server::add(&store, "Home", "127.0.0.1:9");
    h.run_steps(3);
    h.get_by_label("Using Home");
    h.get_by_label("Home");
    h.get_by_label("Not signed in");
    assert!(
        h.query_by_role_and_label(Role::Button, "Server").is_none(),
        "no row of its own: the dot is on the server"
    );

    // Signed in, with the server's build of the same code, built another
    // time: the box's head and the row say it's the same, with no Update.
    let path = dir_path.join("server.json");
    let mut state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let entry = &mut state["servers"][0];
    entry["device_id"] = "d1".into();
    entry["device_key"] = "k1".into();
    entry["user_id"] = "5f0c3a52-8d3e-4a8e-9a3b-2f5d1c7e9b10".into();
    entry["email"] = "me@example.com".into();
    entry["synced_at"] = (platform::now_ms() - 120_000).into();
    let mut offers = |version: &str, code: &str| {
        state["servers"][0]["app"] = serde_json::json!({
            "version": version, "built": health::now_s() - 60, "watch": "0.0.30", "code": code,
        });
        std::fs::write(&path, state.to_string()).unwrap();
    };
    assert!(!beep_android::CODE.is_empty(), "tools/code-id says");
    offers(beep_android::VERSION, beep_android::CODE);
    h.run_steps(3);
    h.get_by_label("Signed in as me@example.com");
    h.get_by_label(&format!("Same as the server · {}", beep_android::VERSION));
    h.get_by_label("Same as this app");
    tap(&mut h, "On the server");
    h.get_by_label_contains("The same code as this app");
    tap(&mut h, "On the server");
    assert!(h.query_by_label_contains("Update to").is_none());

    // The same version of different code: amber, not called the same.
    offers(beep_android::VERSION, "000000000000.000000000000");
    h.run_steps(3);
    h.get_by_label("Server's code differs");
    h.get_by_label("Different code");
    assert!(h.query_by_label_contains("Same as").is_none());
    assert!(h.query_by_label_contains("Update to").is_none());

    // A newer build than this one: its version and date, amber, and
    // Update.
    offers("0.1.99999", "000000000000.000000000000");
    h.run_steps(3);
    h.get_by_label("Update available");
    h.get_by_label_contains("0.1.99999 · ");
    tap(&mut h, "On the server");
    h.get_by_label_contains("Newer than this one");
    h.get_by_label("Beep Test 0.0.30");
    // Update: the server doesn't answer, which it says, and it can go
    // again.
    h.get_by_label("Update to 0.1.99999").click();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while h.query_by_label("Update failed").is_none() {
        assert!(std::time::Instant::now() < deadline, "the update fails");
        std::thread::sleep(std::time::Duration::from_millis(50));
        h.run_steps(1);
    }
    h.get_by_label_contains("The update didn't work: Can't reach 127.0.0.1:9");
    h.get_by_label("Update to 0.1.99999");

    // The Servers box shuts: its head still says which is in use.
    tap(&mut h, "Servers");
    assert!(h.query_by_label("Add a server").is_none());
    h.get_by_label("Using Home");
}
