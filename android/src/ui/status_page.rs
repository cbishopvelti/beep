//! The Status page (the Watch page before it): how the watch and this app
//! are doing, each in a box that opens and shuts ([`status::boxed`]), with
//! a dot for how it's doing in its head.
//!
//! - **Watch**: [`super::watch::show`], the rows the Watch page had and
//!   Sync watch.
//! - **Phone app**: this app's version and when it was built (and the
//!   Beep Test it carries for the watch); the build the server in use
//!   offers (its Phones page's, which it says with each sync token):
//!   that it's the same as this app when it's of the same code
//!   ([`Against`]), else its version and date, amber when it's newer or
//!   the same version of different code; when newer, **Update to 0.1.N**,
//!   which downloads it from the server and hands it to Android's
//!   installer ([`server::update_app`]).
//! - **Servers**, a box under it (`ui/server.rs`, a page of its own
//!   before): the list, with Use, Edit, Delete, Add a server and Scan QR
//!   code; the one in use has a dot for how it's doing (signed in, how the
//!   last sync went: [`server_summary`]).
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

/// How the server's build compares with this app.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Against {
    /// The same code, by its fingerprint, whatever its version and time.
    Same,
    /// The same app code, compiled with another bdb.
    OtherBdb,
    /// A higher version: an update.
    Newer,
    /// The same version from different code: two branches with as many
    /// changes each.
    Differs,
    /// The same version, and one side doesn't say its code.
    SameVersion,
    /// A lower version.
    Older,
}

impl Against {
    /// Compares the server's build with this app's version and code
    /// ([`crate::VERSION`], [`crate::CODE`]).
    fn of(theirs: &ServerApp, version: &str, code: &str) -> Against {
        let known = theirs.code.as_deref().filter(|_| !code.is_empty());
        if let Some(c) = known {
            // `<app>.<bdb>`.
            let app = |c: &str| c.split('.').next().unwrap_or("").to_string();
            if c == code {
                return Against::Same;
            }
            if app(c) == app(code) {
                return Against::OtherBdb;
            }
        }
        match numbers(&theirs.version).cmp(&numbers(version)) {
            std::cmp::Ordering::Greater => Against::Newer,
            std::cmp::Ordering::Less => Against::Older,
            std::cmp::Ordering::Equal if known.is_some() => Against::Differs,
            std::cmp::Ordering::Equal => Against::SameVersion,
        }
    }

    /// The "On the server" row's dot: green for the same code, amber for
    /// something to know about, grey for nothing to do.
    fn dot(self) -> Dot {
        match self {
            Against::Same => Dot::Green,
            Against::Newer | Against::Differs => Dot::Amber,
            Against::OtherBdb | Against::SameVersion | Against::Older => Dot::Off,
        }
    }

    /// What it means, for the row's detail.
    fn meaning(self) -> &'static str {
        match self {
            Against::Same => {
                "The same code as this app, so there's nothing to update. A different build \
                 time only means it was built separately."
            }
            Against::OtherBdb => {
                "The same app code as this one, built with a different copy of bdb, its database."
            }
            Against::Newer => "Newer than this one: install it from the server's Phones page.",
            Against::Differs => {
                "The same version as this app, but different code. The version counts changes, \
                 so two branches can have the same one."
            }
            Against::SameVersion => {
                "The same version as this app. Whether the code is the same isn't known: the \
                 server, or its build, is from before they said."
            }
            Against::Older => "Older than this one.",
        }
    }
}

/// The "On the server" row's words: that it's the same as this app, or the
/// same version of different code; else its version and when it was built.
fn server_build_words(app: &ServerApp, against: Against) -> String {
    match against {
        Against::Same => "Same as this app".into(),
        Against::Differs => "Different code".into(),
        _ => version_words(&app.version, app.built),
    }
}

/// The Phone app box's dot and words: an update on its way or failed, or
/// how the server's build compares (`against`) when that's worth saying;
/// else green with this app's version and when it was built (`built`,
/// Unix s).
pub(crate) fn phone_summary(
    against: Option<Against>,
    update: &AppUpdate,
    version: &str,
    built: i64,
) -> (Dot, String) {
    match update {
        AppUpdate::Failed(_) => return (Dot::Red, "Update failed".into()),
        AppUpdate::Downloading { .. } => return (Dot::Amber, "Downloading...".into()),
        _ => {}
    }
    match against {
        Some(Against::Newer) => (Dot::Amber, "Update available".into()),
        Some(Against::Differs) => (Dot::Amber, "Server's code differs".into()),
        Some(Against::Same) => (Dot::Green, format!("Same as the server · {version}")),
        _ => (Dot::Green, version_words(version, built)),
    }
}

