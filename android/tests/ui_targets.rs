//! Targets in the Levels pop-up (`egui_kittest`, no pixels, the demo
//! data), on a small phone with large text (320 dp, the phone's font at
//! 1.5) and at 411 dp and 1.0: a level with targets has a mark, a tap on
//! its row opens it under the row (one at a time) with its targets, the
//! police roles' that share a point in one line; Add a target opens the
//! target editor (its name typed, its level and shuttle stepped), Done
//! saves it (the phone's alone, nothing to the watch), a tap on it opens
//! it again to change or delete it, and Cancel and the back key drop a
//! change. With a target of the runner's own, Settings shows the bell and
//! the voice's switches even with the police roles off. A file of its own:
//! the text size comes from `BEEP_FONT_SCALE`, the process's.

use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::targets::Target;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui::Rect;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, Node};

fn set(m: u32, p: Prog) {
    platform::dispatch(Input::SetTest {
        m: Some(m),
        p: Some(p),
        gps: None,
        beep: None,
    });
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

/// A node's words: its value or its label.
fn words(n: &Node<'_>) -> Option<String> {
    let a = n.accesskit_node();
    a.value()
        .map(|v| v.to_string())
        .or_else(|| a.label().map(|l| l.to_string()))
        .filter(|w| !w.is_empty())
}

/// Everything with words in the pop-up titled `title` whose last button
/// is `button`, none over another (a row's own button, under its cells,
/// left out) and inside `width`.
fn fits(harness: &Harness<'_, App>, title: &str, button: &str, width: f32, case: &str) {
    let mut n = harness.get_by_label(title);
    let modal = loop {
        let up = n.parent().expect("a pop-up with its button");
        if up
            .children_recursive()
            .any(|c| words(&c).as_deref() == Some(button))
        {
            break up;
        }
        n = up;
    };
    let leaves: Vec<(String, Rect)> = modal
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter_map(|n| Some((words(&n)?, n.rect())))
        .filter(|(w, _)| {
            !(w.starts_with("Show level ")
                || w.starts_with("Hide level ")
                || w.starts_with("Change target "))
        })
        .collect();
    for (i, (w, r)) in leaves.iter().enumerate() {
        assert!(
            r.left() >= 0.0 && r.right() <= width,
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

fn on(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

const POLICE: &str = "UK police test, 15 m";

#[test]
fn targets_are_added_changed_and_deleted_in_the_levels() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}, {what}");
        platform::dispatch(Input::SetTargets(Vec::new()));
        set(15, Prog::POLICE);
        platform::dispatch(Input::SetRoles(true));
        let mut harness = Harness::builder()
            .with_size([width, 2000.0])
            .with_step_dt(1.0 / 30.0)
            .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
        harness.run_steps(3);
        harness.state_mut().open(Page::Settings);
        harness.run_steps(5);
        click(&mut harness, "Levels");
        harness.get_by_label(POLICE);

        // Level 5 opens to its targets: the police roles', those of a
        // point in one line.
        click(&mut harness, "Show level 5");
        harness.get_by_label("Hide level 5");
        harness.get_by_label("5.4 Officer, Marine unit, CBRN, Method of entry");
        harness.get_by_label("5.7 Dog handler, Mounted");
        harness.get_by_label("5.8 Cyclist");
        fits(&harness, POLICE, "Close", width, &case("level 5 open"));
        // One open at a time; a tap shuts it.
        click(&mut harness, "Show level 1");
        assert!(harness.query_by_label("Hide level 5").is_none());
        harness.get_by_label("Show level 5");
        harness.get_by_label("No targets on this level.");
        click(&mut harness, "Hide level 1");
        assert!(harness.query_by_label("Add a target").is_none());

        // Add a target on level 5: no name, no Done.
        click(&mut harness, "Show level 5");
        platform::take_sent();
        click(&mut harness, "Add a target");
        harness.get_by_label("New target");
        harness.get_by_label("9 of 9");
        harness.get_by_label("5.9");
        harness.get_by_label("Done").click();
        harness.run_steps(3);
        harness.get_by_label("New target");
        assert!(store.test_settings().targets.is_empty());
        // Named, three shuttles earlier: 5.6.
        harness.get_by_label("Target name").click();
        harness.run_steps(2);
        harness.get_by_label("Target name").type_text("My best");
        harness.run_steps(2);
        for _ in 0..3 {
            click(&mut harness, "Earlier shuttle");
        }
        harness.get_by_label("6 of 9");
        harness.get_by_label("37 shuttles, 555 m, 3:47 in.");
        fits(
            &harness,
            "New target",
            "Done",
            width,
            &case("the target editor"),
        );
        click(&mut harness, "Done");
        assert!(harness.query_by_label("New target").is_none());
        assert_eq!(
            store.test_settings().targets,
            [Target::new(5, 6, "My best").unwrap()]
        );
        assert!(
            platform::take_sent().is_empty(),
            "{}",
            case("the phone's alone")
        );
        harness.get_by_label("Change target 5.6 My best");
        fits(
            &harness,
            POLICE,
            "Close",
            width,
            &case("with one of my own"),
        );

        // Changed: a shuttle later. Cancel and the back key drop it.
        click(&mut harness, "Change target 5.6 My best");
        harness.get_by_label("Change target");
        click(&mut harness, "Later shuttle");
        click(&mut harness, "Cancel");
        harness.get_by_label("Change target 5.6 My best");
        click(&mut harness, "Change target 5.6 My best");
        click(&mut harness, "Later shuttle");
        harness.key_press(egui::Key::BrowserBack);
        harness.run_steps(3);
        assert!(harness.query_by_label("Change target").is_none());
        harness.get_by_label(POLICE);
        assert_eq!(store.test_settings().targets[0].shuttle, 6);
        click(&mut harness, "Change target 5.6 My best");
        click(&mut harness, "Later shuttle");
        click(&mut harness, "Done");
        harness.get_by_label("Change target 5.7 My best");
        assert_eq!(store.test_settings().targets[0].shuttle, 7);
        // To level 6: the level's open after.
        click(&mut harness, "Change target 5.7 My best");
        click(&mut harness, "Higher level");
        harness.get_by_label("7 of 9");
        click(&mut harness, "Done");
        harness.get_by_label("Hide level 6");
        harness.get_by_label("Change target 6.7 My best");

        // Settings, behind: the bell and the voice with the roles off.
        click(&mut harness, "Close");
        platform::dispatch(Input::SetRoles(false));
        harness.state_mut().open(Page::Technical);
        harness.run_steps(5);
        assert!(
            on(&harness, "Bell at each target and new PB"),
            "{}",
            case("the bell")
        );
        assert!(on(&harness, "Say each target and new PB"));

        // Deleted.
        harness.state_mut().open(Page::Settings);
        harness.run_steps(5);
        click(&mut harness, "Levels");
        click(&mut harness, "Show level 6");
        click(&mut harness, "Change target 6.7 My best");
        click(&mut harness, "Delete");
        assert!(store.test_settings().targets.is_empty());
        assert!(
            harness
                .query_by_label("Change target 6.7 My best")
                .is_none()
        );
        harness.get_by_label("No targets on this level.");
        click(&mut harness, "Close");
        harness.state_mut().open(Page::Technical);
        harness.run_steps(5);
        // (Still there with none: for a personal best.)
        assert!(on(&harness, "Bell at each target and new PB"));
    }
}
