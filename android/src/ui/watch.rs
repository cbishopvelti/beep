//! The Status page's Watch box, as blink's Status page: rows with a dot, a name and a few
//! words. Which way the watch is connected and how it's doing
//! (`watch_ble::status().sentence(..)`: through Gadgetbridge, or the direct
//! link's state), when it was last heard from and last synced
//! (`health::last_seen` with `Link::Watch` and `Link::Synced`,
//! `health::ago`), the watch app's version (`WatchState::version`), Sync
//! now (`Input::SyncNow`) with what the sync is doing, and the watch's
//! settings in a line: the test settings, which are the watch's too
//! (course, speeds, GPS speed), saying what isn't on the watch yet, with a
//! link to Settings' "Beep test", the one place they're set
//! (`ui/test_settings.rs`).
//!
//! The Watch app row says which Beep Test the watch has (`state`'s `v`)
//! and which this app carries (`crate::watch_app::carried`), with the
//! button that sends it ([`update_offer`]: "Install Beep Test 0.0.7" when
//! the watch has never said (or said something that isn't a version),
//! "Update the watch app" when it has an older one, "Send it again" when it
//! has this one) and how that's going. The same button is in the words that
//! say the watch didn't answer, on Results with no results yet, on the Test
//! page and in Settings when the watch's app is too old for the live link
//! (there only when the watch needs it). While an update is on its way, Sync
//! now waits (`crate::platform::dispatch` holds the sync's lines back), and
//! Stop the update stops it.

use super::status::{self, Dot};
use super::{App, Page, chip, section, test_settings};
use crate::health::{self, Link};
use crate::platform;
use crate::store::{TestSettings, WatchState};
use crate::sync::{Input, Progress};
use crate::tables;
use crate::watch_app::{self, Update};
use crate::watch_ble::{self, Status};
use egui::RichText;

/// The connection row's dot and words.
pub(crate) fn connection(direct: bool, link: Status, progress: &Progress) -> (Dot, String) {
    if direct {
        let dot = match link {
            Status::Connected => Dot::Green,
            Status::Connecting | Status::SettingUp | Status::NoWatch => Dot::Amber,
            _ => Dot::Red,
        };
        let words = match link {
            Status::Connected => "Connected directly",
            other => other.words(),
        };
        return (dot, words.to_string());
    }
    match progress {
        Progress::NoAnswer => (Dot::Red, "No answer".into()),
        Progress::Asking { .. } => (Dot::Amber, "Asking...".into()),
        Progress::Idle => (Dot::Off, "Through Gadgetbridge".into()),
        _ => (Dot::Green, "Through Gadgetbridge".into()),
    }
}

/// What the page says when the watch didn't answer: what to check. A
/// watch app older than 0.0.5 has nothing that answers (it only logs the
/// phone's line), so that's said too, with how to get a newer one (the
/// button, [`update_offer`], follows).
pub(crate) fn no_answer_words(direct: bool) -> String {
    let check = if direct {
        "Check it's near"
    } else {
        "Check it's connected in Gadgetbridge, with \"Allow Intents\" on in Gadgetbridge's \
         settings for the Bangle.js"
    };
    format!("The watch didn't answer. {check}, and that it has Beep Test {NEEDS} or later. {OLDER}")
}

/// The first watch app version that syncs.
pub(crate) const NEEDS: &str = "0.0.5";
/// What an older watch app does, and where a newer one is.
pub(crate) const OLDER: &str = "Older versions don't sync: put a newer one on the watch from \
                                here, or from cbishopvelti.github.io/beep (the Bangle.js App \
                                Loader).";

/// The version the watch has, as far as the phone knows: what it last said,
/// or the one it just said it installed, if that's later.
/// A version the watch said that isn't one (junk) counts as not known.
fn on_watch<'a>(have: Option<&'a str>, update: &'a Update) -> Option<&'a str> {
    let have = have.filter(|h| watch_app::parse(h).is_some());
    match update {
        Update::Installed { version } if have.is_none_or(|h| watch_app::newer(version, h)) => {
            Some(version)
        }
        _ => have,
    }
}

