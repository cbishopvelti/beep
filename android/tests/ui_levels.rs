//! Every level of the test in a pop-up, headlessly (`egui_kittest`, no
//! pixels), on the demo data, on a small phone with large text (320 dp
//! wide, the phone's font at 1.5, past the 1.3 the app keeps to) and at
//! 411 dp and 1.0: Settings' Levels button opens it, a row a level (21 for
//! the standard test, 13 for the UK police test, its standard for officers
//! said under them) in seven columns, Lasts (how long each level takes) right of
//! Time, that fit inside it, none over another, the headings
//! short where the full ones don't fit; the Test page's Levels button
//! opens it too. Close, the back key and a tap outside each shut it. The
//! rows scroll inside it on a short screen, and a drag on it doesn't move
//! the page behind it or pull it to sync. A file of its own: the text size
//! comes from `BEEP_FONT_SCALE`, which is the process's, and the process
//! has one store (`platform::open`).

use beep_android::sync::Input;
use beep_android::tables::Prog;
use beep_android::ui::{App, Back, Page};
use beep_android::{health, platform, ui};
use egui::{Pos2, Rect, Vec2};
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

/// The pop-up titled `title`: the node that holds its title and its Close
/// button, and nothing of the page behind it.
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

/// Everything with words in the pop-up titled `title`.
fn leaves(harness: &Harness<'_, App>, title: &str) -> Vec<(String, Rect)> {
    modal(harness, title)
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter_map(|n| Some((words(&n)?, n.rect())))
        .collect()
}

