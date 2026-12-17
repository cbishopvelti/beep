//! Technical settings' Server card (`egui_kittest`, no pixels): signed out
//! it asks for the address and a code, or an email and password; a server
//! that doesn't answer says so; signed in it says where and as whom, with
//! Sync now and Sign out. A QR code (scanned, or its page opened the app)
//! signs in with its server and code. A file of its own: the store is the process's.

use beep_android::ui::{App, Page};
use beep_android::{platform, server};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use std::time::{Duration, Instant};

#[test]
fn server_card() {
    let dir = tempfile::tempdir().unwrap();
    let store = platform::open(dir.path()).unwrap();
    std::mem::forget(dir);
    let mut h = Harness::builder()
        .with_size([420.0, 3000.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);
    h.state_mut().open(Page::Technical);
    h.run_steps(5);

    h.get_by_role_and_label(Role::TextInput, "Server address");
    h.get_by_role_and_label(Role::TextInput, "Code");
    assert!(
        h.query_by_role_and_label(Role::TextInput, "Password")
            .is_none()
    );
    h.get_by_label("Use email and password instead").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::TextInput, "Email");
    h.get_by_role_and_label(Role::TextInput, "Password");
    h.get_by_label("Use a code instead").click();
    h.run_steps(3);

    // Nothing listens on port 9 here.
    h.get_by_role_and_label(Role::TextInput, "Server address")
        .click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Server address")
        .type_text("127.0.0.1:9");
    h.get_by_role_and_label(Role::TextInput, "Code").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Code")
        .type_text("ABCD-EFGH");
    h.run_steps(2);
    h.get_by_label("Sign in").click();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        h.run_steps(1);
        if h.query_by_label_contains("Can't reach 127.0.0.1:9")
            .is_some()
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "no error for a server that isn't there"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(server::load(&store).is_none());
    assert_eq!(server::last_server(&store), "http://127.0.0.1:9");

    // A QR code that isn't a sign-in (scanned, or its page opened the app)
    // opens Technical settings and says so.
    h.state_mut().open(Page::Results);
    h.run_steps(3);
    server::set_pending_link("WIFI:S:home;T:WPA;P:secret;;");
    h.run_steps(3);
    assert_eq!(h.state().page(), &Page::Technical);
    h.get_by_label_contains("isn't a Beep sign-in code");
    // A Phones page QR code signs in with its server and code.
    server::set_pending_link("http://127.0.0.1:9/link/WXYZ2345");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        h.run_steps(1);
        if h.query_by_label_contains("Can't reach 127.0.0.1:9")
            .is_some()
        {
            break;
        }
        assert!(Instant::now() < deadline, "the QR code didn't sign in");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        h.query_by_label_contains("isn't a Beep sign-in code")
            .is_none()
    );
    h.get_by_role_and_label(Role::TextInput, "Code");

    // Signed in (as a sign-in would have kept it).
    std::fs::write(
        store.dir().join("server.json"),
        r#"{"server":"http://127.0.0.1:9","device_id":"d","device_key":"k",
            "user_id":"0b0c6a8e-3f2d-4b7e-9a51-2a1f3c4d5e6f","email":"chris@example.com"}"#,
    )
    .unwrap();
    platform::changed();
    h.run_steps(3);
    h.get_by_label("Signed in to 127.0.0.1:9 as chris@example.com");
    h.get_by_label("Sync now");
    h.get_by_label("Sign out");
    assert!(h.query_by_role_and_label(Role::TextInput, "Code").is_none());

    // Signed in, a QR code doesn't sign in elsewhere.
    server::set_pending_link("http://192.168.1.20:2022/link/WXYZ2345");
    h.run_steps(3);
    h.get_by_label("Signed in to 127.0.0.1:9 already. Sign out, then scan the code again.");
    assert_eq!(server::load(&store).unwrap().server, "http://127.0.0.1:9");
}