/// The update as the pages show it: one that failed is over once the
/// watch says it has the version that was being sent, when it hadn't
/// before (it got there after all, or came from the App Loader). Sent
/// again to a watch that had it already, the failure stands.
fn shown(update: &Update, have: Option<&str>) -> Update {
    match update {
        Update::Failed { version, had, .. }
            if have.is_some_and(|h| !watch_app::newer(version, h))
                && had.as_deref().is_none_or(|w| watch_app::newer(version, w)) =>
        {
            Update::None
        }
        other => other.clone(),
    }
}

/// The Watch app row's dot and words: the watch's Beep Test (`have`) and
/// this app's (`ours`), and the update.
pub(crate) fn app_summary(have: Option<&str>, ours: &str, update: &Update) -> (Dot, String) {
    let update = &shown(update, have);
    match update {
        Update::Sending { .. } => return (Dot::Amber, "Updating...".into()),
        Update::Failed {
            why: watch_app::Failure::Stopped,
            ..
        } => {}
        Update::Failed { .. } => return (Dot::Red, "Update failed".into()),
        _ => {}
    }
    match on_watch(have, update) {
        None => (Dot::Off, "Not known yet".into()),
        Some(h) if watch_app::newer(ours, h) => (Dot::Amber, "Update available".into()),
        Some(h) if watch_app::same(ours, h) => (
            Dot::Green,
            format!("Beep Test {}, up to date", watch_app::shown(h)),
        ),
        Some(h) => (Dot::Green, format!("Beep Test {}", watch_app::shown(h))),
    }
}

/// The button's words: "Install Beep Test 0.0.6" when the watch has never
/// said which it has, "Update the watch app" when it has an older one,
/// "Send it again" when it has this one. None while one is on its way, and
/// when the watch has a newer one than this app carries (it would go
/// back).
pub(crate) fn offer(have: Option<&str>, ours: &str, update: &Update) -> Option<String> {
    if update.in_flight() {
        return None;
    }
    match on_watch(have, update) {
        None => Some(format!("Install Beep Test {}", watch_app::shown(ours))),
        Some(h) if watch_app::newer(ours, h) => Some("Update the watch app".into()),
        Some(h) if watch_app::same(ours, h) => Some("Send it again".into()),
        Some(_) => None,
    }
}

/// Whether a watch that has `have` needs the Beep Test this app carries
/// (`ours`): it has never said which it has, or has an older one. Results
/// offers the button only then; the Watch app row also offers to send it
/// again.
pub(crate) fn needs(have: Option<&str>, ours: &str, update: &Update) -> bool {
    on_watch(have, update).is_none_or(|h| watch_app::newer(ours, h))
}

/// The button that sends the watch the Beep Test this app carries
/// ([`offer`]; with `again` false, only when the watch [`needs`] it), off
/// while a test runs on the watch, Stop while one is on its way, and how
/// the update is going under it. Nothing when there's nothing to offer or
/// say.
pub(crate) fn update_offer(ui: &mut egui::Ui, watch: &WatchState, again: bool) {
    let Some(ours) = watch_app::carried() else {
        return;
    };
    let have = watch.version.as_deref();
    let update = shown(&platform::watch_app_update(), have);
    let label = offer(have, &ours.version, &update)
        .filter(|_| again || needs(have, &ours.version, &update));
    if let Some(label) = label {
        let running = watch.run.is_some();
        let tapped = ui
            .add_enabled_ui(!running, |ui| super::secondary(ui, &label, None))
            .inner;
        if tapped {
            platform::update_watch_app();
        }
        if running {
            ui.label(
                RichText::new("A test is running on the watch: update it once the test ends.")
                    .small()
                    .weak(),
            );
        }
    }
    let words = update.words();
    if words.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let text = RichText::new(words).small();
        let text = match &update {
            Update::Sending { .. } => {
                super::spinner(ui);
                text
            }
            Update::Failed {
                why: watch_app::Failure::Stopped,
                ..
            } => text.weak(),
            Update::Failed { .. } => text.color(Dot::Red.color()),
            _ => text.color(status::green_text(ui)),
        };
        ui.label(text);
    });
    if update.in_flight() {
        ui.label(
            RichText::new(
                "Keep this app open until the watch says it's done: it takes a minute or two. \
                 The watch shows \"Updating Beep Test\", then starts again.",
            )
            .small()
            .weak(),
        );
        ui.add_space(4.0);
        if super::secondary(ui, "Stop the update", None) {
            platform::stop_watch_app_update();
        }
    }
}