/// The table's lines, top first, each its cells left to right: the
/// headings, then a row a level (the lines of seven; a row's own button,
/// `Show level 2`, is not a cell).
fn table(harness: &Harness<'_, App>, title: &str) -> Vec<Vec<String>> {
    let mut lines: Vec<(f32, Vec<(f32, String)>)> = Vec::new();
    for (w, r) in leaves(harness, title) {
        if w.starts_with("Show level ") || w.starts_with("Hide level ") {
            continue;
        }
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

fn row(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|c| c.to_string()).collect()
}

/// What the pop-up's insides cover: everything with words in it.
fn bounds(harness: &Harness<'_, App>, title: &str) -> Rect {
    leaves(harness, title)
        .into_iter()
        .fold(Rect::NOTHING, |all, (_, r)| all.union(r))
}

/// The pop-up's every piece of text and button inside it (from its
/// title's left to its Close button's right, which are its insides'
/// edges), and it inside the screen `width` wide; none over another.
fn fits(harness: &Harness<'_, App>, title: &str, width: f32, case: &str) {
    let left = harness.get_by_label(title).rect().left();
    let right = modal(harness, title)
        .children_recursive()
        .find(|n| words(n).as_deref() == Some("Close"))
        .unwrap()
        .rect()
        .right();
    assert!(
        left >= 0.0 && right <= width,
        "{case}: the pop-up ({left} to {right}) is off the screen"
    );
    // (A row that can be tapped is a button under its cells.)
    let leaves: Vec<(String, Rect)> = leaves(harness, title)
        .into_iter()
        .filter(|(w, _)| !(w.starts_with("Show level ") || w.starts_with("Hide level ")))
        .collect();
    assert!(leaves.len() > 20, "{case}: {leaves:?}");
    for (i, (w, r)) in leaves.iter().enumerate() {
        assert!(
            r.left() >= left - 0.5 && r.right() <= right + 0.5,
            "{case}: {w:?} {r:?} is outside the pop-up ({left} to {right})"
        );
        for (v, s) in &leaves[i + 1..] {
            assert!(
                !r.shrink(0.5).intersects(s.shrink(0.5)),
                "{case}: {w:?} {r:?} is over {v:?} {s:?}"
            );
        }
    }
}

/// Taps at `at`.
fn tap(harness: &mut Harness<'_, App>, at: Pos2) {
    harness.drag_at(at);
    harness.step();
    harness.drop_at(at);
    harness.run_steps(3);
}

/// Drags from `from` by `by` over 20 frames, and lets go.
fn drag(harness: &mut Harness<'_, App>, from: Pos2, by: Vec2) {
    harness.drag_at(from);
    for i in 1..=20 {
        harness.hover_at(from + by * (i as f32 / 20.0));
    }
    harness.step();
    harness.drop_at(from + by);
    harness.run_steps(3);
}

const STANDARD: &str = "20 m, 8, 9, 9.5...";
const POLICE: &str = "UK police test, 15 m";

#[test]
fn every_level_in_a_pop_up_on_small_and_large_text() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}, {what}");
        set(20, Prog::STANDARD);
        let mut harness = Harness::builder()
            .with_size([width, 2000.0])
            .with_step_dt(1.0 / 30.0)
            .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
        harness.run_steps(3);
        harness.state_mut().open(Page::Settings);
        harness.run_steps(5);

        // Settings' line, and its button opens every level.
        harness.get_by_label_contains("21 levels, 8.0 to 18.5 kmh, 22 min");
        assert!(harness.query_by_label(STANDARD).is_none());
        harness.get_by_label("Levels").click();
        harness.run_steps(3);
        assert_eq!(harness.state().back_step(), Some(Back::Dialog));
        let rows = table(&harness, STANDARD);
        assert_eq!(
            rows.len(),
            22,
            "{}: {rows:?}",
            case("the headings and 21 rows")
        );
        // The full headings where they fit; short ones where they don't.
        let heads = if width < 400.0 {
            ["Lvl", "kmh", "Sh", "s", "Time", "Lasts", "m"]
        } else {
            [
                "Level", "kmh", "Shuttles", "s each", "Time", "Lasts", "Metres",
            ]
        };
        assert_eq!(rows[0], row(&heads), "{}", case("headings"));
        assert_eq!(
            rows[1],
            row(&["1", "8.0", "7", "9.00", "1:03", "1:03", "140"])
        );
        // Lasts: between one row's Time and the next's.
        assert_eq!(
            rows[2],
            row(&["2", "9.0", "8", "8.00", "2:07", "1:04", "300"])
        );
        assert_eq!(
            rows[21],
            row(&["21", "18.5", "16", "3.89", "22:01", "1:02", "4940"]),
            "{}",
            case("the last level")
        );
        harness.get_by_label(
            "Tap a level for its targets. Time and metres are by the end of each level.",
        );
        fits(&harness, STANDARD, width, &case("the standard test"));
        // Close shuts it.
        harness.get_by_label("Close").click();
        harness.run_steps(3);
        assert!(harness.query_by_label(STANDARD).is_none());
        assert_eq!(harness.state().back_step(), Some(Back::ToTest));

        // The police test: its 13 levels, the standard for officers, and
        // what the levels past it are. The back key shuts it.
        harness.get_by_label("UK police (15 m)").click();
        harness.run_steps(3);
        harness.get_by_label_contains("13 levels, 7.8 to 14.0 kmh, 10 min");
        harness.get_by_label("Levels").click();
        harness.run_steps(3);
        let rows = table(&harness, POLICE);
        assert_eq!(rows.len(), 14, "{}: {rows:?}", case("13 rows"));
        assert_eq!(
            rows[1],
            row(&["1", "7.8", "7", "6.9", "0:48", "0:48", "105"])
        );
        assert_eq!(
            rows[5],
            row(&["5", "9.8", "9", "5.5", "4:03", "0:50", "600"])
        );
        assert_eq!(
            rows[13],
            row(&["13", "14.0", "12", "3.9", "10:19", "0:46", "1875"])
        );
        harness.get_by_label_contains(
            "Tap a level for its targets. 5.4 (35 shuttles, 525 m, 3:35) is the standard for \
             officers.",
        );
        harness.get_by_label_contains(
            "Levels 6 and up are the table as it's commonly published, not the College of \
             Policing's own figures.",
        );
        fits(&harness, POLICE, width, &case("the police test"));
        harness.key_press(egui::Key::BrowserBack);
        harness.run_steps(3);
        assert!(harness.query_by_label(POLICE).is_none());
        assert_eq!(harness.state().page(), &Page::Settings, "only the pop-up");

        // The Test page's button, beside the test; a tap outside shuts it.
        harness.get_by_label("8.5, 9").click();
        harness.run_steps(3);
        harness.state_mut().open(Page::Test);
        harness.run_steps(15);
        let line = harness
            .get_by_label_contains("15 m · 8.5, 9.0, 9.5... kmh")
            .rect();
        let button = harness.get_by_label("Levels").rect();
        assert!(button.right() <= width + 0.5 && !line.intersects(button));
        harness.get_by_label("Levels").click();
        harness.run_steps(3);
        let title = "15 m, 8.5, 9, 9.5...";
        let rows = table(&harness, title);
        assert_eq!(rows.len(), 22);
        assert_eq!(
            rows[1],
            row(&["1", "8.5", "10", "6.35", "1:04", "1:04", "150"])
        );
        assert_eq!(rows[21][..3], row(&["21", "18.5", "21"]));
        fits(&harness, title, width, &case("8.5, 9.0, 9.5... on 15 m"));
        let frame = bounds(&harness, title);
        tap(&mut harness, Pos2::new(width / 2.0, frame.bottom() + 40.0));
        assert!(
            harness.query_by_label(title).is_none(),
            "{}",
            case("tapped outside")
        );
        assert_eq!(harness.state().page(), &Page::Test);
        // A tap inside doesn't.
        harness.get_by_label("Levels").click();
        harness.run_steps(3);
        tap(&mut harness, frame.center());
        harness.get_by_label(title);
        harness.key_press(egui::Key::BrowserBack);
        harness.run_steps(3);
        assert!(harness.query_by_label(title).is_none());
    }

    // A short screen: the rows scroll inside the pop-up, under headings
    // that stay, and a drag on it moves nothing behind it.
    set(20, Prog::STANDARD);
    let mut harness = Harness::builder()
        .with_size([320.0, 640.0])
        .with_step_dt(1.0 / 60.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);
    harness.state_mut().open(Page::Settings);
    harness.run_steps(5);
    let behind = harness.get_by_label("Distance").rect();
    harness.get_by_label("Levels").click();
    harness.run_steps(3);
    let top = harness.get_by_label(STANDARD).rect().top();
    let close = harness.get_by_label("Close").rect().bottom();
    assert!(
        top >= 0.0 && close <= 640.0,
        "on the screen: {top} to {close}"
    );
    let note = harness
        .get_by_label("Tap a level for its targets. Time and metres are by the end of each level.")
        .rect();
    let head = harness.get_by_label("Lvl").rect();
    let last = |h: &Harness<'_, App>| {
        h.get_all_by_label("21")
            .map(|n| n.rect())
            .find(|r| r.left() < head.right() + 4.0)
            .unwrap()
    };
    assert!(
        last(&harness).top() >= note.top(),
        "below the fold at first"
    );
    drag(
        &mut harness,
        Pos2::new(160.0, note.top() - 20.0),
        Vec2::new(0.0, -600.0),
    );
    let r = last(&harness);
    assert!(
        r.bottom() <= note.top() + 0.5 && r.top() >= head.bottom() - 0.5,
        "scrolled to: {r:?}, between {head:?} and {note:?}"
    );
    assert_eq!(
        harness.get_by_label("Lvl").rect(),
        head,
        "the headings stay"
    );
    harness.get_by_label("Close").click();
    harness.run_steps(3);
    assert_eq!(
        harness.get_by_label("Distance").rect(),
        behind,
        "the page didn't move"
    );

    // On Watch, where a pull down syncs: not with the pop-up open.
    harness.state_mut().open(Page::Watch);
    harness.run_steps(3);
    harness.state_mut().show_levels(20, Prog::STANDARD);
    harness.run_steps(3);
    platform::take_sent();
    let frame = bounds(&harness, STANDARD);
    drag(
        &mut harness,
        frame.center() - Vec2::new(0.0, 100.0),
        Vec2::new(0.0, 200.0),
    );
    assert!(harness.query_by_label("Release to sync").is_none());
    assert!(harness.query_by_label("Syncing...").is_none());
    let sent = platform::take_sent();
    assert!(
        sent.iter().all(|l| !l.contains("beeptest-sync")),
        "{sent:?}"
    );
    // Nor a swipe across it open the menu.
    drag(&mut harness, Pos2::new(10.0, 300.0), Vec2::new(250.0, 0.0));
    assert_ne!(harness.state().back_step(), Some(Back::Menu));
    harness.get_by_label(STANDARD);
}
