//! The Status page (the Watch page before it): how the watch and this app
//! are doing, each in a box that opens and shuts ([`status::boxed`]), with
//! a dot for how it's doing in its head.
//!
//! - **Watch**: [`super::watch::show`], the rows the Watch page had and
//!   Sync watch.
//! - **Phone app**: this app's version and when it was built (and the
//!   Beep Test it carries for the watch); the build the server in use
//!   offers (its Phones page's, which it says with each sync token), its
//!   version and date, amber when it's newer, with **Update to 0.1.N**,
//!   which downloads it from the server and hands it to Android's
//!   installer ([`server::update_app`]).
//! - **Servers**, a box under it (`ui/server.rs`, a page of its own
//!   before): a Server row for the one in use (signed in, how the last
//!   sync went: [`server_summary`]), then the list, with Use, Edit,
//!   Delete, Add a server and Scan QR code.
//!
//! The watch's settings are Settings', not here.

use super::App;
use super::status::{self, Dot};
use crate::health;
use crate::server::{self, AppUpdate, Saved, ServerApp};
use crate::watch_app;
use egui::RichText;

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    super::watch::show(app, ui);
    ui.add_space(8.0);
    phone(app, ui);
    ui.add_space(8.0);
    super::server::show(app, ui);
}

/// The Server row's dot and words: the server in use (`list`'s), whether
/// it's signed in, and how its last sync went. `now_ms` and the times are
/// ms.
pub(crate) fn server_summary(list: &[Saved], syncing: bool, now_ms: i64) -> (Dot, String) {
    let Some(s) = list.iter().find(|s| s.in_use) else {
        let words = if list.is_empty() {
            "None"
        } else {
            "None in use"
        };
        return (Dot::Off, words.into());
    };
    if s.email.is_none() {
        return if s.last.signed_out.is_some() {
            (Dot::Red, "Signed out".into())
        } else {
            (Dot::Amber, "Not signed in".into())
        };
    }
    if syncing {
        return (Dot::Amber, "Syncing...".into());
    }
    if s.last.error.is_some() {
        return (Dot::Red, "Sync failed".into());
    }
    match s.last.at {
        Some(at) => (
            Dot::Green,
            format!("Synced {}", health::ago(at / 1000, now_ms / 1000)),
        ),
        None => (Dot::Green, "Signed in".into()),
    }
}

/// "0.1.218 · 17 Dec 17:25": a version and the day and time it was built
/// (Unix s, in the phone's time zone; the version alone when not known).
pub(crate) fn version_words(version: &str, built: i64) -> String {
    match crate::health::local(built) {
        Some(t) if built > 0 => format!(
            "{version} · {} {} {:02}:{:02}",
            t.day,
            crate::health::MONTHS[(t.month as usize - 1).min(11)],
            t.hour,
            t.minute
        ),
        _ => version.to_string(),
    }
}

/// A version's numbers, "0.1.218" as [0, 1, 218], to compare.
fn numbers(v: &str) -> Vec<u64> {
    v.split('.')
        .map(|n| n.trim().parse().unwrap_or(0))
        .collect()
}

/// The "On the server" row's dot and words: the build the server in use
/// offers, against this app's (`ours`). Amber when it's newer (there's an
/// update), green when it's this one, grey when it's older or not known.
pub(crate) fn server_build_summary(app: Option<&ServerApp>, ours: &str) -> (Dot, String) {
    let Some(a) = app else {
        return (Dot::Off, "Not known yet".into());
    };
    let words = version_words(&a.version, a.built);
    let dot = match numbers(&a.version).cmp(&numbers(ours)) {
        std::cmp::Ordering::Greater => Dot::Amber,
        std::cmp::Ordering::Equal => Dot::Green,
        std::cmp::Ordering::Less => Dot::Off,
    };
    (dot, words)
}

/// The Phone app box's dot and words: an update on its way or failed, or
/// one on the server (`build`, the "On the server" row's dot); else green
/// with this app's version and when it was built (`ours`).
pub(crate) fn phone_summary(build: Option<Dot>, update: &AppUpdate, ours: &str) -> (Dot, String) {
    match update {
        AppUpdate::Failed(_) => return (Dot::Red, "Update failed".into()),
        AppUpdate::Downloading { .. } => return (Dot::Amber, "Downloading...".into()),
        _ => {}
    }
    if build == Some(Dot::Amber) {
        return (Dot::Amber, "Update available".into());
    }
    (Dot::Green, ours.to_string())
}

