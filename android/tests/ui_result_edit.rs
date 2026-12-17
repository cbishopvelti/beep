//! Editing a result's score, headlessly (`egui_kittest`, no pixels), on
//! the demo data, on a small phone with large text (320 dp wide, the
//! phone's font at 1.5) and at 411 dp and 1.0: Edit by the score opens the
//! score editor, whose Level and Shuttle steppers stay within the result's
//! own test (the standard test to 21.16, the UK police test to 17.14, a
//! custom table to its last level's last shuttle, 0.0 at the bottom of
//! each) and bring the shuttle into a new level's; it says what the score
//! gives and the recorded score. Cancel, the back key and a tap outside
//! drop the change. Done keeps it: the page, its card on Results and Best
//! go by it, the page says "Edited. Recorded: 9.1" and it's pending for the
//! watch (one the phone ran alone isn't: it's phone-only). Back to the
//! recorded score takes it off. A file of its own: the text size comes
//! from `BEEP_FONT_SCALE`, which is the process's, and the process has one
//! store (`platform::open`).

use beep_android::store::{Entry, LogState, Store};
use beep_android::tables::{self, Prog, Score};
use beep_android::ui::{App, Back, Page};
use beep_android::{health, platform, ui};
use egui::Rect;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, Node};
use std::sync::Arc;

const TITLE: &str = "Your score";

/// A node's words: its value or its label.
fn words(n: &Node<'_>) -> Option<String> {
    let a = n.accesskit_node();
    a.value()
        .map(|v| v.to_string())
        .or_else(|| a.label().map(|l| l.to_string()))
        .filter(|w| !w.is_empty())
}

/// The pop-up: the node that holds its title and Done.
fn modal<'t>(harness: &'t Harness<'_, App>) -> Node<'t> {
    let mut n = harness.get_by_label(TITLE);
    loop {
        let up = n.parent().expect("a pop-up with its button");
        if up
            .children_recursive()
            .any(|c| words(&c).as_deref() == Some("Done"))
        {
            return up;
        }
        n = up;
    }
}

/// Every piece of text and button in the pop-up inside the screen `width`
/// wide, none over another.
fn fits(harness: &Harness<'_, App>, width: f32, case: &str) {
    let leaves: Vec<(String, Rect)> = modal(harness)
        .children_recursive()
        .filter(|n| n.children().next().is_none())
        .filter_map(|n| Some((words(&n)?, n.rect())))
        .collect();
    assert!(leaves.len() >= 10, "{case}: {leaves:?}");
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

/// Whether the button `label` is on.
fn on(harness: &Harness<'_, App>, label: &str) -> bool {
    !harness.get_by_label(label).accesskit_node().is_disabled()
}

/// Taps `label` until it goes off (at most `most` times): how many taps.
fn all_the_way(harness: &mut Harness<'_, App>, label: &str, most: u32) -> u32 {
    let mut n = 0;
    while on(harness, label) {
        assert!(n < most, "{label} still on after {most}");
        click(harness, label);
        n += 1;
    }
    n
}

fn at(level: u32, shuttle: u32) -> Score {
    Score { level, shuttle }
}

/// What the pop-up says a score gives on `m` m with `p`.
fn gives(m: u32, p: Prog, s: Score) -> String {
    format!(
        "{}: {} m",
        s.text(),
        beep_android::store::edited_distance(m, s, p)
    )
}

/// A test the phone ran alone, scored `s`, on `m` m with `p`.
fn phone_result(store: &Store, t: i64, m: u32, p: Prog, s: Score) -> String {
    let f = format!("beepphone.{t}.csv");
    let entry = Entry {
        f: f.clone(),
        t: t * 1000,
        m,
        p,
        l: s.level,
        s: s.shuttle,
        d: beep_android::store::edited_distance(m, s, p),
        dur: 300,
        max: 0,
        avg: 0,
        late: None,
        tm: 0,
    };
    let log = format!(
        "start,{},0,{m}\n0.0,0,0,1,0,0.0\n1.0,0,0,1,0,2.0\n",
        t * 1000
    );
    store.add_phone_result(&entry, &log).unwrap();
    f
}

fn harness(store: &Arc<Store>, width: f32, f: &str) -> Harness<'static, App> {
    let mut app = App::new(store.clone());
    app.open(Page::Result(f.to_string()));
    let mut harness = Harness::builder()
        .with_size([width, 2000.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), app);
    harness.run_steps(4);
    harness
}

