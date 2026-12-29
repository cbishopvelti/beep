//! Clicks through the menu, Watch and Settings headlessly (`egui_kittest`,
//! no pixels), on the demo data: the menu has the Test page first, then Results;
//! Status doesn't have the watch's settings (Settings' "Beep test" is
//! where they're changed): a change is the phone's at
//! once and goes to the watch, saying it isn't there yet until the watch's
//! `state` has it; a change made on the watch becomes the phone's; custom
//! speeds and another distance go as one `beeptest-set` after the
//! steppers' last tap (or with a chip tapped meanwhile, which keeps
//! them), and not at all to a watch app too old for them,
//! which the section says, with the update button. A version from the
//! watch that isn't one is shown as never said. A test starting shows the
//! banner on Results; the theme is kept. A file of its own: the process
//! has one store (`platform::open`).

use beep_android::store::Theme;
use beep_android::tables::Prog;
use beep_android::ui::{App, Page};
use beep_android::{health, link, platform, ui, watch_app};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::collections::BTreeMap;

/// The watch says `state` as Gadgetbridge's broadcast would bring it: up to
/// date and with the live link unless `with` says otherwise.
fn watch_says(with: &[(&str, &str)]) {
    let store = platform::store().unwrap();
    let v = &watch_app::carried().unwrap().version;
    let hist = store.watch_history().hist.to_string();
    let mut extras: BTreeMap<String, String> = [
        ("event", "state"),
        ("v", v.as_str()),
        ("m", "20"),
        ("gps", "false"),
        ("p", "0"),
        ("live", "1"),
        ("run", ""),
        ("hist", &hist),
        ("del", ""),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    for (k, v) in with {
        if v.is_empty() && *k == "live" {
            extras.remove("live");
        } else {
            extras.insert(k.to_string(), v.to_string());
        }
    }
    platform::from_watch(&extras);
}

/// Whether the chip called `label` is drawn as the one chosen.
fn chosen(harness: &Harness<'_, App>, label: &str) -> bool {
    let toggled = harness.get_by_label(label).accesskit_node().toggled();
    assert!(toggled.is_some(), "{label} is a choice");
    toggled == Some(egui::accesskit::Toggled::True)
}

/// The `beeptest-set` lines sent since the last look.
fn sets() -> Vec<String> {
    platform::take_sent()
        .into_iter()
        .filter(|l| l.contains("beeptest-set"))
        // (The demo's watch says `sn`, so each is named: without it.)
        .map(|l| link::untagged(&l))
        .collect()
}

const NOT_YET: &str = ": not on the watch yet. They go to it when it's connected.";

#[test]
fn the_menu_the_watch_settings_and_the_theme() {
    let dir = tempfile::tempdir().unwrap();
    ui::demo::fill(dir.path(), health::now_s(), false).unwrap();
    let store = platform::open(dir.path()).unwrap();
    // A tap is three frames (over it, down, up): at 30 a second, two taps
    // come within the steppers' hold, as a finger's would.
    // (Tall enough for Settings down to its theme, Treadmill included.)
    let mut harness = Harness::builder()
        .with_size([411.0, 2000.0])
        .with_step_dt(1.0 / 30.0)
        .build_state(|ctx, app: &mut App| app.show(ctx), App::new(store.clone()));
    harness.run_steps(3);

    // The menu: Test, Results, Settings, Status, Technical settings, in that
    // order.
    harness.get_by_label("Menu").click();
    harness.run_steps(15);
    let row = |h: &Harness<'_, App>, name: &str| h.get_by_label_contains(name).rect().top();
    let tops: Vec<f32> = [
        "Test",
        "Results",
        "Settings",
        "Status",
        "Technical settings",
    ]
    .iter()
    .map(|n| row(&harness, &format!("   {n}")))
    .collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    harness.get_by_label_contains("   Status").click();
    harness.run_steps(15);
    assert_eq!(harness.state().page(), &Page::Status);
    // The Watch box starts shut: open it.
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Watch")
        .click();
    harness.run_steps(3);
    // The watch has the Beep Test this app carries: the row is shut.
    let v = &watch_app::carried().unwrap().version;
    harness.get_by_label(&format!("Beep Test {v}, up to date"));

    // The watch's settings aren't here: they're Settings'.
    assert!(harness.query_by_label("Change in Settings").is_none());
    assert!(harness.query_by_label_contains(" m · ").is_none());
    // (The menu slides shut first.)
    harness.run_steps(30);
    harness.get_by_label("Menu").click();
    harness.run_steps(15);
    harness.get_by_label_contains("   Settings").click();
    harness.run_steps(15);
    assert_eq!(harness.state().page(), &Page::Settings);
    platform::take_sent();

    // 15 m: the phone's at once, sent to the watch, not there yet.
    assert!(chosen(&harness, "20 m") && !chosen(&harness, "15 m"));
    harness.get_by_label("15 m").click();
    harness.run_steps(3);
    assert!(chosen(&harness, "15 m"));
    assert_eq!(store.test_settings().m, 15);
    assert_eq!(sets(), ["\x10GB({\"t\":\"beeptest-set\",\"m\":15})\n"]);
    harness.get_by_label(&format!("The distance{NOT_YET}"));
    // The watch says what it had: still not there (and sent again).
    watch_says(&[]);
    harness.run_steps(3);
    harness.get_by_label(&format!("The distance{NOT_YET}"));
    assert_eq!(sets().len(), 1);
    // It has it now.
    watch_says(&[("m", "15")]);
    harness.run_steps(3);
    assert!(harness.query_by_label_contains(NOT_YET).is_none());
    // Changed on the watch: the phone's too.
    watch_says(&[("m", "20")]);
    harness.run_steps(3);
    assert!(chosen(&harness, "20 m") && !chosen(&harness, "15 m"));
    assert_eq!(store.test_settings().m, 20);

    // GPS speed, the same way, on Technical settings (from the menu; back
    // goes to Test, as from the menu's other pages).
    harness.get_by_label("Menu").click();
    harness.run_steps(15);
    harness
        .get_by_label_contains("   Technical settings")
        .click();
    harness.run_steps(15);
    assert_eq!(harness.state().page(), &Page::Technical);
    assert!(
        harness.query_by_label("15 m").is_none(),
        "the test's are on Settings"
    );
    harness
        .get_by_label("Record GPS speed on the watch")
        .click();
    harness.run_steps(3);
    harness.get_by_label(&format!("The GPS setting{NOT_YET}"));
    assert_eq!(sets(), ["\x10GB({\"t\":\"beeptest-set\",\"gps\":true})\n"]);
    watch_says(&[("gps", "true")]);
    harness.run_steps(3);
    assert!(harness.query_by_label_contains(NOT_YET).is_none());
    assert!(store.test_settings().gps);
    assert!(harness.state_mut().back());
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Test);
    harness.state_mut().open(Page::Settings);
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Record GPS speed on the watch")
            .is_none()
    );

    // A preset's speeds, with what they give on the course in a line.
    harness.get_by_label("8.5, 9.5").click();
    harness.run_steps(3);
    assert!(chosen(&harness, "8.5, 9.5") && !chosen(&harness, "8, 9"));
    harness.get_by_label_contains("21 levels, 8.5 to 19.0 kmh, ");
    watch_says(&[("gps", "true"), ("p", "2")]);
    harness.run_steps(3);
    assert!(harness.query_by_label_contains(NOT_YET).is_none());
    sets();

    // Custom speeds: Custom, then two taps that go as one change.
    harness.get_by_label("Custom").click();
    harness.run_steps(3);
    let custom = Prog::custom(8.5, 0.25).unwrap();
    assert_eq!(store.test_settings().p, custom);
    assert_eq!(sets().len(), 1);
    harness.get_by_label("8.5 kmh");
    harness.get_by_label("Faster start").click();
    harness.step();
    harness.get_by_label("Faster start").click();
    harness.step();
    harness.step();
    harness.get_by_label("9.5 kmh");
    assert_eq!(store.test_settings().p, custom, "held a moment");
    harness.run_steps(30);
    assert_eq!(store.test_settings().p, Prog::custom(9.5, 0.25).unwrap());
    assert_eq!(
        sets(),
        ["\x10GB({\"t\":\"beeptest-set\",\"p\":[9.5,0.25]})\n"]
    );
    harness.get_by_label_contains("21 levels, 9.5 to 14.5 kmh, ");
    // Another distance, from the last one or 25 m.
    harness.get_by_label("Other").click();
    harness.run_steps(3);
    assert_eq!(store.test_settings().m, 25);
    harness.get_by_label("Shorter").click();
    harness.step();
    // Left before the hold is over: it goes all the same.
    harness.state_mut().open(Page::Status);
    harness.run_steps(3);
    assert_eq!(store.test_settings().m, 24);
    watch_says(&[("gps", "true"), ("m", "24"), ("p", "9.5+0.25")]);
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("not on the watch yet")
            .is_none()
    );

    // A stepper's taps, then the other setting's chip within the hold:
    // both changes are kept, and go in one line.
    harness.state_mut().open(Page::Settings);
    harness.run_steps(3);
    sets();
    harness.get_by_label("Longer").click();
    harness.step();
    harness.get_by_label("8, 8.5").click();
    harness.run_steps(3);
    let set = store.test_settings();
    assert_eq!((set.m, set.p), (25, Prog::Preset(1)));
    assert_eq!(
        sets(),
        ["\x10GB({\"t\":\"beeptest-set\",\"m\":25,\"p\":1})\n"]
    );
    harness.run_steps(30);
    assert_eq!(sets(), Vec::<String>::new(), "nothing left held");
    // The other way round: a speed's taps, then a distance chip.
    harness.get_by_label("Custom").click();
    harness.run_steps(3);
    harness.get_by_label("Bigger increase").click();
    harness.step();
    harness.get_by_label("20 m").click();
    harness.run_steps(3);
    let custom = Prog::custom(9.5, 0.5).unwrap();
    let set = store.test_settings();
    assert_eq!((set.m, set.p), (20, custom));
    harness.run_steps(30);
    watch_says(&[("gps", "true"), ("m", "20"), ("p", "9.5+0.5")]);
    harness.run_steps(3);
    sets();

    // A watch app without the live link, which takes the phone's place
    // (nothing was pending): custom speeds are too old for it. They're the
    // phone's, said so with the update button, and not sent.
    watch_says(&[("v", "0.0.6"), ("live", ""), ("gps", "true")]);
    harness.run_steps(3);
    assert!(chosen(&harness, "20 m") && chosen(&harness, "8, 9"));
    sets();
    harness.get_by_label("Custom").click();
    harness.run_steps(3);
    assert_eq!(store.test_settings().p, custom);
    assert_eq!(sets(), Vec::<String>::new());
    harness.get_by_label_contains("too old for this distance or these speeds");
    harness.get_by_label("Update the watch app");
    assert!(store.test_settings_pending().1.p);
    // Back to speeds it has: they go.
    harness.get_by_label("8, 8.5").click();
    harness.run_steps(3);
    assert_eq!(sets(), ["\x10GB({\"t\":\"beeptest-set\",\"p\":1})\n"]);
    assert!(
        harness
            .query_by_label_contains("too old for this distance")
            .is_none()
    );

    // A watch app version that isn't one: as if never said.
    watch_says(&[("v", "junk")]);
    harness.state_mut().open(Page::Status);
    harness.run_steps(3);
    // (The Watch app row, and the Battery row: this watch doesn't say it.)
    assert_eq!(harness.query_all_by_label("Not known yet").count(), 2);
    harness.get_by_label("not known yet");
    harness.get_by_label_contains("The watch says which it has each time it syncs");
    assert!(harness.query_by_label("Beep Test junk").is_none());
    watch_says(&[]);
    harness.run_steps(3);

    // Back goes to Test, the page the app opens on. A test starting on the
    // watch shows on Results.
    harness.key_press(egui::Key::BrowserBack);
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Test);
    harness.state_mut().open(Page::Results);
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("A test is running on the watch")
            .is_none()
    );
    watch_says(&[("run", &format!("beeptest.{}.csv", health::now_s()))]);
    harness.run_steps(3);
    harness.get_by_label("A test is running on the watch");
    // Its link opens the Test page.
    harness.get_by_label("Follow it on the Test page").click();
    harness.run_steps(3);
    assert_eq!(harness.state().page(), &Page::Test);
    watch_says(&[]);
    harness.state_mut().open(Page::Results);
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("A test is running on the watch")
            .is_none()
    );

    // Technical settings: the theme, kept, and the App box with the
    // version and when it was built.
    harness.state_mut().open(Page::Technical);
    harness.run_steps(3);
    harness.get_by_label("Dark").click();
    harness.run_steps(3);
    assert_eq!(store.theme(), Theme::Dark);
    assert_eq!(harness.ctx.theme(), egui::Theme::Dark);
    harness.get_by_label("Light").click();
    harness.run_steps(3);
    assert_eq!(harness.ctx.theme(), egui::Theme::Light);
    harness.get_by_label("Version");
    harness.get_by_label(beep_android::VERSION);
    harness.get_by_label("Built");
    assert!(
        beep_android::built() > 1_767_225_600,
        "built in 2026 or later"
    );
    assert!(harness.query_by_label("Unknown").is_none());
}