/// The Phone app box: this app's version and build date, the build the
/// server in use offers, and Update when that's newer.
fn phone(app: &mut App, ui: &mut egui::Ui) {
    let list = server::servers(&app.store);
    let ours = version_words(crate::VERSION, crate::built());
    let in_use = list.iter().find(|s| s.in_use && s.email.is_some());
    let build_row = in_use.map(|s| server_build_summary(s.app.as_ref(), crate::VERSION));
    let update = server::app_update();
    let (dot, head) = phone_summary(build_row.as_ref().map(|r| r.0), &update, &ours);
    status::boxed(ui, "Phone app", dot, &head, dot == Dot::Red, |ui| {
        status::row(ui, "This app", None, &ours, false, |ui| {
            status::fact(ui, "Version", crate::VERSION);
            status::fact(ui, "Built", &super::technical::built_at(crate::built()));
            if let Some(ours) = watch_app::carried() {
                status::fact(
                    ui,
                    "For the watch",
                    &format!("Beep Test {}", watch_app::shown(&ours.version)),
                );
            }
        });
        let (Some(s), Some((dot, words))) = (in_use, &build_row) else {
            return;
        };
        status::line(ui);
        status::row(ui, "On the server", Some(*dot), words, false, |ui| {
            server_build_detail(ui, s.app.as_ref(), *dot);
        });
        let newer = s.app.as_ref().filter(|_| *dot == Dot::Amber);
        update_button(app, ui, newer, &update);
    });
}

/// Update, when the server has a newer build (`newer`): it downloads it
/// and hands it to Android's installer ([`server::update_app`]), with how
/// that's going under it.
fn update_button(app: &App, ui: &mut egui::Ui, newer: Option<&ServerApp>, update: &AppUpdate) {
    match update {
        AppUpdate::Downloading { version } => {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                super::spinner(ui);
                ui.label(RichText::new(format!("Downloading {version}...")).weak());
            });
            return;
        }
        AppUpdate::Installing { version } => {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{version} is downloaded: Android asks before installing it. If it doesn't \
                     ask, allow Beep Test to install apps in Android's settings and tap Update \
                     again."
                ))
                .small()
                .weak(),
            );
        }
        AppUpdate::Failed(e) => {
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("The update didn't work: {e}"))
                    .small()
                    .color(Dot::Red.color()),
            );
        }
        AppUpdate::Idle => {}
    }
    if let Some(a) = newer {
        ui.add_space(4.0);
        if super::primary(ui, &format!("Update to {}", a.version)) {
            server::update_app(&app.store, &a.version);
        }
    }
}

/// The "On the server" row, open: the build the server offers, when it
/// was built and the watch app it carries, and what to do about it.
fn server_build_detail(ui: &mut egui::Ui, app: Option<&ServerApp>, dot: Dot) {
    let Some(a) = app else {
        ui.label(
            RichText::new(
                "The server says which build of this app it has each time the phone syncs \
                 with it.",
            )
            .small()
            .weak(),
        );
        return;
    };
    status::fact(ui, "Version", &a.version);
    status::fact(ui, "Built", &super::technical::built_at(a.built));
    if let Some(w) = &a.watch {
        status::fact(
            ui,
            "For the watch",
            &format!("Beep Test {}", watch_app::shown(w)),
        );
    }
    let words = match dot {
        Dot::Amber => "Newer than this one: install it from the server's Phones page.",
        Dot::Green => "The same as this one.",
        _ => "Older than this one.",
    };
    let text = RichText::new(words).small();
    ui.label(if dot == Dot::Amber {
        text.color(status::amber_text(ui))
    } else {
        text.weak()
    });
}

