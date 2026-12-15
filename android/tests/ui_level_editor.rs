//! Editing the levels of custom speeds, headlessly (`egui_kittest`, no
//! pixels), on the demo data, on a small phone with large text (320 dp
//! wide, the phone's font at 1.5) and at 411 dp and 1.0: with Speeds on
//! Custom, Settings' Levels button opens the levels to edit (a row a
//! button); a tap on level 2 opens the level editor on top, whose big + for
//! shuttles shows the level's new time as it goes, and Done puts it in the
//! table: level 2's shuttles and Lasts change, every later row's Time moves
//! by exactly what it gained and its Metres by the shuttles', the rows
//! before stay as they were, and the speeds are a table of the user's own,
//! saved and pending for the watch (which, from before 0.0.10, isn't sent
//! it). Cancel, the back key and a tap outside the editor drop its change
//! and leave the levels open. Remove the last level and Add a level (the
//! editor on a new level after the last, which Done adds); Settings then
//! says "Your own table", with Start again from a starting speed in place
//! of the steppers, which asks first and goes back to custom speeds. The
//! Test page's Levels stay read-only and say where to change them. A file
//! of its own: the text size comes from `BEEP_FONT_SCALE`, which is the
//! process's, and the process has one store (`platform::open`).

use beep_android::sync::Input;
use beep_android::tables::{self, Prog};
use beep_android::ui::{App, Back, Page};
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

/// A node's words: its value or its label.
fn words(n: &Node<'_>) -> Option<String> {
    let a = n.accesskit_node();
    a.value()
        .map(|v| v.to_string())
        .or_else(|| a.label().map(|l| l.to_string()))
        .filter(|w| !w.is_empty())
}

/// The pop-up titled `title` whose last button is `button`: the node that
/// holds them both.
fn modal<'t>(harness: &'t Harness<'_, App>, title: &'t str, button: &str) -> Node<'t> {
    let mut n = harness.get_by_label(title);
    loop {
        let up = n.parent().expect("a pop-up with its button");
        if up
            .children_recursive()
            .any(|c| words(&c).as_deref() == Some(button))
        {
            return up;
        }
        n = up;
    }
}

/// Everything with words in that pop-up (a row's own button left out:
/// it's under its cells).
fn leaves(harness: &Harness<'_, App>, title: &str, button: &str) -> Vec<(String, Rect)> {
    modal(harness, title, button)
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter_map(|n| Some((words(&n)?, n.rect())))
        .filter(|(w, _)| !(w.starts_with("Show level ") || w.starts_with("Hide level ")))
        .collect()
}

