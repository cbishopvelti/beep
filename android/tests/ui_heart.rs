//! The runner's age and heart rates, on a small phone with large text
//! (320 dp wide, the phone's font at 1.5) and at 411 dp and 1.0, headlessly
//! (`egui_kittest`, no pixels), on the demo data: Settings' "Heart rate"
//! starts with nothing set; the age's first tap sets it and both rates from
//! it, another moves them with it, and either rate can then be changed (and
//! is kept); a test that saw a rate past the saved one is asked about
//! ("Keep" isn't asked again until the rate changes, "Update to" takes it),
//! the maximum and then the resting rate; and the Test page shows the
//! watch's heart rate with its percentage and zone, with no pop-up over a
//! running test. Every piece of text and every button is inside the screen,
//! and none is over another. A file of its own: the text size comes from
//! `BEEP_FONT_SCALE`, which is the process's, and the process has one store
//! (`platform::open`).

use beep_android::heart::{self, Heart, Suggest, Which};
use beep_android::run::Phase;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

fn extras(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The watch's `live` for its test `f`, `t` s in, with a heart rate.
fn live_run(f: &str, t: f64, bpm: u32) {
    platform::from_watch(&extras(&[
        ("event", "live"),
        ("st", "run"),
        ("f", f),
        ("m", "20"),
        ("p", "0"),
        ("gps", "false"),
        ("t", &format!("{t:.2}")),
        ("bpm", &bpm.to_string()),
        ("gs", ""),
    ]));
}

fn phase() -> Phase {
    let store = platform::store().unwrap();
    platform::test_snapshot(&store.watch_state(), &store.test_settings()).phase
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
            assert!(
                !r.shrink(0.5).intersects(s.shrink(0.5)),
                "{case}: {w:?} {r:?} is over {v:?} {s:?}"
            );
        }
    }
}

/// Saves `h` as Settings would, with nothing turned down, and has the app
/// read it.
fn set(dir: &std::path::Path, h: Heart) {
    let store = platform::store().unwrap();
    let _ = std::fs::remove_file(dir.join("heart.json"));
    heart::save(&store, h).unwrap();
    platform::changed();
}

const AGE: &str = "Age";
const RESTING: &str = "Resting heart rate, bpm";
const MAXIMUM: &str = "Maximum heart rate, bpm";

/// What the box `name` holds.
fn shown(harness: &Harness<'_, App>, name: &str) -> String {
    harness
        .get_all_by_label(name)
        .find_map(|n| n.value())
        .unwrap_or_else(|| panic!("no box {name}"))
}

/// Taps the box `name` and types `text` into it, then Done.
fn type_into(harness: &mut Harness<'_, App>, name: &str, text: &str) {
    let node = harness
        .get_all_by_label(name)
        .find(|n| n.value().is_some())
        .unwrap();
    node.click();
    harness.run_steps(2);
    for c in text.chars() {
        let node = harness
            .get_all_by_label(name)
            .find(|n| n.value().is_some())
            .unwrap();
        node.type_text(&c.to_string());
        harness.run_steps(2);
    }
    harness.key_press(egui::Key::Enter);
    harness.run_steps(4);
}

const MAX_TITLE: &str = "Update your maximum heart rate?";
const MIN_TITLE: &str = "Update your resting heart rate?";