/// The watch box's dot and words, from its rows': the first red, else the
/// first amber; with none, green and when it last synced, or was last
/// heard from, or how it's connected; grey when there's nothing yet.
pub(crate) fn summary(
    rows: &[(Dot, String)],
    heard: Option<i64>,
    synced: Option<i64>,
    now: i64,
) -> (Dot, String) {
    if let Some(w) = status::worst(rows) {
        return w.clone();
    }
    if let Some(t) = synced {
        return (Dot::Green, format!("Synced {}", health::ago(t, now)));
    }
    if let Some(t) = heard {
        return (Dot::Green, format!("Heard from {}", health::ago(t, now)));
    }
    match rows.iter().find(|r| r.0 == Dot::Green) {
        Some(r) => r.clone(),
        None => (Dot::Off, "Not heard from yet".into()),
    }
}

/// Draws the Status page's Watch box: its rows, Sync watch, and the
/// watch's settings.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let now = health::now_s();
    let dir = app.store.dir().to_path_buf();
    let progress = platform::progress();
    let watch = app.view.watch.clone();
    let direct = watch_ble::direct();
    let link = watch_ble::status();
    let heard = health::last_seen(&dir, Link::Watch);
    let synced = health::last_seen(&dir, Link::Synced);

    let conn = connection(direct, link, &progress);
    let heard_row = match heard {
        Some(t) => (Dot::Green, health::ago(t, now)),
        None => (Dot::Off, "Never".into()),
    };
    // When, with an amber dot while a sync is under way (what it's doing
    // is under the rows, by Sync watch).
    let synced_row = (
        match synced {
            _ if progress.active() => Dot::Amber,
            Some(_) => Dot::Green,
            None => Dot::Off,
        },
        synced.map_or_else(|| "Never".into(), |t| health::ago(t, now)),
    );
    let app_row = watch_app::carried().map(|ours| {
        app_summary(
            known_version(&watch),
            &ours.version,
            &platform::watch_app_update(),
        )
    });
    let mut rows = vec![conn.clone(), heard_row.clone(), synced_row.clone()];
    rows.extend(app_row.clone());
    let (dot, words) = summary(&rows, heard, synced, now);

    status::boxed(ui, "Watch", dot, &words, dot == Dot::Red, |ui| {
        let (dot, summary) = conn;
        status::row(
            ui,
            "Connection",
            Some(dot),
            &summary,
            dot == Dot::Red,
            |ui| {
                if direct {
                    let name = watch_ble::settings()
                        .watch
                        .map_or_else(|| "the watch".to_string(), |w| w.name);
                    ui.label(link.sentence(&name));
                } else {
                    status::fact(ui, "Link", "Through Gadgetbridge");
                }
                if progress == Progress::NoAnswer {
                    ui.label(no_answer_words(direct));
                    update_offer(ui, &watch, true);
                }
            },
        );
        status::line(ui);
        let (dot, summary) = heard_row;
        status::row(ui, "Last heard from", Some(dot), &summary, false, |ui| {
            status::fact(
                ui,
                "Last message",
                &heard.map_or_else(|| "never".into(), |t| status::when(t, now)),
            );
        });
        status::line(ui);
        let (dot, summary) = synced_row;
        status::row(ui, "Last synced", Some(dot), &summary, false, |ui| {
            status::fact(
                ui,
                "Everything here",
                &synced.map_or_else(|| "never".into(), |t| status::when(t, now)),
            );
            let words = progress.words();
            if !words.is_empty() {
                status::fact(ui, "Now", &words);
            }
        });
        if app_row.is_some() {
            status::line(ui);
            watch_app_row(ui, &watch, progress == Progress::NoAnswer);
        }

        ui.add_space(8.0);
        let words = progress.words();
        if !words.is_empty() {
            ui.horizontal(|ui| {
                if progress.active() {
                    super::spinner(ui);
                }
                ui.label(RichText::new(words).weak());
            });
        }
        // An update holds the sync back until it ends.
        let updating = platform::watch_app_update().in_flight();
        if ui
            .add_enabled_ui(!updating, |ui| super::primary(ui, "Sync watch"))
            .inner
        {
            platform::dispatch(Input::SyncNow);
        }

        ui.add_space(8.0);
        status::line(ui);
        section(ui, "The watch's settings");
        settings_summary(app, ui, &watch);
    });
}

