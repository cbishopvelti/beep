//! The UK police 15 m test on a small phone with large text (320 dp wide,
//! the phone's font at 1.5, past the 1.3 the app keeps to; and at 411 dp
//! and 1.0), headlessly (`egui_kittest`, no pixels), on the demo data:
//! Settings' Speeds offers it; choosing it fixes Distance at 15 m, shown
//! with why and not a choice, and the line under it gives its levels and
//! the standard for officers (5.4), with the Levels button; the switch
//! under the chips picks the printed times (p 5) and back; it goes to a watch app that
//! has it (0.0.8's `police`), and not to one without it (0.0.7), which the
//! section says, with the update button; another Speeds frees Distance
//! again. The Test page names it, and a test of it on the watch is shown
//! by its table: level 5, shuttle 5 of 9, 9.9 km/h, then 5.4 when it's
//! stopped. Every piece of text and every button is inside the screen,
//! and none is over another. A file of its own: the text size comes from
//! `BEEP_FONT_SCALE`, which is the process's, and the process has one store
//! (`platform::open`).

use beep_android::run::{self, Phase};
use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui, watch_app};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

fn extras(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The watch says `state`: version `v`, on the police test or not, and
/// with the police test (`police` "1") or not.
fn watch_says(v: &str, m: &str, p: &str, police: bool) {
    let store = platform::store().unwrap();
    let hist = store.watch_history().hist.to_string();
    let mut e = extras(&[
        ("event", "state"),
        ("v", v),
        ("m", m),
        ("gps", "false"),
        ("p", p),
        ("live", "1"),
        ("run", ""),
        ("hist", &hist),
        ("del", ""),
    ]);
    if police {
        e.insert("police".into(), "1".into());
        // 0.0.24 on: six presets, the printed times being the sixth.
        if v != "0.0.8" {
            e.insert("presets".into(), "6".into());
        }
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

fn phase() -> Phase {
    let store = platform::store().unwrap();
    platform::test_snapshot(&store.watch_state(), &store.test_settings()).phase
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

const PRINTED: &str = "Printed times for levels 1 to 5, not the recording's";
const WHY: &str = "The UK police test is always run on 15 m.";
const STANDARD: &str = "5.4 (35 shuttles, 525 m, 3:36) is the standard for officers.";

#[test]
fn the_police_test_in_settings_and_on_the_test_page() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let carried = watch_app::carried().unwrap().version.clone();
    for (i, (width, scale)) in [(320.0, 1.5), (411.0, 1.0)].into_iter().enumerate() {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}, {what}");
        // The demo's watch: the Beep Test this app carries, which has it.
        watch_says(&carried, "20", "0", true);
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

        // Speeds offers it; Distance is a choice until it's chosen.
        assert!(!chosen(&harness, "UK police (15 m)"));
        assert!(chosen(&harness, "20 m"));
        assert!(harness.query_by_label_contains(WHY).is_none());
        harness.get_by_label("UK police (15 m)").click();
        harness.run_steps(3);
        assert!(chosen(&harness, "UK police (15 m)"), "{}", case("chosen"));
        let set = store.test_settings();
        assert_eq!((set.m, set.p), (15, Prog::POLICE));
        // To this watch, which has it: 15 m and the police test, as one.
        assert_eq!(
            sets(),
            ["\x10GB({\"t\":\"beeptest-set\",\"m\":15,\"p\":3})\n"]
        );
        // Distance: 15 m, shown, not a choice, and why.
        assert!(
            harness.query_by_label("20 m").is_none(),
            "{}",
            case("no 20 m")
        );
        assert!(harness.query_by_label("Other").is_none());
        let fixed = harness.get_by_label("15 m");
        assert_eq!(fixed.accesskit_node().toggled(), None, "not a choice");
        harness.get_by_label_contains(WHY);
        // What it gives in a line, the standard for officers and the Levels
        // button, inside the card.
        let right = harness.get_by_label("Treadmill").rect().right();
        for line in [
            "17 levels, 7.9 to 15.8 kmh, 14 min",
            STANDARD,
            "Levels",
            WHY,
        ] {
            // (The Levels button by its whole name: "Levels on the test
            // ring" has the word too.)
            let r = match line {
                "Levels" => harness.get_by_label(line).rect(),
                _ => harness.get_by_label_contains(line).rect(),
            };
            assert!(
                r.right() <= right + 0.5,
                "{}: {line} {r:?}",
                case("summary")
            );
        }
        nothing_overlaps(&harness, width, &case("Settings, the police test"));
        watch_says(&carried, "15", "3", true);
        harness.run_steps(3);
        assert!(!store.test_settings_pending().1.any());

        // The switch under the chips: the College's printed times for
        // levels 1 to 5, sent as p 5; the chip stays lit, and the standard
        // is a second sooner. Off again, the recording's.
        platform::take_sent();
        let switch = harness.get_by_label(PRINTED);
        assert_eq!(
            switch.accesskit_node().toggled(),
            Some(egui::accesskit::Toggled::False)
        );
        switch.click();
        harness.run_steps(3);
        assert_eq!(store.test_settings().p, Prog::POLICE_DOC);
        assert!(chosen(&harness, "UK police (15 m)"), "{}", case("printed"));
        assert!(chosen(&harness, PRINTED));
        assert_eq!(
            sets(),
            ["\x10GB({\"t\":\"beeptest-set\",\"m\":15,\"p\":5})\n"]
        );
        harness.get_by_label_contains("3:35) is the standard for officers.");
        nothing_overlaps(&harness, width, &case("Settings, printed times"));
        watch_says(&carried, "15", "5", true);
        harness.run_steps(3);
        assert_eq!(store.test_settings().p, Prog::POLICE_DOC);
        harness.get_by_label(PRINTED).click();
        harness.run_steps(3);
        assert_eq!(store.test_settings().p, Prog::POLICE);
        assert_eq!(
            sets(),
            ["\x10GB({\"t\":\"beeptest-set\",\"m\":15,\"p\":3})\n"]
        );
        watch_says(&carried, "15", "3", true);
        harness.run_steps(3);
        assert!(!store.test_settings_pending().1.any());

        // A watch app without it (0.0.7), which takes the phone's place
        // (nothing was pending) with the standard progression: choosing the
        // police test again makes it the phone's, said so with the update
        // button, and it isn't sent.
        watch_says("0.0.7", "15", "0", false);
        harness.run_steps(3);
        assert!(chosen(&harness, "15 m") && chosen(&harness, "8, 9"));
        platform::take_sent();
        harness.get_by_label("UK police (15 m)").click();
        harness.run_steps(3);
        assert_eq!(store.test_settings().p, Prog::POLICE, "the phone's");
        let sent = sets();
        assert!(sent.iter().all(|l| !l.contains("\"p\":3")), "{sent:?}");
        harness.get_by_label_contains("too old for the UK police test");
        harness.get_by_label("Update the watch app");
        assert!(store.test_settings_pending().1.p);
        nothing_overlaps(&harness, width, &case("Settings, a watch without it"));
        // Another Speeds frees Distance (still 15 m), and the note goes.
        harness.get_by_label("8, 9").click();
        harness.run_steps(3);
        assert!(chosen(&harness, "15 m") && !chosen(&harness, "UK police (15 m)"));
        harness.get_by_label("20 m");
        harness.get_by_label("Other");
        assert!(harness.query_by_label_contains(WHY).is_none());
        assert!(harness.query_by_label_contains("too old").is_none());
        assert_eq!(store.test_settings().m, 15);
        harness.get_by_label("UK police (15 m)").click();
        harness.run_steps(3);
        let sent = sets();
        assert!(sent.iter().all(|l| !l.contains("\"p\":3")), "{sent:?}");
        assert_eq!(store.test_settings().p, Prog::POLICE, "the phone's");
        // The watch updated: it goes.
        watch_says(&carried, "15", "0", true);
        harness.run_steps(3);
        assert_eq!(sets(), ["\x10GB({\"t\":\"beeptest-set\",\"p\":3})\n"]);
        watch_says(&carried, "15", "3", true);
        harness.run_steps(3);

        // The Test page names it, ready.
        harness.state_mut().open(Page::Test);
        harness.run_steps(5);
        assert_eq!(phase(), Phase::Ready);
        harness.get_by_label("15 m · UK police test");
        harness.get_by_label("Start");
        nothing_overlaps(&harness, width, &case("Test page, ready"));
        // A test of it on the watch, 3 s past 5.4 (215.71 s): level 5, the
        // fifth of its 9 shuttles, 9.9 km/h, from its table.
        let f = format!("beeptest.{}.csv", 1_800_000_000 + i);
        platform::from_watch(&extras(&[
            ("event", "live"),
            ("st", "run"),
            ("f", &f),
            ("m", "15"),
            ("p", "3"),
            ("gps", "false"),
            ("t", "218.71"),
            ("bpm", "176"),
            ("gs", ""),
        ]));
        harness.run_steps(3);
        assert_eq!(phase(), Phase::Running);
        harness.get_by_label_contains("Level 5 of 10, shuttle 5/9, ");
        harness.get_by_label("9.9 kmh");
        harness.get_by_label("♥ 176 bpm");
        nothing_overlaps(&harness, width, &case("Test page, running"));
        // Stopped there: 5.4, the standard.
        platform::dispatch(Input::Test(run::Input::Stop { cancel: false }));
        harness.run_steps(3);
        assert_eq!(phase(), Phase::Done);
        harness.get_by_label("Done: 5.4");
        harness.get_by_label("UK police test");
        nothing_overlaps(&harness, width, &case("Test page, done"));
        platform::dispatch(Input::Test(run::Input::New));
        harness.run_steps(3);
    }
}
