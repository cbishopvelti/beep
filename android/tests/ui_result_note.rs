//! A result's note, headlessly (`egui_kittest`, no pixels), on the demo
//! data, at 411 x 891 dp with a keyboard pretended (`BEEP_KEYBOARD`, as
//! `TextInputStub` reports it on the phone): Notes on a result's page is a
//! box that brings the keyboard up and stays in sight above it; what's
//! typed is kept while the store changes under it (a sync), saved as the
//! keyboard is put away and as the page is left (the back key) and shown on its card on Results; it's
//! there again when the page is opened again, and emptied it goes. Nothing
//! goes to the watch. A file of its own: the keyboard and the store are
//! the process's.

use beep_android::store::LogState;
use beep_android::ui::{App, Page};
use beep_android::{health, ime, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const HEIGHT: f32 = 891.0;
const KEYBOARD: f32 = 400.0;

/// The note's box.
fn field<'h>(harness: &'h Harness<'_, App>) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_label("Notes")
        .find(|n| {
            matches!(
                n.accesskit_node().role(),
                egui::accesskit::Role::TextInput | egui::accesskit::Role::MultilineTextInput
            )
        })
        .expect("the note's box")
}

#[test]
fn a_note_is_typed_on_a_result_and_kept() {
    // SAFETY: the only test in this process, and nothing else reads the
    // environment while it's set.
    unsafe { std::env::set_var("BEEP_KEYBOARD", format!("{KEYBOARD}")) };
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let r = store
        .results()
        .into_iter()
        .find(|r| r.log == LogState::Complete && !r.entry.on_phone())
        .unwrap();
    let f = r.entry.f.clone();
    assert_eq!(r.note, "");
    let mut harness = Harness::builder()
        .with_size([411.0, HEIGHT])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);
    harness.state_mut().open(Page::Result(f.clone()));
    harness.run_steps(4);
    assert_eq!(field(&harness).value().as_deref(), Some(""));

    // Tapped: the keyboard comes up and the box is in sight above it.
    field(&harness).click();
    harness.run_steps(8);
    assert!(field(&harness).is_focused());
    assert_eq!(ime::keyboard_px(), KEYBOARD);
    let rect = field(&harness).rect();
    assert!(
        rect.top() >= 0.0 && rect.top() + 20.0 <= HEIGHT - KEYBOARD,
        "{rect:?} is under the keyboard"
    );
    for word in ["Hall floor,", " slippy"] {
        field(&harness).type_text(word);
        harness.run_steps(2);
    }
    harness.key_press(egui::Key::Enter);
    harness.run_steps(2);
    field(&harness).type_text("felt strong");
    harness.run_steps(2);
    // Not saved yet; a sync changing the store meanwhile keeps what's typed.
    assert_eq!(store.result(&f).unwrap().note, "");
    platform::dispatch(beep_android::sync::Input::Note {
        f: "beeptest.1.csv".into(),
        note: "another".into(),
    });
    platform::dispatch(beep_android::sync::Input::Edit {
        f: f.clone(),
        score: Some(beep_android::tables::Score {
            level: 1,
            shuttle: 1,
        }),
    });
    harness.run_steps(3);
    assert_eq!(
        field(&harness).value().as_deref(),
        Some("Hall floor, slippy\nfelt strong")
    );

    // The keyboard put away (the phone's first Back): the box is left,
    // and the note saved.
    ime::set_keyboard_px(0.0);
    harness.run_steps(4);
    assert!(!field(&harness).is_focused());
    assert_eq!(
        store.result(&f).unwrap().note,
        "Hall floor, slippy\nfelt strong"
    );
    assert_eq!(harness.state().page(), &Page::Result(f.clone()));
    ime::set_keyboard_px(KEYBOARD);

    // Back: saved, and its card on Results starts with it.
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(4);
    assert_eq!(harness.state().page(), &Page::Results);
    let saved = store.result(&f).unwrap();
    assert_eq!(saved.note, "Hall floor, slippy\nfelt strong");
    assert!(
        store.pending_edits().iter().all(|(g, _)| *g == f),
        "only the score goes"
    );
    harness.get_by_label("Hall floor, slippy…");

    // Opened again: it's there; emptied, it goes.
    harness.state_mut().open(Page::Result(f.clone()));
    harness.run_steps(4);
    assert_eq!(
        field(&harness).value().as_deref(),
        Some("Hall floor, slippy\nfelt strong")
    );
    field(&harness).click();
    harness.run_steps(3);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.key_press(egui::Key::Backspace);
    harness.run_steps(3);
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(4);
    assert_eq!(store.result(&f).unwrap().note, "");
    assert!(harness.query_by_label("Hall floor, slippy…").is_none());
}
