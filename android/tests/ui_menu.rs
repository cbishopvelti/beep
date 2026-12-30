//! The slide-out menu under a finger, headlessly (`egui_kittest`, no
//! pixels, at 60 frames a second), on the demo data: dragged left it
//! follows the finger and, let go past a third of the way, shuts; a short
//! slow drag springs back open; a vertical drag doesn't move it, a tap on
//! the scrim shuts it, and a tap on a row still opens its page. A file of
//! its own: the process has one store (`platform::open`).

use beep_android::store::Store;
use beep_android::ui::{App, Back, Page};
use beep_android::{health, platform, ui};
use egui::{Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use std::sync::{Arc, OnceLock};

/// The menu's Settings row.
const SETTINGS: &str = "🏃   Settings";

/// The process's store, on the demo data: filled once, shared by the
/// tests here.
fn store() -> Arc<Store> {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
        dir
    });
    platform::open(dir.path()).unwrap()
}

/// Results, with the menu slid all the way out: the harness, and where its
/// Settings row is.
fn with_the_menu_open() -> (Harness<'static, App>, egui::Rect) {
    let mut harness = Harness::builder()
        .with_size([411.0, 900.0])
        .with_step_dt(1.0 / 60.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store()));
    harness.state_mut().open(Page::Results);
    harness.run_steps(3);
    harness.get_by_label("Menu").click();
    harness.run_steps(60);
    assert_eq!(harness.state().back_step(), Some(Back::Menu));
    let row = harness.get_by_label(SETTINGS).rect();
    (harness, row)
}

/// A finger pressed at `from`, moved by `by` over `frames` frames, and
/// held there (each event is a frame of its own).
fn drag(harness: &mut Harness<'_, App>, from: Pos2, by: Vec2, frames: usize) {
    harness.drag_at(from);
    for i in 1..=frames {
        harness.hover_at(from + by * (i as f32 / frames as f32));
    }
    harness.step();
}

fn is_shut(harness: &Harness<'_, App>) -> bool {
    harness.state().back_step() != Some(Back::Menu) && harness.query_by_label(SETTINGS).is_none()
}

#[test]
fn dragged_left_across_the_menu_it_follows_the_finger_and_shuts() {
    let (mut harness, row) = with_the_menu_open();
    // The menu is 320 wide here: 200 is past a third of it.
    let from = row.center();
    drag(&mut harness, from, Vec2::new(-200.0, 6.0), 12);
    let held = harness.get_by_label(SETTINGS).rect();
    assert!(
        (held.min.x - (row.min.x - 200.0)).abs() < 1.0,
        "with the finger: {held:?} from {row:?}"
    );
    harness.drop_at(from + Vec2::new(-200.0, 6.0));
    harness.run_steps(60);
    assert!(is_shut(&harness), "shut");
    // Let go over the Settings row: it wasn't a tap on it.
    assert_eq!(harness.state().page(), &Page::Results);
}

#[test]
fn let_go_after_a_short_slow_drag_it_springs_back_open() {
    let (mut harness, row) = with_the_menu_open();
    // 60 of its 320, over two thirds of a second.
    let from = row.center();
    drag(&mut harness, from, Vec2::new(-60.0, 0.0), 40);
    let held = harness.get_by_label(SETTINGS).rect();
    assert!((held.min.x - (row.min.x - 60.0)).abs() < 1.0, "{held:?}");
    harness.drop_at(from + Vec2::new(-60.0, 0.0));
    harness.run_steps(60);
    assert_eq!(harness.state().back_step(), Some(Back::Menu), "still open");
    let back = harness.get_by_label(SETTINGS).rect();
    assert!(
        (back.min.x - row.min.x).abs() < 0.5,
        "all the way: {back:?}"
    );
    assert_eq!(harness.state().page(), &Page::Results);
}

#[test]
fn a_vertical_drag_leaves_it_a_tap_on_the_scrim_shuts_it_and_rows_still_open() {
    let (mut harness, row) = with_the_menu_open();
    // Down the menu, a little left too: it stays where it is.
    let from = row.center();
    drag(&mut harness, from, Vec2::new(-30.0, 150.0), 12);
    let held = harness.get_by_label(SETTINGS).rect();
    assert!((held.min.x - row.min.x).abs() < 0.5, "{held:?}");
    harness.drop_at(from + Vec2::new(-30.0, 150.0));
    harness.run_steps(60);
    assert_eq!(harness.state().back_step(), Some(Back::Menu));

    // A tap on the scrim, right of the menu.
    harness.drag_at(Pos2::new(380.0, 500.0));
    harness.drop_at(Pos2::new(380.0, 500.0));
    harness.run_steps(60);
    assert!(is_shut(&harness));

    // Open again, a tap on Settings opens it.
    harness.get_by_label("Menu").click();
    harness.run_steps(60);
    harness.get_by_label(SETTINGS).click();
    harness.run_steps(60);
    assert_eq!(harness.state().page(), &Page::Settings);
    assert!(is_shut(&harness));
}

#[test]
fn on_the_test_page_its_button_is_in_the_rings_corner_and_scrolls_with_them() {
    let mut harness = Harness::builder()
        .with_size([411.0, 400.0])
        .with_step_dt(1.0 / 60.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store()));
    harness.state_mut().open(Page::Results);
    harness.run_steps(3);
    let place = harness.get_by_label("Menu").rect();
    harness.state_mut().open(Page::Test);
    harness.run_steps(3);
    // In the corner, its three lines (22 by 16.5) as far from the top as from
    // the left, a little higher than on the other pages; a tap opens the menu, and starts no
    // test, though the ring's square is under it.
    let menu = harness.get_by_label("Menu").rect();
    let lines = egui::Rect::from_center_size(menu.center(), Vec2::new(22.0, 16.5));
    assert!((lines.left() - lines.top()).abs() < 0.5, "{lines:?}");
    assert_eq!(menu.left(), place.left());
    assert!(menu.top() < place.top());
    let place = menu;
    let at = menu.right_bottom() - Vec2::splat(3.0);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run_steps(60);
    assert_eq!(harness.state().back_step(), Some(Back::Menu));
    // The same button over the menu shuts it.
    let both: Vec<egui::Rect> = harness
        .query_all_by_label("Menu")
        .map(|n| n.rect())
        .collect();
    assert_eq!(both, [place, place]);
    harness.drag_at(place.center());
    harness.drop_at(place.center());
    harness.run_steps(60);
    assert!(is_shut(&harness));
    assert_eq!(harness.state().page(), &Page::Test);

    // Scrolled a little, it opens the menu with its button on the screen.
    harness.hover_at(Pos2::new(205.0, 300.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(0.0, -15.0),
        modifiers: egui::Modifiers::NONE,
    });
    harness.run_steps(60);
    let menu = harness.get_by_label("Menu").rect();
    assert!(menu.top() < place.top() - 10.0, "{menu:?} from {place:?}");
    harness.drag_at(menu.center());
    harness.drop_at(menu.center());
    harness.run_steps(60);
    assert_eq!(harness.state().back_step(), Some(Back::Menu));
    let tops: Vec<f32> = (harness.query_all_by_label("Menu"))
        .map(|n| n.rect().top())
        .collect();
    assert!(tops.contains(&place.top()), "{tops:?}");
}
