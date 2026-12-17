//! The Status page (the Watch page before it): how the watch and this app
//! are doing, each in a box that opens and shuts ([`status::boxed`]), with
//! a dot for how it's doing in its head.
//!
//! - **Watch**: [`super::watch::show`], the rows the Watch page had, Sync
//!   watch and the watch's settings.
//! - **Phone app**: its version (and when it was built, and the Beep Test
//!   it carries for the watch), and the Beep server it syncs with: which,
//!   whether it's signed in, how the last sync went, Sync now, and the way
//!   to the Servers page, where servers are added and changed.

use super::status::{self, Dot};
use super::{App, Page, chip};
use crate::health;
use crate::platform;
use crate::server::{self, Saved};
use crate::watch_app;
use egui::RichText;

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    super::watch::show(app, ui);
    ui.add_space(8.0);
    phone(app, ui);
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

/// The Phone app box: its dot is the server's, its words the server's when
/// something's wrong or under way, else the app's version.
fn phone(app: &mut App, ui: &mut egui::Ui) {
    let list = server::servers(&app.store);
    let syncing = server::syncing();
    let now_ms = platform::now_ms();
    let (dot, words) = server_summary(&list, syncing, now_ms);
    let head = match dot {
        Dot::Red | Dot::Amber => words.clone(),
        _ => crate::VERSION.to_string(),
    };
    let mut open_servers = false;
    status::boxed(ui, "Phone app", dot, &head, dot == Dot::Red, |ui| {
        status::row(ui, "Version", None, crate::VERSION, false, |ui| {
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
        status::line(ui);
        status::row(ui, "Server", Some(dot), &words, dot == Dot::Red, |ui| {
            server_detail(app, ui, &list, now_ms);
        });
        ui.add_space(4.0);
        open_servers = chip::button(ui, "Servers", 40.0).clicked();
    });
    if open_servers {
        app.open(Page::Servers);
    }
}

/// The Server row, open: the server in use, whom the phone is signed in to
/// it as, the last sync, and Sync now.
fn server_detail(app: &App, ui: &mut egui::Ui, list: &[Saved], now_ms: i64) {
    let Some(s) = list.iter().find(|s| s.in_use) else {
        let words = if list.is_empty() {
            "Sync results with a Beep server: add one on the Servers page."
        } else {
            "No server is in use: pick one on the Servers page."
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
                    RichText::new("Not signed in: sign in on the Servers page.")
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
    if server::syncing() {
        ui.horizontal(|ui| {
            super::spinner(ui);
            ui.label(RichText::new("Syncing results...").weak());
        });
    } else if super::secondary(ui, "Sync now", None) {
        server::sync_soon(&app.store);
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
        }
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
