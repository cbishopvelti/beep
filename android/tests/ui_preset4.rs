//! 8.5, 9.0, 9.5... (preset 4) in Settings on a small phone with large text
//! (320 dp wide, the phone's font at 1.5, past the 1.3 the app keeps to;
//! and at 411 dp and 1.0), headlessly (`egui_kittest`, no pixels), on the
//! demo data: Speeds shows its chips in order of speed, "8.5, 9" third,
//! wrapping inside the card; choosing it gives its levels in a line under
//! them
//! and sends it to a watch app that has it (0.0.9, five presets), on any
//! distance; to the police build's watch app (0.0.8, which says only
//! `police`) it isn't sent, the section says the watch app is too old,
//! with the update button, and it stays pending until the watch has it.
//! The Test page names it. Every piece of text and every button is inside
//! the screen, and none is over another. A file of its own: the text size
//! comes from `BEEP_FONT_SCALE`, which is the process's, and the process
//! has one store (`platform::open`).

use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui, watch_app};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

const SPEEDS: [&str; 6] = [
    "8, 9",
    "8, 8.5",
    "8.5, 9",
    "8.5, 9.5",
    "UK police (15 m)",
    "Custom",
];

/// The watch says `state`: version `v`, course `m`, speeds `p`, and how
/// many presets it has (`None`: the police build's, which says `police`
/// only).
fn watch_says(v: &str, m: &str, p: &str, presets: Option<&str>) {
    let store = platform::store().unwrap();
    let hist = store.watch_history().hist.to_string();
    let mut e: BTreeMap<String, String> = [
        ("event", "state"),
        ("v", v),
        ("m", m),
        ("gps", "false"),
        ("p", p),
        ("live", "1"),
        ("police", "1"),
        ("run", ""),
        ("hist", &hist),
        ("del", ""),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    if let Some(n) = presets {
        e.insert("presets".into(), n.into());
    }
    platform::from_watch(&e);
}

/// The `beeptest-set` lines sent since the last look.
fn sets() -> Vec<String> {
    platform::take_sent()
        .into_iter()
        .filter(|l| l.contains("beeptest-set"))
        .collect()
}

/// Whether the chip called `label` is drawn as the one chosen.
fn chosen(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// Every leaf with words (text, or a button's name) inside the screen
/// `width` wide, and none over another.
fn nothing_overlaps(harness: &Harness<'_, App>, width: f32, case: &str) {
    let leaves: Vec<(String, egui::Rect)> = harness
        .root()
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter_map(|n| {
            let a = n.accesskit_node();
            let words = a
                .value()
                .map(|v| v.to_string())
                .or_else(|| a.label().map(|l| l.to_string()))
                .filter(|w| !w.is_empty())?;
            Some((words, n.rect()))
        })
        .collect();
    assert!(leaves.len() > 5, "{case}: {leaves:?}");
    for (i, (w, r)) in leaves.iter().enumerate() {
        assert!(
            r.left() >= -0.5 && r.right() <= width + 0.5,
            "{case}: {w:?} {r:?} is off the screen"
        );
        for (v, s) in &leaves[i + 1..] {
            // Start's square has the menu's button in its corner, but the
            // ring in it, all that takes a tap, is clear of it.
            if w == "Start" && v == "Menu" {
                let away = (s.right_bottom() - r.center()).length();
                assert!(away >= r.width() / 2.0, "{case}: {r:?} is over {v:?} {s:?}");
                continue;
            }
            // Nor does Settings' tile, in its bottom right corner, cover the
            // ring: its rectangle does (`ring_buttons.rs`'s tests).
            if w == "Start" && v == "Settings" {
                continue;
            }
            assert!(
                !r.shrink(0.5).intersects(s.shrink(0.5)),
                "{case}: {w:?} {r:?} is over {v:?} {s:?}"
            );
        }
    }
}

/// The Speeds chips: in order of speed (reading order: left to right, row
/// by row), inside the card, under or beside the label and not over it.
fn speeds_in_order(harness: &Harness<'_, App>, case: &str) {
    let label = harness.get_by_label("Speeds").rect();
    let right = harness.get_by_label("Treadmill").rect().right();
    let rects: Vec<egui::Rect> = SPEEDS
        .iter()
        .map(|c| harness.get_by_label(c).rect())
        .collect();
    for (c, r) in SPEEDS.iter().zip(&rects) {
        assert!(!r.intersects(label), "{case}: {c} {r:?} is over Speeds");
        assert!(
            r.left() >= label.left() - 0.5 && r.right() <= right + 0.5,
            "{case}: {c} {r:?} is outside the card"
        );
    }
    for (i, w) in rects.windows(2).enumerate() {
        let next_row = w[1].top() >= w[0].bottom() - 0.5;
        let same_row_after =
            (w[1].center().y - w[0].center().y).abs() < 1.0 && w[1].left() >= w[0].right() - 0.5;
        assert!(
            next_row || same_row_after,
            "{case}: {} {:?} isn't after {} {:?}",
            SPEEDS[i + 1],
            w[1],
            SPEEDS[i],
            w[0]
        );
    }
}

#[test]
fn preset_4_in_settings_on_a_small_phone_with_large_text() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let carried = watch_app::carried().unwrap().version.clone();
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}, {what}");
        // The demo's watch: the Beep Test this app carries, which has it.
        watch_says(&carried, "20", "0", Some("5"));
        platform::dispatch(Input::SetTest {
            m: Some(20),
            p: Some(Prog::STANDARD),
            gps: None,
            beep: None,
        });
        let mut harness = Harness::builder()
            .with_size([width, 2000.0])
            .with_step_dt(1.0 / 30.0)
            .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
        harness.run_steps(3);
        harness.state_mut().open(Page::Settings);
        harness.run_steps(5);
        platform::take_sent();

        speeds_in_order(&harness, &case("the standard speeds"));
        assert!(chosen(&harness, "8, 9") && !chosen(&harness, "8.5, 9"));
        harness.get_by_label("8.5, 9").click();
        harness.run_steps(3);
        assert!(
            chosen(&harness, "8.5, 9") && !chosen(&harness, "8.5, 9.5"),
            "{}",
            case("chosen")
        );
        assert_eq!(store.test_settings().p, Prog::Preset(4));
        assert_eq!(
            sets(),
            ["\x10GB({\"t\":\"beeptest-set\",\"p\":4})\n"],
            "to this watch, which has it"
        );
        // Distance stays a choice: 20 m.
        assert!(chosen(&harness, "20 m"));
        harness.get_by_label("Other");
        speeds_in_order(&harness, &case("8.5, 9 chosen"));
        harness.get_by_label_contains("21 levels, 8.5 to 18.5 kmh, ");
        harness.get_by_label("Levels");
        nothing_overlaps(&harness, width, &case("Settings, 8.5, 9"));
        watch_says(&carried, "20", "4", Some("5"));
        harness.run_steps(3);
        assert!(!store.test_settings_pending().1.any());
        // 15 m keeps it.
        harness.get_by_label("15 m").click();
        harness.run_steps(3);
        assert_eq!(
            (store.test_settings().m, store.test_settings().p),
            (15, Prog::Preset(4))
        );
        assert_eq!(sets(), ["\x10GB({\"t\":\"beeptest-set\",\"m\":15})\n"]);
        watch_says(&carried, "15", "4", Some("5"));
        harness.run_steps(3);

        // The police build's watch app (0.0.8: police, no presets), which
        // takes the phone's place with 8.5, 9.5: choosing 8.5, 9 again makes
        // it the phone's, said so with the update button, and not sent.
        watch_says("0.0.8", "15", "2", None);
        harness.run_steps(3);
        assert!(chosen(&harness, "8.5, 9.5"));
        platform::take_sent();
        harness.get_by_label("8.5, 9").click();
        harness.run_steps(3);
        assert_eq!(store.test_settings().p, Prog::Preset(4), "the phone's");
        let sent = sets();
        assert!(sent.iter().all(|l| !l.contains("\"p\":4")), "{sent:?}");
        harness.get_by_label_contains("too old for this distance or these speeds");
        harness.get_by_label("Update the watch app");
        assert!(store.test_settings_pending().1.p);
        nothing_overlaps(&harness, width, &case("Settings, a watch without it"));
        // However often it says so.
        watch_says("0.0.8", "15", "2", None);
        harness.run_steps(3);
        assert!(store.test_settings_pending().1.p);
        assert!(sets().is_empty());
        // The Test page: it runs on the phone alone, and says why.
        harness.state_mut().open(Page::Test);
        harness.run_steps(5);
        harness.get_by_label("15 m · 8.5, 9.0, 9.5... kmh");
        harness.get_by_label_contains("too old to run tests with the phone");
        nothing_overlaps(&harness, width, &case("Test page, a watch without it"));
        // The watch updated: it goes.
        watch_says(&carried, "15", "2", Some("5"));
        harness.run_steps(3);
        assert_eq!(sets(), ["\x10GB({\"t\":\"beeptest-set\",\"p\":4})\n"]);
        watch_says(&carried, "15", "4", Some("5"));
        harness.run_steps(3);
        assert!(!store.test_settings_pending().1.any());
        harness.run_steps(3);
        assert!(
            harness
                .query_by_label_contains("too old to run tests")
                .is_none()
        );
        nothing_overlaps(&harness, width, &case("Test page, ready"));
    }
}
