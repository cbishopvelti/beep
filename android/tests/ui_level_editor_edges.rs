//! The levels pop-up at its edges, headlessly (`egui_kittest`, no pixels),
//! on the demo data, on a small phone with large text (320 dp wide, the
//! phone's font at 1.5): tables that run for hours at slow speeds still
//! fit, none of their cells over another; custom speeds that pass 25 km/h,
//! faster than a table can go, can be changed only in the levels a table
//! keeps (the rows past them dimmed, not buttons, a note saying so, and
//! Remove the last level off, as it would take off more than the last);
//! and the levels open to edit follow a change of the test's speeds made
//! meanwhile (on the watch, say), dropping a level being changed, and shut
//! when the speeds can't be edited. A file of its own: the text size comes
//! from `BEEP_FONT_SCALE`, which is the process's, and the process has one
//! store (`platform::open`).

use beep_android::sync::Input;
use beep_android::tables::{self, Prog};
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

/// A node's words: its value or its label.
fn words(n: &Node<'_>) -> Option<String> {
    let a = n.accesskit_node();
    a.value()
        .map(|v| v.to_string())
        .or_else(|| a.label().map(|l| l.to_string()))
        .filter(|w| !w.is_empty())
}

/// The pop-up titled `title`: the node that holds its title and Close.
fn modal<'t>(harness: &'t Harness<'_, App>, title: &'t str) -> Node<'t> {
    let mut n = harness.get_by_label(title);
    loop {
        let up = n.parent().expect("a pop-up with Close");
        if up
            .children_recursive()
            .any(|c| words(&c).as_deref() == Some("Close"))
        {
            return up;
        }
        n = up;
    }
}

/// Every piece of text and button in the pop-up inside the screen `width`
/// wide, none over another (a row's own button left out: it's under its
/// cells).
fn fits(harness: &Harness<'_, App>, title: &str, width: f32, case: &str) {
    let leaves: Vec<(String, Rect)> = modal(harness, title)
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter_map(|n| Some((words(&n)?, n.rect())))
        .filter(|(w, _)| !(w.starts_with("Show level ") || w.starts_with("Hide level ")))
        .collect();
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

#[test]
fn the_levels_pop_up_at_its_edges() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let width = 320.0;
    // SAFETY: the only test in this process, and nothing else reads the
    // environment while it's set.
    unsafe { std::env::set_var("BEEP_FONT_SCALE", "1.5") };
    let mut harness = Harness::builder()
        .with_size([width, 2000.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);

    // Tables that run for hours: 3 km/h x 99 (60.00 s a shuttle, 34:39:00
    // by the end) and 24.75 km/h x 99 on 50 m.
    for level in ["3x99", "24.75x99"] {
        let p = Prog::parse_text(&format!("t{}", vec![level; 21].join(";"))).unwrap();
        harness.state_mut().show_levels(50, p);
        harness.run_steps(5);
        fits(&harness, "50 m, custom table", width, level);
        click(&mut harness, "Close");
    }

    harness.state_mut().open(Page::Settings);
    harness.run_steps(5);

    // 14 +2: levels 7 to 21 are past 25 km/h, so a table keeps 6.
    let fast = Prog::custom(14.0, 2.0).unwrap();
    set(20, fast);
    harness.run_steps(3);
    click(&mut harness, "Levels");
    let title = "20 m, 14, 16, 18...";
    harness.get_by_label(title);
    open_row(&mut harness, 6);
    harness.get_by_label("Change level 6");
    for l in 7..=21 {
        open_row(&mut harness, l);
        harness.get_by_label(&format!("Hide level {l}"));
        assert!(
            harness
                .query_by_label(&format!("Change level {l}"))
                .is_none(),
            "level {l}"
        );
    }
    open_row(&mut harness, 1);
    harness.get_by_label_contains(
        "Levels 7 to 21 are over 25 kmh, faster than a table can go: a change here keeps levels \
         1 to 6.",
    );
    fits(&harness, title, width, "14 +2");
    // Remove the last level is off: it would take off 16.
    let remove = ["Remove the last level", "Remove last level"]
        .into_iter()
        .find(|r| harness.query_by_label(r).is_some())
        .expect("Remove the last level");
    click(&mut harness, remove);
    assert_eq!(store.test_settings().p, fast);
    assert!(tables::levels(store.test_settings().p) >= 6);
    // The editor on level 6, as it is.
    open_row(&mut harness, 6);
    click(&mut harness, "Change level 6");
    harness.get_by_label("Level 6");
    harness.get_by_label("24.0 kmh");
    click(&mut harness, "Cancel");
    click(&mut harness, "Close");

    // 8.5 +1: level 18 is 25.5 km/h.
    set(20, Prog::custom(8.5, 1.0).unwrap());
    harness.run_steps(3);
    click(&mut harness, "Levels");
    harness.get_by_label("20 m, 8.5, 9.5, 10.5...");
    open_row(&mut harness, 17);
    harness.get_by_label("Change level 17");
    open_row(&mut harness, 18);
    assert!(harness.query_by_label("Change level 18").is_none());
    harness.get_by_label_contains("Levels 18 to 21 are over 25 kmh");
    click(&mut harness, "Close");

    // The speeds change while level 2 is being changed (as the watch would
    // set them): the pop-up shows the new ones, the editor gone.
    set(20, Prog::custom(8.5, 0.5).unwrap());
    harness.run_steps(3);
    click(&mut harness, "Levels");
    harness.get_by_label("20 m, 8.5, 9, 9.5...");
    harness.state_mut().edit_level(2, 4);
    harness.run_steps(3);
    harness.get_by_label("Level 2");
    harness.get_by_label("12 shuttles, 1:36");
    let new = Prog::custom(10.0, 0.5).unwrap();
    set(20, new);
    harness.run_steps(3);
    harness.get_by_label("20 m, 10, 10.5, 11...");
    assert!(harness.query_by_label("Level 2").is_none());
    assert!(harness.query_by_label("20 m, 8.5, 9, 9.5...").is_none());
    assert_eq!(store.test_settings().p, new);
    // And the course.
    set(15, new);
    harness.run_steps(3);
    harness.get_by_label("15 m, 10, 10.5, 11...");
    // Speeds that can't be edited (a preset): it shuts.
    set(20, Prog::STANDARD);
    harness.run_steps(3);
    assert!(harness.query_by_label("20 m, 10, 10.5, 11...").is_none());
    assert!(harness.query_by_label("20 m, 8, 9, 9.5...").is_none());
    assert!(harness.state().back_step() != Some(ui::Back::Dialog));
}