#[test]
fn a_results_score_is_edited_within_its_own_test() {
    let dir = tempfile::tempdir().unwrap();
    let now = health::now_s();
    ui::demo::fill(dir.path(), now, false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    let police = phone_result(&store, now - 7200, 15, Prog::POLICE, at(9, 2));
    let table = Prog::parse_text("t12x2;14.4x1;18x2").unwrap();
    let custom = phone_result(&store, now - 9000, 10, table, at(1, 1));
    // The newest on 20 m at the standard speeds, with its log.
    let watch = store
        .results()
        .into_iter()
        .find(|r| r.entry.m == 20 && r.entry.p == Prog::STANDARD && r.log == LogState::Complete)
        .unwrap();
    let f = watch.entry.f.clone();
    let rec = watch.score();
    assert!(rec.level >= 3, "{}", rec.text());
    for (width, scale) in [(320.0, 1.5), (411.0, 1.0)] {
        // SAFETY: the only test in this process, and nothing else reads
        // the environment while it's set.
        unsafe { std::env::set_var("BEEP_FONT_SCALE", format!("{scale}")) };
        let case = |what: &str| format!("{width} wide, text at {scale}, {what}");
        for g in [&f, &police, &custom] {
            platform::dispatch(beep_android::sync::Input::Edit {
                f: g.clone(),
                score: None,
            });
        }
        let mut harness = harness(&store, width, &f);

        // Edit sits by the score, clear of it and on the screen.
        let edit = harness.get_by_label("Edit").rect();
        let score = harness.get_by_label(&rec.text()).rect();
        assert!(!edit.intersects(score), "{}", case("Edit by the score"));
        assert!(edit.right() <= width, "{}", case("Edit on the screen"));
        assert!(harness.query_by_label_contains("Edited.").is_none());

        // Edit opens the editor on the score, saying what it gives.
        click(&mut harness, "Edit");
        assert_eq!(harness.state().back_step(), Some(Back::Dialog));
        harness.get_by_label(&gives(20, Prog::STANDARD, rec));
        assert!(harness.query_by_label_contains("Recorded:").is_none());
        fits(&harness, width, &case("the score editor"));

        // Cancel drops a change; so do the back key and a tap outside.
        click(&mut harness, "Level down");
        let down = tables::clamp_score(20, at(rec.level - 1, rec.shuttle), Prog::STANDARD);
        harness.get_by_label(&gives(20, Prog::STANDARD, down));
        harness.get_by_label(&format!("Recorded: {}", rec.text()));
        click(&mut harness, "Cancel");
        assert!(
            harness.query_by_label(TITLE).is_none(),
            "{}",
            case("Cancel")
        );
        click(&mut harness, "Edit");
        click(&mut harness, "Level down");
        harness.key_press(egui::Key::BrowserBack);
        harness.run_steps(3);
        assert!(harness.query_by_label(TITLE).is_none(), "{}", case("back"));
        assert_eq!(harness.state().page(), &Page::Result(f.clone()));
        click(&mut harness, "Edit");
        click(&mut harness, "Level down");
        let top = harness.get_by_label(TITLE).rect().top();
        harness.drag_at(egui::pos2(width / 2.0, top - 60.0));
        harness.step();
        harness.drop_at(egui::pos2(width / 2.0, top - 60.0));
        harness.run_steps(3);
        assert!(
            harness.query_by_label(TITLE).is_none(),
            "{}",
            case("outside")
        );
        assert_eq!(store.result(&f).unwrap().score(), rec);
        assert_eq!(store.result(&f).unwrap().edited, None);

        // The standard test's bounds: 21.16 at the top, 0.0 at the bottom
        // (where Shuttle has nowhere to go).
        click(&mut harness, "Edit");
        all_the_way(&mut harness, "Level up", 25);
        all_the_way(&mut harness, "Shuttle up", 20);
        harness.get_by_label(&gives(20, Prog::STANDARD, at(21, 16)));
        assert_eq!(gives(20, Prog::STANDARD, at(21, 16)), "21.16: 4940 m");
        assert!(!on(&harness, "Level up") && !on(&harness, "Shuttle up"));
        fits(&harness, width, &case("at the top"));
        assert_eq!(all_the_way(&mut harness, "Level down", 25), 21);
        harness.get_by_label("0.0: 0 m");
        assert!(!on(&harness, "Shuttle up") && !on(&harness, "Shuttle down"));
        // A level up from 0.0 is its first shuttle. A level run to its end
        // is the next level's 0: Shuttle goes from 8.1 down to 8.0 (7.10),
        // then 7.9, and up from 8.10 to 9.0 (8.11); a level down brings the
        // shuttle into the level's, 8.10 to 7.9.
        for _ in 0..8 {
            click(&mut harness, "Level up");
        }
        let std = |l, s| gives(20, Prog::STANDARD, at(l, s));
        harness.get_by_label(&std(8, 1));
        click(&mut harness, "Shuttle down");
        harness.get_by_label(&std(8, 0));
        click(&mut harness, "Shuttle down");
        harness.get_by_label(&std(7, 9));
        harness.get_by_label("Shuttle, of 10 in level 7");
        click(&mut harness, "Shuttle up");
        click(&mut harness, "Shuttle up");
        harness.get_by_label(&std(8, 1));
        for _ in 0..9 {
            click(&mut harness, "Shuttle up");
        }
        harness.get_by_label(&std(8, 10));
        harness.get_by_label("Shuttle, of 11 in level 8");
        click(&mut harness, "Shuttle up");
        harness.get_by_label(&std(9, 0));
        click(&mut harness, "Shuttle down");
        click(&mut harness, "Level down");
        harness.get_by_label(&std(7, 9));
        harness.get_by_label("Shuttle, of 10 in level 7");
        click(&mut harness, "Cancel");

        // Done keeps it: the page goes by it, says what was recorded, and
        // it's pending for the watch.
        click(&mut harness, "Edit");
        all_the_way(&mut harness, "Level up", 25);
        all_the_way(&mut harness, "Shuttle up", 20);
        click(&mut harness, "Done");
        harness.run_steps(3);
        assert!(harness.query_by_label(TITLE).is_none());
        let r = store.result(&f).unwrap();
        assert_eq!(
            (r.score(), r.recorded(), r.entry.d),
            (at(21, 16), rec, 4940)
        );
        assert!(r.edited.unwrap().pending);
        assert!(
            store
                .pending_edits()
                .contains(&(f.clone(), Some(at(21, 16))))
        );
        harness.get_by_label("21.16");
        harness.get_by_label(&format!("Edited. Recorded: {}", rec.text()));
        harness.get_by_label("4940 m");
        harness.get_by_label(if store.watch_state().edit {
            "It goes to the watch at the next sync."
        } else {
            "The watch shows the recorded score until its Beep Test app is updated."
        });
        // Best goes by it: 21.16 is the best there can be.
        assert_eq!(
            store.bests()[&(20, Prog::STANDARD, 0)],
            f,
            "{}",
            case("Best")
        );
        harness.get_by_label_contains("Best");
        let edited = harness
            .get_by_label(&format!("Edited. Recorded: {}", rec.text()))
            .rect();
        assert!(edited.right() <= width, "{}", case("the edited line"));
        // Its card on Results says so.
        harness.state_mut().open(Page::Results);
        harness.run_steps(4);
        harness.get_by_label_contains("Result 21.16 (edited) on 20 m");
        harness.get_by_label(&format!("Edited · recorded {}", rec.text()));
        harness.state_mut().open(Page::Result(f.clone()));
        harness.run_steps(4);

        // A new app on the store shows it (results.json keeping it across
        // a restart is store.rs's to test).
        let again = self::harness(&store, width, &f);
        again.get_by_label(&format!("Edited. Recorded: {}", rec.text()));
        drop(again);

        // Back to the recorded score takes it off.
        click(&mut harness, "Back to the recorded score");
        harness.run_steps(3);
        assert!(harness.query_by_label_contains("Edited.").is_none());
        harness.get_by_label(&rec.text());
        assert_eq!(store.result(&f).unwrap().edited, None);
        assert!(store.pending_edits().contains(&(f.clone(), None)));

        // The police test's bounds: 17.14, on 15 m; Done on a test the
        // phone ran alone is done (nothing for the watch).
        harness.state_mut().open(Page::Result(police.clone()));
        harness.run_steps(4);
        click(&mut harness, "Edit");
        harness.get_by_label(&gives(15, Prog::POLICE, at(9, 2)));
        all_the_way(&mut harness, "Level up", 15);
        all_the_way(&mut harness, "Shuttle up", 15);
        harness.get_by_label("17.14: 2670 m");
        harness.get_by_label("Recorded: 9.2");
        fits(&harness, width, &case("the police test"));
        click(&mut harness, "Done");
        harness.run_steps(3);
        let r = store.result(&police).unwrap();
        assert_eq!((r.score(), r.entry.d), (at(17, 14), 2670));
        assert!(!r.edited.unwrap().pending);
        assert!(store.pending_edits().iter().all(|(g, _)| g != &police));
        harness.get_by_label("Edited. Recorded: 9.2");
        assert!(
            harness
                .query_by_label_contains("goes to the watch")
                .is_none()
        );
        assert!(
            harness
                .query_by_label_contains("until its Beep Test")
                .is_none()
        );

        // A custom table: 3 levels of 2, 1 and 2 shuttles on 10 m.
        harness.state_mut().open(Page::Result(custom.clone()));
        harness.run_steps(4);
        click(&mut harness, "Edit");
        // Level 2's one shuttle is 3.0: 2.0 is its only score.
        click(&mut harness, "Level up");
        harness.get_by_label("2.0: 20 m");
        click(&mut harness, "Shuttle up");
        harness.get_by_label("3.0: 30 m");
        click(&mut harness, "Shuttle down");
        harness.get_by_label("2.0: 20 m");
        assert_eq!(all_the_way(&mut harness, "Level up", 5), 1);
        assert_eq!(all_the_way(&mut harness, "Shuttle up", 5), 2);
        harness.get_by_label("3.2: 50 m");
        click(&mut harness, "Done");
        harness.run_steps(3);
        assert_eq!(store.result(&custom).unwrap().score(), at(3, 2));
        harness.get_by_label("Edited. Recorded: 1.1");
    }
}