/// The version the watch last said, unless it isn't one (junk, or empty):
/// that counts as never said, as [`on_watch`] has it.
pub(crate) fn known_version(watch: &WatchState) -> Option<&str> {
    watch
        .version
        .as_deref()
        .filter(|h| watch_app::parse(h).is_some())
}

/// The Beep Test on the watch and in this app, and the button that sends
/// it. Open when there's an update to send, one on its way or one that
/// failed, and while the watch has never said which it has (it may have
/// none that syncs). `offered` when the Connection row (open above it, the
/// watch not answering) has the button already.
fn watch_app_row(ui: &mut egui::Ui, watch: &WatchState, offered: bool) {
    let Some(ours) = watch_app::carried() else {
        return;
    };
    let update = platform::watch_app_update();
    let have = known_version(watch);
    let (dot, summary) = app_summary(have, &ours.version, &update);
    let wrong = matches!(dot, Dot::Amber | Dot::Red) || have.is_none();
    status::row(ui, "Watch app", Some(dot), &summary, wrong, |ui| {
        status::fact(
            ui,
            "On the watch",
            &have.map_or_else(
                || "not known yet".into(),
                |v| format!("Beep Test {}", watch_app::shown(v)),
            ),
        );
        status::fact(
            ui,
            "In this app",
            &format!("Beep Test {}", watch_app::shown(&ours.version)),
        );
        if have.is_none() {
            ui.label(
                RichText::new(format!(
                    "The watch says which it has each time it syncs, from Beep Test {NEEDS} on."
                ))
                .small()
                .weak(),
            );
        }
        if have.is_some_and(|h| watch_app::newer(h, &ours.version)) {
            ui.label(
                RichText::new("The watch has a newer one than this app: nothing to send.")
                    .small()
                    .weak(),
            );
        }
        if !offered {
            update_offer(ui, watch, true);
        }
    });
}

/// The test settings, which are the watch's too, in a line: "20 m · 8.0,
/// 9.0, 9.5... km/h · GPS speed off", then on a treadmill its
/// [`treadmill_label`](super::results::treadmill_label), else Auto stop
/// when it's on ("Auto stop 2 late", "Auto stop, warnings only").
pub(crate) fn settings_words(set: &TestSettings) -> String {
    let more = if let Some(t) = super::results::treadmill_label(set.tm) {
        format!(" · {t}")
    } else if set.miss == 0 {
        String::new()
    } else if set.mw {
        " · Auto stop, warnings only".to_string()
    } else {
        format!(" · Auto stop {} late", set.miss)
    };
    format!(
        "{} m · {} · GPS speed {}{more}",
        set.m,
        tables::speeds_text(set.p),
        if set.gps { "on" } else { "off" }
    )
}

