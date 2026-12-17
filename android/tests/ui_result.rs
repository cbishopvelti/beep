//! Clicks through Results and a result headlessly (`egui_kittest`, no
//! pixels), on the demo data: opening a result, the confidence option,
//! sharing on the desktop, the back key, and deleting with the confirm.
//! A file of its own: the process has one store (`platform::open`).

use beep_android::store::{LogState, Store};
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, platform, ui};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// The process's store, on the demo data: filled once, shared by the
/// tests here (which each leave alone what the other looks at).
fn store() -> Arc<Store> {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    let dir = DIR.get_or_init(|| {
        let dir = tempfile::tempdir().unwrap();
        ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
        dir
    });
    platform::open(dir.path()).unwrap()
}

/// Held by a test that deletes a result, and by one that counts them all:
/// the tests run at once, on the one store, and a count taken while
/// another test deletes is one off. (A test that fails while holding it
/// leaves it poisoned: the others carry on.)
fn the_whole_list() -> MutexGuard<'static, ()> {
    static LIST: Mutex<()> = Mutex::new(());
    LIST.lock().unwrap_or_else(|e| e.into_inner())
}

fn harness() -> (Arc<Store>, Harness<'static, App>) {
    let store = store();
    let mut app = App::new(store.clone());
    app.open(Page::Results);
    let mut harness = Harness::builder()
        .with_size([411.0, 2400.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), app);
    harness.run_steps(3);
    (store, harness)
}

