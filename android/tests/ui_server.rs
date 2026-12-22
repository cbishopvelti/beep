//! The servers on the Status page (`egui_kittest`, no pixels), under its
//! Phone app box, where their own page was: a list of servers, each
//! with Use, Edit and Delete, and Add a server. The one in use, signed
//! out, asks for a code (or an email and password); a server that doesn't
//! answer says so; signed in it says as whom, with Sync now and Sign out
//! on the row with Edit and Delete.
//! A QR code (scanned, or its page opened the app) signs in to its server,
//! saving it first if it's new. A file of its own: the store is the
//! process's.

use beep_android::ui::{App, Page};
use beep_android::{platform, server};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use std::time::{Duration, Instant};

/// Types `text` into the box labelled `label`.
fn type_into(h: &mut Harness<'_, App>, label: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, label).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, label)
        .type_text(text);
    h.run_steps(2);
}

/// Runs frames until something labelled with `text` shows, or fails with
/// `why` after 20 s.
fn wait_for(h: &mut Harness<'_, App>, text: &str, why: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        h.run_steps(1);
        if h.query_by_label_contains(text).is_some() {
            return;
        }
        assert!(Instant::now() < deadline, "{why}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Runs frames until `done` holds, or fails with `why` after 20 s.
fn wait_until(h: &mut Harness<'_, App>, done: impl Fn(&Harness<'_, App>) -> bool, why: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(h) {
        assert!(Instant::now() < deadline, "{why}");
        std::thread::sleep(Duration::from_millis(50));
        h.run_steps(1);
    }
}

#[test]
fn servers_page() {
    assert!(Page::MENU.contains(&Page::Status));
    let dir = tempfile::tempdir().unwrap();
    let store = platform::open(dir.path()).unwrap();
    std::mem::forget(dir);
    let mut h = Harness::builder()
        .with_size([420.0, 3000.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    h.run_steps(3);
    h.state_mut().open(Page::Status);
    h.run_steps(5);
    // The Servers box starts shut: open it.
    h.get_by_role_and_label(Role::Button, "Servers").click();
    h.run_steps(3);

    // None yet: Add a server asks for a name and an address.
    h.get_by_label("No servers yet.");
    h.get_by_label("Add a server").click();
    h.run_steps(3);
    type_into(&mut h, "Name", "Home");
    // Nothing listens on ports 7 to 9 here.
    type_into(&mut h, "Server address", "127.0.0.1:9");
    h.get_by_label("Save").click();
    h.run_steps(3);
    // The first is in use, and asks for a code.
    h.get_by_label("Home");
    h.get_by_label("In use");
    h.get_by_label("127.0.0.1:9");
    h.get_by_label("Not signed in");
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
    type_into(&mut h, "Code", "ABCD-EFGH");
    h.get_by_label("Sign in").click();
    wait_for(
        &mut h,
        "Can't reach 127.0.0.1:9",
        "no error for a server that isn't there",
    );
    assert!(server::load(&store).is_none());

    // A second one isn't in use: it has Use.
    h.get_by_label("Add a server").click();
    h.run_steps(3);
    type_into(&mut h, "Name", "Club");
    type_into(&mut h, "Server address", "127.0.0.1:8");
    h.get_by_label("Save").click();
    h.run_steps(3);
    let list = server::servers(&store);
    assert_eq!(list.len(), 2);
    assert!(list[0].in_use && !list[1].in_use);
    assert_eq!(h.get_all_by_label("Use").count(), 1);
    h.get_by_label("Use").click();
    // (On a thread of its own.)
    wait_until(
        &mut h,
        |_| server::servers(&store)[1].in_use && server::switching().is_none(),
        "Club wasn't used",
    );
    h.run_steps(3);
    // Now Home has Use, and the sign-in form is Club's.
    assert_eq!(h.get_all_by_label("In use").count(), 1);
    assert_eq!(
        h.get_all_by_role_and_label(Role::TextInput, "Code").count(),
        1
    );

    // Edit renames it (the first Edit is Home's).
    h.get_all_by_label("Edit").next().unwrap().click();
    h.run_steps(3);
    h.get_by_label("Edit server");
    h.get_by_role_and_label(Role::TextInput, "Name").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::TextInput, "Name")
        .type_text(" office");
    h.run_steps(2);
    h.get_by_label("Save").click();
    h.run_steps(3);
    assert_eq!(server::servers(&store)[0].title(), "Home office");
    h.get_by_label("Home office");

    // Delete asks first; Cancel keeps it.
    h.get_all_by_label("Delete").next().unwrap().click();
    h.run_steps(3);
    h.get_by_label("Delete Home office?");
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(server::servers(&store).len(), 2);
    h.get_all_by_label("Delete").next().unwrap().click();
    h.run_steps(3);
    // The dialog's Delete is the last one.
    h.get_all_by_label("Delete").last().unwrap().click();
    wait_until(
        &mut h,
        |_| server::servers(&store).len() == 1,
        "Home office wasn't deleted",
    );
    h.run_steps(3);
    assert!(h.query_by_label("Home office").is_none());
    assert!(server::servers(&store)[0].in_use);

    // A QR code that isn't a sign-in (scanned, or its page opened the app)
    // opens the Servers page and says so.
    h.state_mut().open(Page::Results);
    h.run_steps(3);
    server::set_pending_link("WIFI:S:home;T:WPA;P:secret;;", server::From::Scanner);
    h.run_steps(3);
    assert_eq!(h.state().page(), &Page::Status);
    h.get_by_label_contains("isn't a Beep sign-in code");
    // A Phones page QR code of a new server saves it and signs in to it.
    // One that opened the app asks first, and Cancel leaves everything be.
    let url = "http://127.0.0.1:7/link/WXYZ2345";
    server::set_pending_link(url, server::From::Link);
    h.run_steps(3);
    h.get_by_label("Sync with 127.0.0.1:7?");
    assert_eq!(server::servers(&store).len(), 1);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(h.query_by_label("Sync with 127.0.0.1:7?").is_none());
    assert_eq!(server::servers(&store).len(), 1);
    // The app's own scanner doesn't ask.
    server::set_pending_link(url, server::From::Scanner);
    wait_for(
        &mut h,
        "Can't reach 127.0.0.1:7",
        "the QR code didn't sign in",
    );
    assert!(
        h.query_by_label_contains("isn't a Beep sign-in code")
            .is_none()
    );
    let list = server::servers(&store);
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].server, "http://127.0.0.1:7");

    // Signed in (as a sign-in would have kept it).
    std::fs::write(
        store.dir().join("server.json"),
        r#"{"servers":[{"id":1,"name":"","server":"http://127.0.0.1:9","device_id":"d",
            "device_key":"k","user_id":"0b0c6a8e-3f2d-4b7e-9a51-2a1f3c4d5e6f",
            "email":"chris@example.com"}],"use":1}"#,
    )
    .unwrap();
    platform::changed();
    h.run_steps(3);
    h.get_by_label("Signed in as chris@example.com");
    // Sync now and Sign out are chips on the row with Edit and Delete.
    let row: Vec<_> = ["Sync now", "Sign out", "Edit", "Delete"]
        .iter()
        .map(|l| h.get_by_label(l).rect())
        .collect();
    for r in &row[1..] {
        assert!((r.center().y - row[0].center().y).abs() < 1.0, "{row:?}");
    }
    assert!(row.windows(2).all(|w| w[0].max.x < w[1].min.x), "{row:?}");
    assert!(h.query_by_role_and_label(Role::TextInput, "Code").is_none());

    // Its QR code again: it says so, and stays.
    server::set_pending_link("http://127.0.0.1:9/link/WXYZ2345", server::From::Link);
    h.run_steps(3);
    h.get_by_label("Already signed in to 127.0.0.1:9.");
    assert_eq!(server::servers(&store).len(), 1);
    assert_eq!(server::load(&store).unwrap().device_key, "k");
}