/// The Servers box's Server row, open: the server in use, whom the phone is signed in to
/// it as, and the last sync (Sync now is on its card, under Servers).
pub(crate) fn server_detail(ui: &mut egui::Ui, list: &[Saved], now_ms: i64) {
    let Some(s) = list.iter().find(|s| s.in_use) else {
        let words = if list.is_empty() {
            "Sync results with a Beep server: add one below."
        } else {
            "No server is in use: pick one below."
        };
        ui.label(RichText::new(words).small().weak());
        return;
    };
    status::fact(ui, "Server", &s.title());
    let host = server::host_of(&s.server);
    if host != s.title() {
        status::fact(ui, "Address", &host);
    }
    let Some(email) = &s.email else {
        match &s.last.signed_out {
            Some(why) => {
                ui.label(RichText::new(format!("Signed out: {why}")).color(Dot::Red.color()));
            }
            None => {
                ui.label(
                    RichText::new("Not signed in: sign in below.")
                        .small()
                        .weak(),
                );
            }
        }
        return;
    };
    status::fact(ui, "Signed in as", email);
    let last = s.last.at.map_or_else(
        || "never".into(),
        |at| status::when(at / 1000, now_ms / 1000),
    );
    status::fact(ui, "Last sync", &last);
    if let Some(e) = &s.last.error {
        ui.label(RichText::new(format!("The last sync didn't work: {e}")).color(Dot::Red.color()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::LastSync;

    fn saved(email: Option<&str>, last: LastSync) -> Saved {
        Saved {
            id: 1,
            name: "Home".into(),
            server: "http://192.168.1.2:2022".into(),
            email: email.map(str::to_string),
            in_use: true,
            last,
            app: None,
        }
    }

    #[test]
    fn the_servers_build_is_newer_the_same_or_older() {
        let now = 1_797_422_400; // 16 Dec 2026, 12:00 UTC
        let at = |v: &str, built: i64| ServerApp {
            version: v.into(),
            built,
            watch: Some("0.0.24".into()),
        };
        assert_eq!(
            server_build_summary(None, "0.1.218"),
            (Dot::Off, "Not known yet".into())
        );
        let newer = at("0.1.220", now - 600);
        let (dot, words) = server_build_summary(Some(&newer), "0.1.218");
        assert_eq!(dot, Dot::Amber);
        // The day as well as the time, today's too.
        assert!(words.starts_with("0.1.220 · 16 Dec "), "{words}");
        assert_eq!(words.len(), "0.1.220 · 16 Dec 11:50".len(), "{words}");
        // 0.1.99 is older than 0.1.218, not newer as text would have it.
        assert_eq!(
            server_build_summary(Some(&at("0.1.99", now)), "0.1.218").0,
            Dot::Off
        );
        assert_eq!(
            server_build_summary(Some(&at("0.1.218", now)), "0.1.218").0,
            Dot::Green
        );
        assert_eq!(
            server_build_summary(Some(&at("0.2.1", now)), "0.1.218").0,
            Dot::Amber
        );
        // Not known when built: the version alone.
        assert_eq!(
            server_build_summary(Some(&at("0.1.218", 0)), "0.1.218").1,
            "0.1.218"
        );
    }

    #[test]
    fn the_phone_app_box_says_an_update_or_this_apps_version() {
        let idle = AppUpdate::Idle;
        assert_eq!(
            phone_summary(None, &idle, "0.1.218 · 17 Dec 17:25"),
            (Dot::Green, "0.1.218 · 17 Dec 17:25".into())
        );
        assert_eq!(
            phone_summary(Some(Dot::Off), &idle, "v").0,
            Dot::Green,
            "an older build on the server is nothing to do"
        );
        assert_eq!(
            phone_summary(Some(Dot::Amber), &idle, "v"),
            (Dot::Amber, "Update available".into())
        );
        let down = AppUpdate::Downloading {
            version: "0.1.230".into(),
        };
        assert_eq!(phone_summary(Some(Dot::Amber), &down, "v").0, Dot::Amber);
        assert_eq!(
            phone_summary(Some(Dot::Amber), &AppUpdate::Failed("x".into()), "v"),
            (Dot::Red, "Update failed".into())
        );
    }

    #[test]
    fn the_server_row_says_how_the_server_in_use_is_doing() {
        let now = 1_797_422_400_000;
        assert_eq!(server_summary(&[], false, now), (Dot::Off, "None".into()));
        let unused = Saved {
            in_use: false,
            ..saved(None, LastSync::default())
        };
        assert_eq!(
            server_summary(&[unused], false, now),
            (Dot::Off, "None in use".into())
        );
        let out = saved(
            None,
            LastSync {
                signed_out: Some("unlinked".into()),
                ..LastSync::default()
            },
        );
        assert_eq!(server_summary(&[out], false, now).0, Dot::Red);
        assert_eq!(
            server_summary(&[saved(None, LastSync::default())], false, now),
            (Dot::Amber, "Not signed in".into())
        );
        let me = Some("me@example.com");
        assert_eq!(
            server_summary(&[saved(me, LastSync::default())], false, now),
            (Dot::Green, "Signed in".into())
        );
        assert_eq!(
            server_summary(&[saved(me, LastSync::default())], true, now),
            (Dot::Amber, "Syncing...".into())
        );
        let failed = LastSync {
            at: Some(now - 60_000),
            error: Some("timed out".into()),
            ..LastSync::default()
        };
        assert_eq!(
            server_summary(&[saved(me, failed)], false, now),
            (Dot::Red, "Sync failed".into())
        );
        // Times are ms: three minutes ago, not days.
        let fine = LastSync {
            at: Some(now - 180_000),
            ..LastSync::default()
        };
        assert_eq!(
            server_summary(&[saved(me, fine)], false, now),
            (Dot::Green, "Synced 3 min ago".into())
        );
    }
}