/// The watch's settings in a line, what isn't on it yet, and the link to
/// Settings, where they're changed.
fn settings_summary(app: &mut App, ui: &mut egui::Ui, watch: &WatchState) {
    let set = app.view.settings.clone();
    let pending = app.view.pending;
    ui.add(egui::Label::new(settings_words(&set)).wrap());
    if test_settings::too_old(watch, &set) {
        ui.label(
            RichText::new(
                "The watch's Beep Test is too old for this distance or these speeds: \
                 update it to run them there.",
            )
            .small()
            .color(status::amber_text(ui)),
        );
    } else if let Some(what) = test_settings::pending_words(pending) {
        ui.label(
            RichText::new(format!("{what}: not on the watch yet."))
                .small()
                .color(status::amber_text(ui)),
        );
    } else if watch.m.is_none() {
        ui.label(
            RichText::new("Not heard from the watch yet: they go to it when it syncs.")
                .small()
                .weak(),
        );
    }
    let change = chip::button(ui, "Change in Settings", 40.0).clicked();
    if change {
        app.open(Page::Settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watch_box_says_the_worst_row_or_when_it_last_synced() {
        let now = 10_000;
        let row = |d: Dot, w: &str| (d, w.to_string());
        let fine = [
            row(Dot::Off, "Through Gadgetbridge"),
            row(Dot::Green, "1 min ago"),
            row(Dot::Green, "3 min ago"),
            row(Dot::Green, "Beep Test 0.0.23, up to date"),
        ];
        assert_eq!(
            summary(&fine, Some(now - 60), Some(now - 180), now),
            row(Dot::Green, "Synced 3 min ago")
        );
        assert_eq!(
            summary(&fine, Some(now - 60), None, now),
            row(Dot::Green, "Heard from 1 min ago")
        );
        let direct = [
            row(Dot::Green, "Connected directly"),
            row(Dot::Off, "Never"),
        ];
        assert_eq!(
            summary(&direct, None, None, now),
            row(Dot::Green, "Connected directly")
        );
        assert_eq!(
            summary(&[row(Dot::Off, "Never")], None, None, now),
            row(Dot::Off, "Not heard from yet")
        );
        // Red before amber, wherever they are.
        let mut bad = fine.to_vec();
        bad[3] = row(Dot::Amber, "Update available");
        assert_eq!(
            summary(&bad, None, Some(now), now),
            row(Dot::Amber, "Update available")
        );
        bad[0] = row(Dot::Red, "No answer");
        assert_eq!(
            summary(&bad, None, Some(now), now),
            row(Dot::Red, "No answer")
        );
    }

    #[test]
    fn the_watchs_settings_read_as_a_line() {
        let set = TestSettings::default();
        assert_eq!(
            settings_words(&set),
            "20 m · 8.0, 9.0, 9.5... kmh · GPS speed off · Auto stop 2 late"
        );
        let set = TestSettings {
            m: 18,
            p: crate::tables::Prog::custom(8.5, 0.25).unwrap(),
            gps: true,
            miss: 0,
            ..set
        };
        assert_eq!(
            settings_words(&set),
            "18 m · 8.5, 8.75, 9.0... kmh · GPS speed on"
        );
        // Auto stop when it's on, and the treadmill in its place.
        let stop = TestSettings { miss: 2, ..set };
        assert_eq!(
            settings_words(&stop),
            "18 m · 8.5, 8.75, 9.0... kmh · GPS speed on · Auto stop 2 late"
        );
        let warn = TestSettings {
            mw: true,
            ..stop.clone()
        };
        assert!(settings_words(&warn).ends_with(" · Auto stop, warnings only"));
        let tm = TestSettings {
            tm: crate::link::TM_ON | crate::link::TM_BRAKE | crate::link::TM_AIR,
            ..stop
        };
        assert!(settings_words(&tm).ends_with(" · Treadmill (braking, air)"));
        // The presets as the watch's Speeds menu says them (Settings'
        // chips).
        assert_eq!(
            (0..3)
                .map(|i| crate::tables::Prog::Preset(i).short())
                .collect::<Vec<_>>(),
            ["8, 9", "8, 8.5", "8.5, 9.5"]
        );
    }

    #[test]
    fn a_version_that_isnt_one_is_as_if_never_said() {
        let said = |v: &str| WatchState {
            version: Some(v.into()),
            ..WatchState::default()
        };
        for junk in ["", "junk", "0.0.6x"] {
            assert_eq!(known_version(&said(junk)), None, "{junk:?}");
        }
        assert_eq!(known_version(&said("0.05")), Some("0.05"));
        assert_eq!(known_version(&said("0.0.7")), Some("0.0.7"));
        assert_eq!(known_version(&WatchState::default()), None);
    }

    #[test]
    fn no_answer_says_which_watch_app_is_needed_and_where_it_is() {
        for direct in [false, true] {
            let words = no_answer_words(direct);
            assert!(words.contains("Beep Test 0.0.5 or later"), "{words}");
            assert!(words.contains("cbishopvelti.github.io/beep"), "{words}");
            assert!(words.contains("Gadgetbridge") != direct, "{words}");
        }
    }

    #[test]
    fn the_watch_app_row_says_which_and_offers_the_right_button() {
        let none = Update::None;
        let v = |s: &str| Some(s.to_string());
        // Never heard: install.
        assert_eq!(
            app_summary(None, "0.0.6", &none),
            (Dot::Off, "Not known yet".into())
        );
        assert_eq!(offer(None, "0.0.6", &none), v("Install Beep Test 0.0.6"));
        // Older: update.
        assert_eq!(
            app_summary(Some("0.05"), "0.0.6", &none),
            (Dot::Amber, "Update available".into())
        );
        assert_eq!(
            offer(Some("0.05"), "0.0.6", &none),
            v("Update the watch app")
        );
        assert_eq!(
            offer(Some("0.0.6"), "0.0.6.3", &none),
            v("Update the watch app")
        );
        // The same (0.0.6.0 is 0.0.6): send it again.
        assert_eq!(
            app_summary(Some("0.0.6"), "0.0.6", &none),
            (Dot::Green, "Beep Test 0.0.6, up to date".into())
        );
        assert_eq!(offer(Some("0.0.6.0"), "0.0.6", &none), v("Send it again"));
        // Newer on the watch: nothing to send (it would go back).
        assert_eq!(
            app_summary(Some("0.0.7"), "0.0.6", &none),
            (Dot::Green, "Beep Test 0.0.7".into())
        );
        assert_eq!(offer(Some("0.0.7"), "0.0.6", &none), None);
        // On its way: no button, amber.
        let sending = Update::Sending {
            version: "0.0.6".into(),
            tries: 1,
            missing: 0,
        };
        assert_eq!(
            app_summary(None, "0.0.6", &sending),
            (Dot::Amber, "Updating...".into())
        );
        assert_eq!(offer(None, "0.0.6", &sending), None);
        // Installed, before the watch says so itself: as if it had.
        let installed = Update::Installed {
            version: "0.0.6".into(),
        };
        assert_eq!(
            app_summary(None, "0.0.6", &installed),
            (Dot::Green, "Beep Test 0.0.6, up to date".into())
        );
        assert_eq!(offer(Some("0.03"), "0.0.6", &installed), v("Send it again"));
        // Failed: red, and it can go again.
        let failed = Update::Failed {
            version: "0.0.6".into(),
            had: Some("0.05".into()),
            why: watch_app::Failure::Storage,
        };
        assert_eq!(
            app_summary(Some("0.05"), "0.0.6", &failed),
            (Dot::Red, "Update failed".into())
        );
        assert_eq!(
            offer(Some("0.05"), "0.0.6", &failed),
            v("Update the watch app")
        );
        // Stopped from the page: not red, the button again.
        let stopped = Update::Failed {
            version: "0.0.6".into(),
            had: Some("0.05".into()),
            why: watch_app::Failure::Stopped,
        };
        assert_eq!(
            app_summary(Some("0.05"), "0.0.6", &stopped),
            (Dot::Amber, "Update available".into())
        );
    }

    #[test]
    fn a_failed_update_is_over_once_the_watch_has_that_version() {
        for had in [None, Some("0.05".to_string())] {
            let failed = Update::Failed {
                version: "0.0.6".into(),
                had: had.clone(),
                why: watch_app::Failure::NoAnswer { tries: 8 },
            };
            // Still the older one: failed.
            if had.is_some() {
                assert_eq!(shown(&failed, Some("0.05")), failed);
            }
            // Then it says 0.0.6 (from the App Loader, or it got there):
            // up to date, not red, none of the failure's words.
            assert_eq!(shown(&failed, Some("0.0.6")), Update::None, "{had:?}");
            assert_eq!(
                app_summary(Some("0.0.6"), "0.0.6", &failed),
                (Dot::Green, "Beep Test 0.0.6, up to date".into())
            );
            assert_eq!(shown(&failed, Some("0.0.7")), Update::None);
        }
        // Sent again to a watch that had it already: the failure stands.
        let again = Update::Failed {
            version: "0.0.6".into(),
            had: Some("0.0.6".into()),
            why: watch_app::Failure::Storage,
        };
        assert_eq!(shown(&again, Some("0.0.6")), again);
        assert_eq!(
            app_summary(Some("0.0.6"), "0.0.6", &again),
            (Dot::Red, "Update failed".into())
        );
    }

    #[test]
    fn results_offers_the_button_only_to_a_watch_that_needs_it() {
        let none = Update::None;
        assert!(needs(None, "0.0.6", &none), "never said: install");
        assert!(needs(Some("0.05"), "0.0.6", &none), "older: update");
        assert!(!needs(Some("0.0.6"), "0.0.6", &none), "the same: no");
        assert!(!needs(Some("0.0.7"), "0.0.6", &none), "newer: no");
        let installed = Update::Installed {
            version: "0.0.6".into(),
        };
        assert!(!needs(Some("0.05"), "0.0.6", &installed), "just installed");
    }

    #[test]
    fn old_style_versions_read_as_0_0_x_and_junk_as_not_known() {
        let none = Update::None;
        let v = |s: &str| Some(s.to_string());
        // The 0.05 this app installed before versions were 0.0.x: older.
        assert_eq!(
            app_summary(Some("0.05"), "0.0.6", &none),
            (Dot::Amber, "Update available".into())
        );
        assert_eq!(
            offer(Some("0.05"), "0.0.6", &none),
            v("Update the watch app")
        );
        assert!(needs(Some("0.05"), "0.0.6", &none));
        // The same in either form, shown in the new one.
        assert_eq!(
            app_summary(Some("0.05"), "0.0.5", &none),
            (Dot::Green, "Beep Test 0.0.5, up to date".into())
        );
        assert_eq!(offer(Some("0.0.5"), "0.05", &none), v("Send it again"));
        assert_eq!(offer(None, "0.05", &none), v("Install Beep Test 0.0.5"));
        assert_eq!(
            app_summary(Some("0.07"), "0.0.6", &none),
            (Dot::Green, "Beep Test 0.0.7".into())
        );
        // An App Loader build of an old one (0.05.42 is 0.0.5.42): older.
        assert!(needs(Some("0.05.42"), "0.0.6", &none));
        // Junk: not known, as if it had never said.
        for junk in ["", "junk", "0.0.6x"] {
            assert_eq!(
                app_summary(Some(junk), "0.0.6", &none),
                (Dot::Off, "Not known yet".into()),
                "{junk:?}"
            );
            assert_eq!(
                offer(Some(junk), "0.0.6", &none),
                v("Install Beep Test 0.0.6"),
                "{junk:?}"
            );
            assert!(needs(Some(junk), "0.0.6", &none), "{junk:?}");
        }
    }

    #[test]
    fn the_connection_row_says_how_its_going() {
        let gb = |p: Progress| connection(false, Status::Off, &p);
        assert_eq!(gb(Progress::NoAnswer).0, Dot::Red);
        assert_eq!(gb(Progress::Asking { since_ms: 0 }).0, Dot::Amber);
        assert_eq!(
            gb(Progress::Idle),
            (Dot::Off, "Through Gadgetbridge".into())
        );
        assert_eq!(
            gb(Progress::Done {
                at_ms: 0,
                failed: vec![]
            })
            .0,
            Dot::Green
        );
        let direct = |s: Status| connection(true, s, &Progress::Idle);
        assert_eq!(
            direct(Status::Connected),
            (Dot::Green, "Connected directly".into())
        );
        assert_eq!(direct(Status::Connecting).0, Dot::Amber);
        // Location off: something to do on the phone, as Bluetooth off.
        assert_eq!(direct(Status::LocationOff).0, Dot::Red);
        assert_eq!(direct(Status::LocationOff).1, "Turn on Location to find it");
        assert_eq!(
            direct(Status::BluetoothOff),
            (Dot::Red, "Bluetooth is off".into())
        );
    }
}
