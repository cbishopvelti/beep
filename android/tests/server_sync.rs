//! Two phones syncing results through a running Beep server (`server/`):
//! a result, its log, an edit and a note go from one to the other, and a
//! delete goes both ways, and a phone that can't read its results gets them
//! back.
//!
//! Needs a server and an account on it, so it runs only when
//! `BEEP_E2E_SERVER` is set (e.g. `http://localhost:2022`), with
//! `BEEP_E2E_EMAIL` and `BEEP_E2E_PASSWORD`:
//!
//! ```sh
//! (cd ../server && iex -S mix holo)   # then register an account
//! BEEP_E2E_SERVER=http://localhost:2022 BEEP_E2E_EMAIL=… BEEP_E2E_PASSWORD=… \
//!   cargo test --test server_sync -- --nocapture
//! ```

use beep_android::heart::Heart;
use beep_android::server;
use beep_android::store::{Entry, LogState, Store};
use beep_android::tables::{Prog, Score};

struct Phone {
    _dir: tempfile::TempDir,
    store: Store,
}

fn phone(url: &str, email: &str, password: &str) -> Phone {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let a = server::sign_in_with_password(url, email, password, "e2e phone").unwrap();
    let id = server::add(&store, "", url);
    server::signed_in(&store, id, &a).unwrap();
    Phone { _dir: dir, store }
}

fn sync(p: &Phone) -> server::Report {
    server::sync(&p.store).unwrap_or_else(|e| panic!("sync failed: {e}"))
}

#[test]
fn two_phones_sync_through_the_server() {
    let Ok(url) = std::env::var("BEEP_E2E_SERVER") else {
        eprintln!("BEEP_E2E_SERVER isn't set: skipped");
        return;
    };
    let email = std::env::var("BEEP_E2E_EMAIL").expect("BEEP_E2E_EMAIL");
    let password = std::env::var("BEEP_E2E_PASSWORD").expect("BEEP_E2E_PASSWORD");
    let a = phone(&url, &email, &password);
    let b = phone(&url, &email, &password);

    // A unique start time, so reruns against the same account don't meet
    // the last run's (deleted) rows.
    let start = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let f = format!("beepphone.{start}.csv");
    let entry = Entry {
        f: f.clone(),
        t: start as i64 * 1000,
        m: 20,
        p: Prog::STANDARD,
        l: 7,
        s: 3,
        d: 1080,
        dur: 400,
        max: 0,
        avg: 0,
        late: None,
        tm: 0,
    };
    let log = "t,bpm\n0,0\n";
    a.store.add_phone_result(&entry, log).unwrap();
    a.store.set_note(&f, "Windy").unwrap();
    // Said with the sync's token: the website's Heart rate page then has the
    // zones of a maximum of 190 (Z5 from 171).
    let heart = Heart::default().with_max(190);
    beep_android::heart::save(&a.store, heart).unwrap();

    let up = sync(&a);
    assert!(up.up >= 1, "{up:?}");
    sync(&b);
    let got = b
        .store
        .result(&f)
        .expect("the result came down to the other phone");
    assert_eq!(got.entry, entry);
    assert_eq!(got.note, "Windy");
    assert_eq!(got.log, LogState::Complete);
    assert_eq!(b.store.log_text(&f).as_deref(), Some(log));

    // An edit and a new note on the second phone go back to the first.
    let edit = Score {
        level: 7,
        shuttle: 5,
    };
    assert!(b.store.edit(&f, Some(edit)).unwrap());
    b.store.set_note(&f, "Windy, wet").unwrap();
    sync(&b);
    sync(&a);
    let got = a.store.result(&f).unwrap();
    assert_eq!(got.score(), edit);
    assert_eq!(
        got.recorded(),
        Score {
            level: 7,
            shuttle: 3
        }
    );
    assert_eq!(got.note, "Windy, wet");

    // Deleted on the first, gone from the second.
    assert!(a.store.delete(&f).unwrap());
    sync(&a);
    sync(&b);
    assert!(b.store.result(&f).is_none());
    // And it doesn't come back.
    sync(&a);
    assert!(a.store.result(&f).is_none());

    // Signing out leaves the results; a new sign-in pushes them again.
    let f2 = format!("beepphone.{}.csv", start + 1);
    let e2 = Entry {
        f: f2.clone(),
        t: (start as i64 + 1) * 1000,
        ..entry
    };
    b.store.add_phone_result(&e2, log).unwrap();
    server::sign_out(&b.store);
    assert!(server::load(&b.store).is_none());
    assert!(b.store.result(&f2).is_some());
    let a2 = server::sign_in_with_password(&url, &email, &password, "e2e phone").unwrap();
    let id = server::find_or_add(&b.store, &url);
    server::signed_in(&b.store, id, &a2).unwrap();
    sync(&b);
    sync(&a);
    assert!(a.store.result(&f2).is_some());

    // A phone whose results.json doesn't read deletes nothing anywhere, and
    // gets its results back.
    a.store.set_note(&f2, "Kept").unwrap();
    sync(&a);
    std::fs::write(a.store.dir().join("results.json"), "{\"results\":[{").unwrap();
    assert!(a.store.results().is_empty());
    sync(&a);
    assert_eq!(a.store.result(&f2).unwrap().note, "Kept");
    assert_eq!(a.store.log_text(&f2).as_deref(), Some(log));
    sync(&b);
    assert_eq!(b.store.result(&f2).unwrap().note, "Kept");

    // BEEP_E2E_KEEP leaves it on the server, to look at on the website.
    if std::env::var_os("BEEP_E2E_KEEP").is_none() {
        a.store.delete(&f2).unwrap();
        sync(&a);
    }
}