/// The Phone app box: this app's version and build date, the build the
/// server in use offers, and Update when that's newer.
fn phone(app: &mut App, ui: &mut egui::Ui) {
    let list = server::servers(&app.store);
    let ours = version_words(crate::VERSION, crate::built());
    let in_use = list.iter().find(|s| s.in_use && s.email.is_some());
    let theirs = in_use.and_then(|s| s.app.as_ref());
    let against = theirs.map(|a| Against::of(a, crate::VERSION, crate::CODE));
    let update = server::app_update();
    let (dot, head) = phone_summary(against, &update, crate::VERSION, crate::built());
    status::boxed(ui, "Phone app", dot, &head, |ui| {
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
        if in_use.is_none() {
            return;
        }
        status::line(ui);
        let build = theirs.zip(against);
        let (dot, words) = match build {
            Some((a, against)) => (against.dot(), server_build_words(a, against)),
            None => (Dot::Off, "Not known yet".into()),
        };
        status::row(ui, "On the server", Some(dot), &words, false, |ui| {
            server_build_detail(ui, build);
        });
        let newer = theirs.filter(|_| against == Some(Against::Newer));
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
fn server_build_detail(ui: &mut egui::Ui, build: Option<(&ServerApp, Against)>) {
    let Some((a, against)) = build else {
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
    let text = RichText::new(against.meaning()).small();
    ui.label(if against.dot() == Dot::Amber {
        text.color(status::amber_text(ui))
    } else {
        text.weak()
    });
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

    /// The server's build: a version and its code.
    fn at(version: &str, code: Option<&str>) -> ServerApp {
        ServerApp {
            version: version.into(),
            built: 1_797_422_400 - 600, // 16 Dec 2026, 11:50 UTC
            watch: Some("0.0.24".into()),
            code: code.map(str::to_string),
        }
    }

    #[test]
    fn the_servers_build_is_newer_or_older_by_its_version() {
        let of = |v: &str| Against::of(&at(v, None), "0.1.218", "aa.bb");
        assert_eq!(of("0.1.220"), Against::Newer);
        assert_eq!(of("0.2.1"), Against::Newer);
        // 0.1.99 is older than 0.1.218, not newer as text would have it.
        assert_eq!(of("0.1.99"), Against::Older);
        // Different code doesn't change which is newer.
        let of = |v: &str| Against::of(&at(v, Some("cc.bb")), "0.1.218", "aa.bb");
        assert_eq!(of("0.1.220"), Against::Newer);
        assert_eq!(of("0.1.99"), Against::Older);

        let words = server_build_words(&at("0.1.220", None), Against::Newer);
        // The day as well as the time, today's too.
        assert!(words.starts_with("0.1.220 · 16 Dec "), "{words}");
        assert_eq!(words.len(), "0.1.220 · 16 Dec 11:50".len(), "{words}");
        // Not known when built: the version alone.
        let undated = ServerApp {
            built: 0,
            ..at("0.1.220", None)
        };
        assert_eq!(server_build_words(&undated, Against::Newer), "0.1.220");
    }

    #[test]
    fn the_same_version_is_the_same_app_only_with_the_same_code() {
        let of = |code: Option<&str>| Against::of(&at("0.1.218", code), "0.1.218", "aa.bb");
        assert_eq!(of(Some("aa.bb")), Against::Same);
        assert_eq!(of(Some("cc.bb")), Against::Differs);
        assert_eq!(of(Some("aa.dd")), Against::OtherBdb);
        // A server from before builds said their code, or this app built
        // where git couldn't say: neither is called the same.
        assert_eq!(of(None), Against::SameVersion);
        assert_eq!(
            Against::of(&at("0.1.218", Some("aa.bb")), "0.1.218", ""),
            Against::SameVersion
        );
        // The same code under a higher version is no update.
        assert_eq!(
            Against::of(&at("0.1.220", Some("aa.bb")), "0.1.218", "aa.bb"),
            Against::Same
        );
    }

    #[test]
    fn the_phone_app_box_says_an_update_or_this_apps_version() {
        let idle = AppUpdate::Idle;
        let built = 1_797_422_400;
        let ours = version_words("0.1.218", built);
        for against in [
            None,
            // An older build on the server is nothing to do.
            Some(Against::Older),
            Some(Against::OtherBdb),
            Some(Against::SameVersion),
        ] {
            assert_eq!(
                phone_summary(against, &idle, "0.1.218", built),
                (Dot::Green, ours.clone())
            );
        }
        assert_eq!(
            phone_summary(Some(Against::Same), &idle, "0.1.218", built),
            (Dot::Green, "Same as the server · 0.1.218".into())
        );
        assert_eq!(
            phone_summary(Some(Against::Differs), &idle, "0.1.218", built),
            (Dot::Amber, "Server's code differs".into())
        );
        let newer = Some(Against::Newer);
        assert_eq!(
            phone_summary(newer, &idle, "v", 0),
            (Dot::Amber, "Update available".into())
        );
        let down = AppUpdate::Downloading {
            version: "0.1.230".into(),
        };
        assert_eq!(phone_summary(newer, &down, "v", 0).0, Dot::Amber);
        assert_eq!(
            phone_summary(newer, &AppUpdate::Failed("x".into()), "v", 0),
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
