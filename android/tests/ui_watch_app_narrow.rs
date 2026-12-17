//! The Watch page's Watch app row on small phones with large text
//! (`egui_kittest`, no pixels, the demo data with a watch that has never
//! said which Beep Test it has): the row's summary keeps clear of its
//! label, and its facts, the Install button and, once pressed, the
//! progress and the keep-open note stay inside the card, one under
//! another. A file of its own: the text size comes from `BEEP_FONT_SCALE`,
//! and the updater is the process's (pressed once, it stays on its way for
//! every width after).

use beep_android::store::WatchState;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui, watch_app};
use egui::Rect;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const CASES: [(f32, f32); 7] = [
    (411.0, 1.0),
    (411.0, 1.3),
    (360.0, 1.0),
    (360.0, 1.15),
    (360.0, 1.3),
    (320.0, 1.0),
    (320.0, 1.3),
];

fn watch_page(width: f32, scale: f32) -> Harness<'static, App> {
    // SAFETY: the only test in this process, and nothing else reads the
    // environment while it's set.
    unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    store
        .save_watch_state(&WatchState {
            version: None,
            ..store.watch_state()
        })
        .unwrap();
    // The store keeps the directory open; the test's files go with the
    // process.
    std::mem::forget(dir);
    let mut harness = Harness::builder()
        .with_size([width, 1600.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    harness.run_steps(3);
    harness.state_mut().open(Page::Status);
    harness.run_steps(5);
    // The Watch box starts shut: open it.
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Watch")
        .click();
    harness.run_steps(3);
    harness
}

/// The Watch app row's things, `labels` in order down the row (a fact's
/// value beside its label): each inside the card (the row's width), none
/// over another, none above the one before it nor above the row's own
/// line; and the summary clear of the row's label and the card on the
/// page.
fn row_fits(harness: &Harness<'_, App>, summary: &str, labels: &[String], case: &str) {
    let rect = |label: &str| -> Rect {
        harness
            .query_by_label(label)
            .or_else(|| harness.query_by_label_contains(label))
            .unwrap_or_else(|| panic!("{case}: no {label:?}"))
            .rect()
    };
    // Two nodes say it: the row's label, and the row (a button across the
    // card, which opens and shuts it).
    let mut named: Vec<Rect> = harness
        .get_all_by_label("Watch app")
        .map(|n| n.rect())
        .collect();
    named.sort_by(|a, b| a.width().total_cmp(&b.width()));
    let (title, row) = (named[0], named[named.len() - 1]);
    let (left, right) = (row.left(), row.right());
    let width = harness.ctx.content_rect().width();
    assert!(
        right <= width,
        "{case}: the card {right} is past the page {width}"
    );
    let s = rect(summary);
    assert!(
        !s.intersects(title),
        "{case}: {summary:?} {s:?} is over the label {title:?}"
    );
    assert!(
        s.right() <= right + 0.5,
        "{case}: {summary:?} {s:?} is past the card ({right})"
    );
    let rects: Vec<(&String, Rect)> = labels.iter().map(|l| (l, rect(l))).collect();
    let mut top = s.bottom().max(title.bottom());
    for (i, (label, r)) in rects.iter().enumerate() {
        assert!(
            r.left() >= left - 0.5 && r.right() <= right + 0.5,
            "{case}: {label:?} {r:?} is outside the card ({left} to {right})"
        );
        assert!(
            r.top() >= top - 0.5,
            "{case}: {label:?} {r:?} is above what comes before it (from {top})"
        );
        top = r.top();
        for (other, o) in &rects[i + 1..] {
            assert!(
                !r.intersects(*o),
                "{case}: {label:?} {r:?} is over {other:?} {o:?}"
            );
        }
    }
}

#[test]
fn the_watch_app_row_fits_on_small_phones_with_large_text() {
    let ours = watch_app::carried().unwrap().version.clone();
    let install = format!("Install Beep Test {ours}");
    let facts = [
        "On the watch".to_string(),
        "In this app".to_string(),
        // This app's, with when it was made.
        format!("Beep Test {ours} · "),
    ];
    for (width, scale) in CASES {
        let harness = watch_page(width, scale);
        let case = format!("{width} wide, text at {scale}");
        row_fits(
            &harness,
            "Not known yet",
            &[
                facts[0].clone(),
                facts[1].clone(),
                facts[2].clone(),
                "The watch says which it has".into(),
                install.clone(),
            ],
            &case,
        );
    }

    // Pressed at the narrowest with the largest text: on its way from here.
    let mut harness = watch_page(320.0, 1.3);
    harness.get_by_label(&install).click();
    harness.run_steps(3);
    assert!(watch_app_update_in_flight());
    drop(harness);
    for (width, scale) in CASES {
        let harness = watch_page(width, scale);
        let case = format!("{width} wide, text at {scale}, sending");
        assert!(
            harness.query_by_label(&install).is_none(),
            "{case}: no button now"
        );
        row_fits(
            &harness,
            "Updating...",
            &[
                facts[0].clone(),
                facts[1].clone(),
                facts[2].clone(),
                "The watch says which it has".into(),
                format!("Sending {ours} to the watch..."),
                "Keep this app open".into(),
            ],
            &case,
        );
        assert!(
            harness
                .get_by_label("Sync watch")
                .accesskit_node()
                .is_disabled(),
            "{case}: Sync watch waits"
        );
    }
}

fn watch_app_update_in_flight() -> bool {
    platform::watch_app_update().in_flight()
}