#[test]
fn open_a_result_share_it_go_back_and_delete_one() {
    let _list = the_whole_list();
    let (store, mut harness) = harness();
    // The first frame asked the watch.
    assert!(platform::progress().active() || !platform::progress().words().is_empty());
    harness.get_by_label("Progress");

    // The newest result with its log: open its card.
    let newest = store
        .results()
        .into_iter()
        .find(|r| r.log == LogState::Complete)
        .unwrap();
    let card = format!(
        "Result {} on {} m",
        newest.entry.score_text(),
        newest.entry.m
    );
    harness.get_by_label_contains(&card).click();
    harness.run_steps(3);
    assert_eq!(
        harness.state().page(),
        &Page::Result(newest.entry.f.clone())
    );
    harness.get_by_label("Share TCX");
    harness.get_by_label("Levels");

    // The option, then a TCX: the desktop writes it to exports/ and says
    // where. It leaves out the readings below 50% (the demo's logs have
    // some), as beeplog.js's toTCX(log, {minConfidence: 50}) does.
    harness
        .get_by_label("Leave out low-confidence heart rate readings (<50%)")
        .click();
    harness.run_steps(2);
    harness.get_by_label("Share TCX").click();
    harness.run_steps(2);
    harness.get_by_label_contains("Written to ");
    let log = store.log(&newest.entry.f).unwrap();
    let want = beep_android::beeplog::to_tcx(&log, 50.0).unwrap();
    assert_ne!(
        want,
        beep_android::beeplog::to_tcx(&log, 0.0).unwrap(),
        "the demo log has low-confidence readings"
    );
    let tcx: Vec<_> = std::fs::read_dir(store.dir().join("exports"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tcx"))
        .collect();
    assert_eq!(tcx.len(), 1);
    assert_eq!(std::fs::read_to_string(tcx[0].path()).unwrap(), want);
    // A CSV has every reading, whatever the option.
    harness.get_by_label("Share CSV").click();
    harness.run_steps(2);
    harness.get_by_label_contains("Written to ");
    let exported: Vec<_> = std::fs::read_dir(store.dir().join("exports"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    assert!(exported.iter().any(|f| f.ends_with(".csv")), "{exported:?}");

    // The back key: back to Results, then to Test, the page the app opens
    // on. There it leaves the app (Android moves it to the background), and
    // Escape does nothing.
    let left = platform::left();
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(2);
    assert_eq!(harness.state().page(), &Page::Results);
    assert_eq!(platform::left(), left, "back to Results doesn't leave");
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(2);
    assert_eq!(harness.state().page(), &Page::Test);
    assert_eq!(platform::left(), left, "back to Test doesn't leave");
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(2);
    assert_eq!(harness.state().page(), &Page::Test);
    assert_eq!(platform::left(), left + 1, "back on Test leaves");
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    assert_eq!(harness.state().page(), &Page::Test);
    assert_eq!(platform::left(), left + 1, "Escape doesn't");
    harness.state_mut().open(Page::Results);
    harness.run_steps(2);

    // Delete, asked first: Cancel keeps it.
    harness.get_by_label_contains(&card).click();
    harness.run_steps(3);
    harness.get_by_label("Delete this result").click();
    harness.run_steps(3);
    harness.get_by_label("Delete this result?");
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Delete this result?").is_none());
    assert_eq!(store.results().len(), 12);

    // The back key closes the confirm before leaving the page.
    harness.get_by_label("Delete this result").click();
    harness.run_steps(3);
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(3);
    assert!(harness.query_by_label("Delete this result?").is_none());
    assert_eq!(
        harness.state().page(),
        &Page::Result(newest.entry.f.clone())
    );

    // Delete for good: back on Results, gone here, and the watch is asked
    // to delete it at the next sync.
    harness.get_by_label("Delete this result").click();
    harness.run_steps(3);
    harness.get_by_label("Delete").click();
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Results);
    assert_eq!(store.results().len(), 11);
    assert!(store.result(&newest.entry.f).is_none());
    assert_eq!(store.pending_deletes(), vec![newest.entry.f.clone()]);
    assert!(harness.query_by_label_contains(&card).is_none());
}

#[test]
fn a_result_without_its_log_says_so_and_offers_no_shares() {
    let (store, mut harness) = harness();
    for want in [LogState::NoLog, LogState::Partial(1)] {
        let r = store
            .results()
            .into_iter()
            .find(|r| std::mem::discriminant(&r.log) == std::mem::discriminant(&want))
            .unwrap();
        harness.state_mut().open(Page::Result(r.entry.f.clone()));
        harness.run_steps(3);
        let said = match want {
            LogState::NoLog => "No heart rate log",
            _ => "The log is still on the watch",
        };
        harness.get_by_label(said);
        assert!(harness.query_by_label("Share TCX").is_none());
        assert!(harness.query_by_label("Share CSV").is_none());
        harness.get_by_label("Delete this result");
    }
}

#[test]
fn a_result_on_other_speeds_says_them_and_has_its_own_best() {
    let (store, mut harness) = harness();
    // The demo's two on 8.5, 9.5, 10.0... km/h (20 m): the further is the
    // best on those speeds, whatever the standard speeds' results are.
    let fast: Vec<_> = store
        .results()
        .into_iter()
        .filter(|r| r.entry.p == Prog::Preset(2))
        .collect();
    assert_eq!(fast.len(), 2);
    let best = fast.iter().max_by_key(|r| r.entry.d).unwrap();
    assert_eq!(
        store.bests().get(&(20, Prog::Preset(2), 0)),
        Some(&best.entry.f),
        "{:?}",
        store.bests()
    );
    let card = format!(
        "Result {} on 20 m at 8.5, 9.5, 10.0... kmh",
        best.entry.score_text()
    );
    harness.get_by_label_contains(&card).click();
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Result(best.entry.f.clone()));
    harness.get_by_label("Speeds");
    harness.get_by_label("8.5, 9.5, 10.0... kmh");
    harness.get_by_label("★ Best");
}

#[test]
fn back_from_a_result_is_where_the_list_was() {
    let store = store();
    let mut app = App::new(store.clone());
    app.open(Page::Results);
    let mut harness = Harness::builder()
        .with_size([411.0, 800.0])
        .build_state(|ctx, app: &mut App| app.show(ctx), app);
    harness.run_steps(3);
    // The oldest result with its log, far down the list: scrolled to.
    let oldest = store
        .results()
        .into_iter()
        .rfind(|r| r.log == LogState::Complete)
        .unwrap();
    let card = format!(
        "Result {} on {} m",
        oldest.entry.score_text(),
        oldest.entry.m
    );
    harness.get_by_label_contains(&card).scroll_to_me();
    harness.run_steps(5);
    let at = harness.get_by_label_contains(&card).rect();
    assert!(at.top() > 0.0 && at.bottom() < 800.0, "{at:?}");
    let top = harness.get_by_label("Progress").rect();
    assert!(top.bottom() < 0.0, "scrolled past the chart: {top:?}");
    // Open it: the page starts at its top.
    harness.get_by_label_contains(&card).click();
    harness.run_steps(3);
    assert_eq!(
        harness.state().page(),
        &Page::Result(oldest.entry.f.clone())
    );
    let distance = harness.get_by_label("Distance").rect();
    assert!(
        distance.top() > 0.0 && distance.bottom() < 800.0,
        "{distance:?}"
    );
    // Back (the key, then the arrow): the list is where it was.
    for back in [true, false] {
        if back {
            harness.key_press(egui::Key::BrowserBack);
        } else {
            harness.get_by_label_contains(&card).click();
            harness.run_steps(3);
            harness.get_by_label("Back").click();
        }
        harness.run_steps(3);
        assert_eq!(harness.state().page(), &Page::Results);
        let again = harness.get_by_label_contains(&card).rect();
        assert!((again.top() - at.top()).abs() < 1.0, "{again:?} not {at:?}");
    }
}

/// Whether the chip `label` is the one chosen.
fn on(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn the_test_type_chips_are_the_key_and_filter_the_results() {
    let _list = the_whole_list();
    let store = store();
    // Each course and speed progression the chart has dots for.
    let mut types: Vec<(u32, Prog, u32)> = Vec::new();
    for r in store.results() {
        if !types.contains(&r.entry.kind()) {
            types.push(r.entry.kind());
        }
    }
    assert!(types.len() >= 3, "{types:?}");
    let label = |(m, p, _): (u32, Prog, u32)| {
        if p == Prog::STANDARD {
            format!("{m} m")
        } else {
            format!("{m} m · {}", p.short())
        }
    };
    let cards = |harness: &Harness<'_, App>| {
        harness
            .query_all_by_label_contains("Result ")
            .filter(|n| {
                n.accesskit_node()
                    .label()
                    .is_some_and(|l| l.starts_with("Result "))
            })
            .count()
    };
    for width in [411.0, 320.0] {
        let mut app = App::new(store.clone());
        app.open(Page::Results);
        let mut harness = Harness::builder()
            .with_size([width, 2400.0])
            .build_state(|ctx, app: &mut App| app.show(ctx), app);
        harness.run_steps(3);
        assert_eq!(cards(&harness), store.results().len());
        let units = harness.get_by_label("level").rect();
        assert!(units.right() <= width, "{width}: {units:?}");
        // By the heading, which keeps its height.
        let heading = harness.get_by_label("Progress").rect();
        assert!(
            units.top() < heading.bottom() && heading.top() < units.bottom(),
            "{width}: {units:?} beside {heading:?}"
        );
        // The chips, inside the screen and above the chart; no key under
        // it (the chips are the key).
        let mut chips = vec!["All".to_string()];
        chips.extend(types.iter().map(|&t| label(t)));
        for text in &chips {
            let chip = harness.get_by_label(text).rect();
            assert!(
                chip.left() >= 0.0 && chip.right() <= width,
                "{width}: {text} at {chip:?}"
            );
            assert!(
                chip.bottom() <= heading.top(),
                "{width}: {text} at {chip:?}"
            );
            // Small chips, so the row takes little of the page.
            assert!(chip.height() <= 30.5, "{width}: {text} at {chip:?}");
        }
        assert!(on(&harness, "All"));
        assert!(
            harness
                .query_by_label(&format!(
                    "20 m, {}",
                    beep_android::tables::speeds_text(Prog::Preset(2))
                ))
                .is_none(),
            "{width}: the old key"
        );
        // A type: its results alone, each card of that type; tapped
        // again, all of them.
        let of_type = |ts: &[(u32, Prog, u32)]| {
            store
                .results()
                .iter()
                .filter(|r| ts.contains(&r.entry.kind()))
                .count()
        };
        for &t in &types {
            harness.get_by_label(&label(t)).click();
            harness.run_steps(3);
            assert_eq!(harness.state().results_filter(), &[t]);
            assert!(on(&harness, &label(t)));
            assert!(!on(&harness, "All"));
            assert_eq!(cards(&harness), of_type(&[t]), "{width}: {t:?}");
            // The chart while the type has two or more.
            assert_eq!(
                harness.query_by_label("Progress").is_some(),
                of_type(&[t]) >= 2,
                "{width}: {t:?}"
            );
            harness.get_by_label(&label(t)).click();
            harness.run_steps(3);
            assert!(harness.state().results_filter().is_empty());
            assert!(on(&harness, "All"));
            assert_eq!(cards(&harness), store.results().len());
        }
        // Two at once: both lit, both types' results, chart and cards.
        let two = [types[0], types[1]];
        for &t in &two {
            harness.get_by_label(&label(t)).click();
            harness.run_steps(3);
        }
        assert_eq!(harness.state().results_filter(), &two);
        for &t in &two {
            assert!(on(&harness, &label(t)), "{width}: {t:?}");
        }
        assert!(!on(&harness, &label(types[2])));
        assert!(!on(&harness, "All"));
        assert_eq!(cards(&harness), of_type(&two), "{width}");
        assert!(harness.query_by_label("Progress").is_some());
        // Kept going to a page and back.
        harness.state_mut().open(Page::Settings);
        harness.run_steps(3);
        harness.state_mut().open(Page::Results);
        harness.run_steps(3);
        assert_eq!(harness.state().results_filter(), &two);
        // One taken off: the other alone.
        harness.get_by_label(&label(two[0])).click();
        harness.run_steps(3);
        assert_eq!(harness.state().results_filter(), &[two[1]]);
        assert_eq!(cards(&harness), of_type(&[two[1]]), "{width}");
        // Every type lit is All.
        for &t in types.iter().filter(|&&t| t != two[1]) {
            harness.get_by_label(&label(t)).click();
            harness.run_steps(3);
        }
        assert!(harness.state().results_filter().is_empty());
        assert!(on(&harness, "All"));
        assert_eq!(cards(&harness), store.results().len());
        // All, from some picked.
        harness.get_by_label(&label(types[1])).click();
        harness.run_steps(3);
        harness.get_by_label("All").click();
        harness.run_steps(3);
        assert!(harness.state().results_filter().is_empty());
        assert_eq!(cards(&harness), store.results().len());
    }
}