/// The levels' rows, top first, each its seven cells left to right (the
/// headings first).
fn table(harness: &Harness<'_, App>, title: &str) -> Vec<Vec<String>> {
    let mut lines: Vec<(f32, Vec<(f32, String)>)> = Vec::new();
    for (w, r) in leaves(harness, title, "Close") {
        let y = r.center().y;
        match lines.iter_mut().find(|(at, _)| (at - y).abs() < 1.0) {
            Some((_, cells)) => cells.push((r.left(), w)),
            None => lines.push((y, vec![(r.left(), w)])),
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
        .into_iter()
        .filter(|(_, cells)| cells.len() == 7)
        .map(|(_, mut cells)| {
            cells.sort_by(|a, b| a.0.total_cmp(&b.0));
            cells.into_iter().map(|(_, w)| w).collect()
        })
        .collect()
}

/// Every piece of text and button in the pop-up inside the screen `width`
/// wide, none over another.
fn fits(harness: &Harness<'_, App>, title: &str, button: &str, width: f32, case: &str) {
    let leaves = leaves(harness, title, button);
    assert!(leaves.len() > 5, "{case}: {leaves:?}");
    for (i, (w, r)) in leaves.iter().enumerate() {
        assert!(
            r.left() >= 0.0 && r.right() <= width + 0.5,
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

/// "m:ss" as seconds.
fn secs(t: &str) -> i32 {
    let (m, s) = t.split_once(':').unwrap();
    m.parse::<i32>().unwrap() * 60 + s.parse::<i32>().unwrap()
}

fn click(harness: &mut Harness<'_, App>, label: &str) {
    harness.get_by_label(label).click();
    harness.run_steps(3);
}

/// Opens level `l`'s row (an accordion: shut, a tap opens it), where its
/// Change level button is, when it can be changed.
fn open_row(harness: &mut Harness<'_, App>, l: u32) {
    if harness.query_by_label(&format!("Show level {l}")).is_some() {
        click(harness, &format!("Show level {l}"));
    }
}

const CUSTOM: &str = "20 m, 8.5, 9, 9.5...";
const TABLE: &str = "20 m, custom table";

#[test]
fn the_levels_of_custom_speeds_are_edited_a_level_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let custom = Prog::custom(8.5, 0.5).unwrap();
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}, {what}");
        set(20, custom);
        let mut harness = Harness::builder()
            .with_size([width, 2000.0])
            .with_step_dt(1.0 / 30.0)
            .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
        harness.run_steps(3);
        harness.state_mut().open(Page::Settings);
        harness.run_steps(5);

        // Settings' Levels opens them to edit: a row a button.
        click(&mut harness, "Levels");
        let was = table(&harness, CUSTOM);
        assert_eq!(
            was.len(),
            22,
            "{}: {was:?}",
            case("the headings and 21 rows")
        );
        assert_eq!(was[0][5], "Lasts");
        assert_eq!(
            was[2],
            ["2", "9.0", "8", "8.00", "2:12", "1:04", "320"],
            "{}",
            case("level 2")
        );
        harness.get_by_label_contains("Tap a level for its targets, or to change it.");
        fits(
            &harness,
            CUSTOM,
            "Close",
            width,
            &case("the levels to edit"),
        );
        for l in 1..=21 {
            harness.get_by_label(&format!("Show level {l}"));
        }

        // Level 2 in the editor: 4 more shuttles, its time as it goes.
        open_row(&mut harness, 2);
        click(&mut harness, "Change level 2");
        assert_eq!(harness.state().back_step(), Some(Back::Dialog));
        harness.get_by_label("Level 2");
        harness.get_by_label("8 shuttles, 1:04");
        for _ in 0..4 {
            click(&mut harness, "More shuttles");
        }
        harness.get_by_label("12 shuttles, 1:36");
        harness.get_by_label("8.00 s a shuttle. Level 2 ends at 2:44, 400 m in.");
        fits(
            &harness,
            "Level 2",
            "Done",
            width,
            &case("the level editor"),
        );
        // Behind it, nothing yet.
        assert_eq!(table(&harness, CUSTOM), was);
        // Cancel drops it; so do the back key and a tap outside.
        click(&mut harness, "Cancel");
        assert!(harness.query_by_label("Level 2").is_none());
        assert_eq!(table(&harness, CUSTOM), was, "{}", case("cancelled"));
        open_row(&mut harness, 2);
        click(&mut harness, "Change level 2");
        click(&mut harness, "More shuttles");
        harness.key_press(egui::Key::BrowserBack);
        harness.run_steps(3);
        assert!(harness.query_by_label("Level 2").is_none());
        assert_eq!(table(&harness, CUSTOM), was, "{}", case("the back key"));
        assert_eq!(store.test_settings().p, custom);
        open_row(&mut harness, 2);
        click(&mut harness, "Change level 2");
        click(&mut harness, "More shuttles");
        let editor = harness.get_by_label("Level 2").rect();
        harness.drag_at(egui::pos2(width / 2.0, editor.top() - 40.0));
        harness.step();
        harness.drop_at(egui::pos2(width / 2.0, editor.top() - 40.0));
        harness.run_steps(3);
        assert!(harness.query_by_label("Level 2").is_none());
        assert_eq!(table(&harness, CUSTOM), was, "{}", case("a tap outside"));

        // Done: level 2's shuttles and Lasts change, every later level
        // ends 32 s later and 80 m further, the one before as it was.
        platform::take_sent();
        open_row(&mut harness, 2);
        click(&mut harness, "Change level 2");
        for _ in 0..4 {
            click(&mut harness, "More shuttles");
        }
        click(&mut harness, "Done");
        assert!(harness.query_by_label("Level 2").is_none());
        let now = table(&harness, TABLE);
        assert_eq!(now.len(), 22, "{}", case("after Done"));
        assert_eq!(now[1], was[1], "level 1 as it was");
        assert_eq!(now[2], ["2", "9.0", "12", "8.00", "2:44", "1:36", "400"]);
        for l in 3..=21 {
            let (a, b) = (&was[l], &now[l]);
            assert_eq!(b[..4], a[..4], "level {l}'s speed and shuttles");
            assert_eq!(
                secs(&b[4]) - secs(&a[4]),
                32,
                "level {l}'s Time: {a:?} {b:?}"
            );
            assert_eq!(b[5], a[5], "level {l}'s Lasts");
            let metres = |r: &Vec<String>| r[6].parse::<u32>().unwrap();
            assert_eq!(metres(b), metres(a) + 80, "level {l}'s Metres");
        }
        // Saved as the test's speeds: a table, pending for a watch that
        // can't take one yet (the demo's watch app is older), not sent.
        let (s, pending) = store.test_settings_pending();
        let Prog::Table(t) = s.p else {
            panic!("{:?}", s.p)
        };
        assert_eq!((t.levels(), t.shuttles(2), t.speed(2)), (21, 12, 9.0));
        assert_eq!(t.shuttles(3), tables::shuttles(20, custom)[2]);
        assert!(pending.p);
        if !store.watch_state().table {
            let sent = platform::take_sent();
            assert!(sent.iter().all(|l| !l.contains("\"p\":\"t")), "{sent:?}");
        }

        // The speed: 0.5 km/h a step.
        open_row(&mut harness, 3);
        click(&mut harness, "Change level 3");
        click(&mut harness, "Faster");
        harness.get_by_label("10.0 kmh");
        click(&mut harness, "Slower");
        click(&mut harness, "Slower");
        harness.get_by_label("9.0 kmh");
        click(&mut harness, "Cancel");

        // Remove the last level, then add one: the editor on level 21,
        // from level 20 by its step, and Done adds it.
        click(&mut harness, "Remove the last level");
        assert_eq!(table(&harness, TABLE).len(), 21);
        click(&mut harness, "Add a level");
        harness.get_by_label("New level 21");
        harness.get_by_label("18.5 kmh");
        fits(
            &harness,
            "New level 21",
            "Done",
            width,
            &case("a new level"),
        );
        click(&mut harness, "Done");
        let rows = table(&harness, TABLE);
        assert_eq!(rows.len(), 22);
        assert_eq!(rows[21][..3], ["21", "18.5", "16"]);
        // 21 is the most.
        click(&mut harness, "Add a level");
        assert!(harness.query_by_label("New level 22").is_none());
        fits(
            &harness,
            TABLE,
            "Close",
            width,
            &case("a table of the user's own"),
        );
        click(&mut harness, "Close");
        assert_eq!(harness.state().back_step(), Some(Back::ToTest));

        // Settings says it's the user's own, and Start again takes the
        // steppers' place.
        harness.get_by_label_contains("Your own table: 21 levels, 8.5 to 18.5 kmh, ");
        assert!(harness.query_by_label("Starting speed").is_none());
        assert!(harness.query_by_label("Faster start").is_none());

        // The Test page's Levels: read-only, and say where to change them.
        harness.state_mut().open(Page::Test);
        harness.run_steps(15);
        click(&mut harness, "Levels");
        harness.get_by_label(TABLE);
        open_row(&mut harness, 2);
        harness.get_by_label("Hide level 2");
        harness.get_by_label("Add a target");
        assert!(harness.query_by_label("Change level 2").is_none());
        harness.get_by_label_contains("To change a level: Settings, then Levels.");
        harness.key_press(egui::Key::BrowserBack);
        harness.run_steps(3);
        assert!(harness.query_by_label(TABLE).is_none());

        // Start again asks first; Cancel keeps the table.
        harness.state_mut().open(Page::Settings);
        harness.run_steps(5);
        click(&mut harness, "Start again from a starting speed");
        harness.get_by_label("Start again from a starting speed?");
        click(&mut harness, "Cancel");
        assert!(store.test_settings().p.is_table());
        click(&mut harness, "Start again from a starting speed");
        harness.get_by_label_contains("8.5 kmh at level 1, 0.5 kmh more each level");
        click(&mut harness, "Start again");
        harness.run_steps(3);
        assert_eq!(store.test_settings().p, custom, "{}", case("started again"));
        harness.get_by_label("Starting speed");
        harness.get_by_label_contains("21 levels, 8.5 to 18.5 kmh");
    }
}