#[test]
fn the_age_the_rates_the_question_and_the_percentage() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    for (i, (width, scale)) in [(320.0, 1.5), (411.0, 1.0)].into_iter().enumerate() {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}, {what}");
        set(dir.path(), Heart::default());
        let mut harness = Harness::builder()
            .with_size([width, 2400.0])
            .with_step_dt(1.0 / 30.0)
            .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
        harness.run_steps(3);
        // Nothing set: nothing asked, whatever the tests saw.
        assert!(harness.query_by_label(MAX_TITLE).is_none());
        harness.state_mut().open(Page::Settings);
        harness.run_steps(5);

        // Nothing set yet: the boxes are empty.
        harness.get_by_label("Heart rate");
        for name in [AGE, RESTING, MAXIMUM] {
            assert_eq!(shown(&harness, name), "", "{}", case(name));
        }
        // The age's first tap: 30, and both rates from it.
        harness.get_by_label("Older").click();
        harness.run_steps(4);
        assert_eq!(shown(&harness, AGE), "30");
        assert_eq!(shown(&harness, RESTING), "65");
        assert_eq!(shown(&harness, MAXIMUM), "190");
        harness.get_by_label_contains("At 30: resting 65, maximum 190 (220 less your age).");
        assert_eq!(
            heart::load(&store),
            Heart {
                age: Some(30),
                min: Some(65),
                max: Some(190)
            },
            "{}",
            case("saved")
        );
        // The age moves both with it, typed or stepped.
        type_into(&mut harness, AGE, "40");
        assert_eq!(shown(&harness, AGE), "40");
        assert_eq!(shown(&harness, MAXIMUM), "180");
        harness.get_by_label_contains("At 40: resting 65, maximum 180");
        assert_eq!(heart::load(&store).max, Some(180), "{}", case("typed age"));
        type_into(&mut harness, AGE, "30");
        harness.get_by_label("Older").click();
        harness.run_steps(4);
        assert_eq!(shown(&harness, AGE), "31");
        assert_eq!(shown(&harness, MAXIMUM), "189");
        // Either rate can then be changed, and the age keeps its own.
        harness.get_by_label("Higher maximum").click();
        harness.run_steps(4);
        harness.get_by_label("Higher maximum").click();
        harness.run_steps(4);
        harness.get_by_label("Lower resting").click();
        harness.run_steps(4);
        assert_eq!(shown(&harness, MAXIMUM), "191");
        assert_eq!(shown(&harness, RESTING), "64");
        assert_eq!(
            heart::load(&store),
            Heart {
                age: Some(31),
                min: Some(64),
                max: Some(191)
            }
        );
        // Or typed: one past the range is brought into it when the box is
        // left.
        type_into(&mut harness, RESTING, "52");
        type_into(&mut harness, MAXIMUM, "250");
        assert_eq!(shown(&harness, RESTING), "52");
        assert_eq!(shown(&harness, MAXIMUM), "230");
        assert_eq!(
            heart::load(&store),
            Heart {
                age: Some(31),
                min: Some(52),
                max: Some(230)
            },
            "{}",
            case("typed rates")
        );
        type_into(&mut harness, RESTING, "64");
        type_into(&mut harness, MAXIMUM, "191");
        assert_eq!(heart::load(&store).max, Some(191));
        // Inside the card, and nothing over anything.
        let right = harness.get_by_label("Beep on the phone").rect().right();
        for name in ["Older", "Higher resting", "Higher maximum"] {
            let r = harness.get_by_label(name).rect();
            assert!(r.right() <= right + 0.5, "{}: {name} {r:?}", case("card"));
        }
        nothing_overlaps(&harness, width, &case("Settings, heart rate"));

        // What the demo's tests saw: above a maximum of 150 and below a
        // resting rate of 120.
        let low = Heart {
            age: Some(31),
            min: Some(60),
            max: Some(150),
        };
        set(dir.path(), low);
        let Some(Suggest {
            which: Which::Max,
            seen,
            saved: 150,
        }) = heart::refresh(&store, &store.results())
        else {
            panic!("{}", case("the demo goes past 150"));
        };
        assert!((151..=230).contains(&seen), "{seen}");
        harness.run_steps(4);
        harness.get_by_label(MAX_TITLE);
        harness.get_by_label_contains(&format!("reach {seen} bpm, above the maximum of 150"));
        for name in [
            MAX_TITLE.to_string(),
            "Keep 150".into(),
            format!("Update to {seen}"),
        ] {
            let r = harness.get_by_label(&name).rect();
            assert!(
                r.left() >= 0.0 && r.right() <= width,
                "{}: {name} {r:?}",
                case("the question")
            );
        }
        // Keep: kept, and not asked again.
        harness.get_by_label("Keep 150").click();
        harness.run_steps(6);
        assert!(
            harness.query_by_label(MAX_TITLE).is_none(),
            "{}",
            case("kept")
        );
        assert_eq!(heart::load(&store).max, Some(150));
        assert_eq!(heart::refresh(&store, &store.results()), None);
        // A changed maximum is asked about afresh; Update takes what was
        // seen, and there's nothing more to ask.
        harness.get_by_label("Higher maximum").click();
        harness.run_steps(6);
        assert_eq!(heart::load(&store).max, Some(151));
        if seen > 151 {
            harness.get_by_label(MAX_TITLE);
            harness.get_by_label(&format!("Update to {seen}")).click();
            harness.run_steps(6);
            assert_eq!(heart::load(&store).max, Some(seen), "{}", case("updated"));
        }
        assert!(harness.query_by_label(MAX_TITLE).is_none());
        assert_eq!(shown(&harness, MAXIMUM), seen.to_string());
        // The resting rate the same way.
        set(
            dir.path(),
            Heart {
                age: Some(31),
                min: Some(120),
                max: Some(230),
            },
        );
        harness.run_steps(4);
        harness.get_by_label(MIN_TITLE);
        let Some(Suggest {
            which: Which::Min,
            seen: lowest,
            saved: 120,
        }) = heart::refresh(&store, &store.results())
        else {
            panic!("{}", case("the demo starts below 120"));
        };
        harness.get_by_label(&format!("Update to {lowest}")).click();
        harness.run_steps(6);
        assert!(harness.query_by_label(MIN_TITLE).is_none());
        assert_eq!(heart::load(&store).min, Some(lowest));

        // The Test page: the watch's heart rate, how hard that is and its
        // zone. 151 of 180 is 84%: zone 4.
        harness.state_mut().open(Page::Test);
        harness.run_steps(4);
        let f = format!("beeptest.{}.csv", health::now_s() + i as i64 + 1);
        live_run(&f, 83.07, 151);
        harness.run_steps(6);
        assert_eq!(phase(), Phase::Running);
        // With no maximum: the heart rate alone.
        set(dir.path(), Heart::default());
        harness.run_steps(4);
        harness.get_by_label("♥ 151 bpm");
        assert!(harness.query_by_label_contains("Zone").is_none());
        // The test's heart rate so far, in the box: its average, lowest
        // and highest (all 151 yet), and under the box its graph.
        for name in ["Avg bpm", "Min bpm", "Max bpm"] {
            harness.get_by_label(name);
        }
        assert_eq!(harness.query_all_by_label("151").count(), 3);
        harness.get_by_label("Heart rate so far, bpm");
        // A maximum the demo's tests went past, set mid-test: the
        // percentage, and no pop-up over a running test.
        set(
            dir.path(),
            Heart {
                age: None,
                min: Some(60),
                max: Some(180),
            },
        );
        harness.run_steps(4);
        harness.get_by_label("♥ 151 bpm");
        harness.get_by_label("84%  Zone 4 · Hard");
        assert!(
            harness.query_by_label(MAX_TITLE).is_none(),
            "{}",
            case("no question mid-test")
        );
        nothing_overlaps(&harness, width, &case("the Test page"));
        live_run(&f, 90.0, 176);
        harness.run_steps(4);
        harness.get_by_label("98%  Zone 5 · Maximum");
        // (More than run::SLEW_MAX_S on, so the page's clock moves there
        // at once and the reading is a new sample.)
        live_run(&f, 93.0, 80);
        harness.run_steps(4);
        harness.get_by_label("44%  Below zone 1");
        // The highest and the lowest heard; the average between them.
        harness.get_by_label("176");
        harness.get_by_label("80");
        assert_eq!(harness.query_all_by_label("151").count(), 0);
        nothing_overlaps(&harness, width, &case("the Test page, below zone 1"));
        // The watch's test ends: back to ready, for the next size.
        platform::from_watch(&extras(&[
            ("event", "live"),
            ("st", "idle"),
            ("f", &f),
            ("end", "cancelled"),
        ]));
        harness.run_steps(6);
        assert_ne!(phase(), Phase::Running);
    }
}
