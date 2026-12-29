//! The progress chart's own page, clicked through headlessly
//! (`egui_kittest`, no pixels) on the demo data: a tap on Results' chart
//! opens it, its range chips show the results of the dates they cover, a
//! dot picked shows its result's card, which opens the result, and back
//! goes from the result to the chart and from the chart to Results. A
//! file of its own: the process has one store (`platform::open`).

use beep_android::store::Store;
use beep_android::ui::progress::Range;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::sync::Arc;

fn store() -> Arc<Store> {
    let dir = Box::leak(Box::new(tempfile::tempdir().unwrap()));
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    platform::open(dir.path()).unwrap()
}

/// Whether the chip `label` is the one chosen.
fn on(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn the_chart_opens_on_its_own_page_with_a_range_and_its_dots_results() {
    let store = store();
    let mut app = App::new(store.clone());
    app.open(Page::Results);
    let mut harness = Harness::builder()
        .with_size([411.0, 891.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), app);
    harness.run_steps(3);

    // Tapping Results' chart opens it.
    harness.get_by_label("Open the progress chart").click();
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Progress);
    harness.get_by_label("Progress chart");
    assert!(on(&harness, "All time"));
    let all = store.results().len();
    harness.get_by_label(&format!("{all} results"));
    harness.get_by_label("Tap a dot to see its result.");

    // Each range: the results of its dates alone (the demo's span five
    // months, so the last month has fewer and the year has them all).
    let now = health::now_s();
    let mut counts = Vec::new();
    for r in Range::CHIPS {
        harness.get_by_label(r.label()).click();
        harness.run_steps(3);
        assert_eq!(harness.state().progress_state().0, r);
        assert!(on(&harness, r.label()));
        let n = store
            .results()
            .iter()
            .filter(|x| {
                r.window(now)
                    .is_none_or(|(a, b)| (a..=b).contains(&x.entry.t.div_euclid(1000)))
            })
            .count();
        let words = match n {
            0 => None,
            1 => Some("1 result".to_string()),
            n => Some(format!("{n} results")),
        };
        match words {
            Some(w) => {
                harness.get_by_label(&w);
            }
            None => {
                harness.get_by_label_contains("No results in the last");
            }
        }
        counts.push(n);
    }
    assert!(counts[0] < counts[3], "{counts:?}");
    assert_eq!(counts[3], all);
    assert_eq!(counts[4], all);

    // A dot picked: its result's card, which opens the result; back comes
    // here, with the range and the dot kept, and back again to Results.
    harness.state_mut().show_progress(Range::Months3, true);
    harness.run_steps(3);
    let newest = store.results().into_iter().next().unwrap();
    assert_eq!(
        harness.state().progress_state(),
        (Range::Months3, std::slice::from_ref(&newest.entry.f))
    );
    assert!(
        harness
            .query_by_label("Tap a dot to see its result.")
            .is_none()
    );
    harness
        .get_by_label_contains(&format!("Result {}", newest.entry.score_text()))
        .click();
    harness.run_steps(3);
    assert_eq!(
        harness.state().page(),
        &Page::Result(newest.entry.f.clone())
    );
    assert!(harness.state_mut().back());
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Progress);
    assert!(on(&harness, "3 months"));
    assert_eq!(
        harness.state().progress_state().1,
        std::slice::from_ref(&newest.entry.f)
    );
    harness.get_by_label("Back").click();
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Results);

    // A result opened from Results goes back to Results, not the chart.
    harness
        .get_by_label_contains(&format!("Result {}", newest.entry.score_text()))
        .click();
    harness.run_steps(3);
    assert!(harness.state_mut().back());
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Results);

    // A dot two tests share: the newest one's, at the chart's right end,
    // with another type's on it. A tap on it shows both.
    ui::demo::share_dots(&store, now).unwrap();
    harness.state_mut().show_progress(Range::All, false);
    harness.run_steps(3);
    let chart = harness.get_by_label("Progress chart").rect();
    let mut y = chart.top();
    while harness.state().progress_state().1.is_empty() {
        assert!(y < chart.bottom(), "no dot at the chart's right end");
        let at = egui::pos2(chart.right() - 9.0, y);
        harness.hover_at(at);
        harness.drag_at(at);
        harness.drop_at(at);
        harness.run_steps(3);
        y += 10.0;
    }
    let picked = harness.state().progress_state().1.to_vec();
    assert_eq!(picked.len(), 2, "{picked:?}");
    assert_eq!(harness.get_all_by_label_contains("Result ").count(), 2);
}
