//! Settings' "Beep test" rows on small phones with large text
//! (`egui_kittest`, no pixels, the demo data, with another distance and
//! custom speeds so every row shows): each row's chips, and each stepper's
//! buttons and value, keep clear of its label and of each other, stacking
//! under the label when they don't fit beside it, and stay inside the
//! card; so do Say at each new level's three switches, under its title, on
//! Technical settings. The font scale goes past what the app takes (1.5, kept to 1.3). A
//! file of its own: the text size comes from `BEEP_FONT_SCALE`, which is
//! the process's.

use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

const DISTANCE: [&str; 3] = ["20 m", "15 m", "Other"];
const SPEEDS: [&str; 6] = [
    "8, 9",
    "8, 8.5",
    "8.5, 9",
    "8.5, 9.5",
    "UK police (15 m)",
    "Custom",
];

fn settings_page(width: f32) -> Harness<'static, App> {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    // The store keeps the directory open; the test's files go with the
    // process.
    std::mem::forget(dir);
    platform::dispatch(Input::SetTest {
        m: Some(18),
        p: Prog::custom(12.5, 1.75),
        gps: None,
        beep: None,
    });
    let mut harness = Harness::builder()
        .with_size([width, 1800.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store));
    harness.run_steps(3);
    harness.state_mut().open(Page::Settings);
    harness.run_steps(5);
    harness
}

/// `label`'s row: `parts` neither overlap the label nor each other, and
/// none sticks out of the card.
fn row_fits(harness: &Harness<'_, App>, label: &str, parts: &[&str], case: &str) {
    let l = harness.get_by_label(label).rect();
    // The card's content: from the label's left to a switch's right (it
    // takes the card's width): Treadmill's on Settings, Beep on the
    // phone's on Technical settings.
    let right = harness
        .query_by_label("Treadmill")
        .or_else(|| harness.query_by_label("Beep on the phone"))
        .unwrap()
        .rect()
        .right();
    let rects: Vec<_> = parts
        .iter()
        .map(|c| {
            let rect = harness
                .query_by_label(c)
                .unwrap_or_else(|| panic!("{case}: no {c}"))
                .rect();
            (c, rect)
        })
        .collect();
    for (i, (c, r)) in rects.iter().enumerate() {
        assert!(!r.intersects(l), "{case}: {c} {r:?} is over {label} {l:?}");
        assert!(
            r.left() >= l.left() - 0.5 && r.right() <= right + 0.5,
            "{case}: {c} {r:?} is outside the card ({} to {right})",
            l.left()
        );
        for (d, s) in &rects[i + 1..] {
            assert!(!r.intersects(*s), "{case}: {c} {r:?} is over {d} {s:?}");
        }
    }
}

#[test]
fn the_settings_rows_fit_on_small_phones_with_large_text() {
    for (width, scale) in [
        (411.0, 1.0),
        (411.0, 1.5),
        (360.0, 1.0),
        (360.0, 1.15),
        (360.0, 1.5),
        (320.0, 1.0),
        (320.0, 1.3),
        (320.0, 1.5),
    ] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let mut harness = settings_page(width);
        let case = format!("{width} wide, text at {scale}");
        row_fits(&harness, "Distance", &DISTANCE, &case);
        row_fits(&harness, "Speeds", &SPEEDS, &case);
        row_fits(
            &harness,
            "Other distance",
            &["Shorter", "18 m", "Longer"],
            &case,
        );
        row_fits(
            &harness,
            "Starting speed",
            &["Slower start", "12.5 kmh", "Faster start"],
            &case,
        );
        row_fits(
            &harness,
            "Increase per level",
            &["Smaller increase", "1.75 kmh", "Bigger increase"],
            &case,
        );
        // What they give, in a line that wraps inside the card, and the
        // Levels button beside it or under it, inside the card too.
        let right = harness.get_by_label("Treadmill").rect().right();
        let line = harness
            .get_by_label_contains("21 levels, 12.5 to 47.5 kmh, ")
            .rect();
        let levels = harness.get_by_label("Levels").rect();
        assert!(line.right() <= right + 0.5, "{case}: {line:?}");
        assert!(levels.right() <= right + 0.5, "{case}: Levels {levels:?}");
        assert!(!line.intersects(levels), "{case}: {line:?} {levels:?}");
        // Say at each new level, on Technical settings.
        harness.state_mut().open(Page::Technical);
        harness.run_steps(5);
        row_fits(
            &harness,
            "Say at each new level",
            &["The level", "Its speed", "Heart rate over the last level"],
            &case,
        );
    }
}
