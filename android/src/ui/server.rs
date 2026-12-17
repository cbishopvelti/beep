//! Technical settings' Server card: signing in to a Beep server (`server/`
//! in this repo) and how its sync is going ([`crate::server`]).
//!
//! Signed out it scans the QR code the server's Phones page shows, or asks
//! for the server's address and the code beside it (or the account's email
//! and password). A QR code read by the phone's camera opens the app with
//! the same ([`take_link`]). Signed in it says where,
//! as whom, when the results last synced, and has Sync now and Sign out.

use super::{App, Page, card, primary, secondary, spinner};
use crate::platform;
use crate::server::{self, Credentials, SignIn};
use egui::RichText;

/// What's typed in the form.
#[derive(Debug, Default)]
pub(crate) struct Form {
    /// The address, `None` until it's filled from the last one used.
    address: Option<String>,
    code: String,
    email: String,
    password: String,
    /// Email and password rather than a code.
    with_password: bool,
    /// What became of the last QR code, when it wasn't a sign-in.
    notice: Option<String>,
}

/// A QR code read by the scanner, or one whose page opened the app: shows
/// Technical settings and signs in with it, or says why it can't.
pub(super) fn take_link(app: &mut App) {
    let Some(link) = server::take_link() else {
        return;
    };
    app.open(Page::Technical);
    app.server.notice = None;
    match (link, server::load(&app.store)) {
        (None, _) => {
            app.server.notice = Some(
                "That QR code isn't a Beep sign-in code. Scan the one on the server's \
                 Phones page."
                    .into(),
            );
        }
        (Some((address, _)), Some(a)) => {
            app.server.notice = Some(if server::normalize_server(&address) == a.server {
                format!("Already signed in to {}.", server::host_of(&a.server))
            } else {
                format!(
                    "Signed in to {} already. Sign out, then scan the code again.",
                    server::host_of(&a.server)
                )
            });
        }
        (Some((address, code)), None) => {
            let form = &mut app.server;
            form.with_password = false;
            form.address = Some(address.clone());
            form.code = code.clone();
            server::start_sign_in(&app.store, &address, Credentials::Code(code));
        }
    }
}

/// The QR code's outcome, when it said something.
fn notice(ui: &mut egui::Ui, notice: Option<&String>) {
    if let Some(n) = notice {
        ui.label(RichText::new(n).color(super::RED));
        ui.add_space(4.0);
    }
}

/// Draws the card.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    match server::load(&app.store) {
        Some(a) => signed_in(app, ui, &a),
        None => signed_out(app, ui),
    }
}

fn signed_in(app: &mut App, ui: &mut egui::Ui, a: &server::Account) {
    let last = server::last_sync(&app.store);
    card(ui, |ui| {
        notice(ui, app.server.notice.as_ref());
        ui.label(format!(
            "Signed in to {} as {}",
            server::host_of(&a.server),
            a.email
        ));
        ui.add_space(4.0);
        if server::syncing() {
            ui.horizontal(|ui| {
                spinner(ui);
                ui.label(RichText::new("Syncing results…").weak());
            });
        } else if let Some(e) = &last.error {
            ui.label(RichText::new(format!("The last sync didn't work: {e}")).color(super::RED));
        } else if let Some(at) = last.at {
            let now = crate::platform::now_ms();
            ui.label(
                RichText::new(format!("Results synced {}", super::status::when(at, now))).weak(),
            );
        } else {
            ui.label(RichText::new("Not synced yet.").weak());
        }
        ui.add_space(8.0);
        if primary(ui, "Sync now") {
            server::sync_soon(&app.store);
        }
        ui.add_space(4.0);
        if secondary(ui, "Sign out", None) {
            app.server.notice = None;
            let store = app.store.clone();
            std::thread::spawn(move || server::sign_out(&store));
        }
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Results, edits, notes and deletes go both ways. Signing out leaves the \
                 results on this phone.",
            )
            .small()
            .weak(),
        );
    });
}

fn signed_out(app: &mut App, ui: &mut egui::Ui) {
    let state = server::sign_in_state();
    let last = server::last_sync(&app.store);
    let form = &mut app.server;
    let address = form
        .address
        .get_or_insert_with(|| server::last_server(&app.store));
    let mut go = None;
    card(ui, |ui| {
        if let Some(why) = &last.signed_out {
            ui.label(RichText::new(format!("Signed out: {why}")).color(super::RED));
            ui.add_space(4.0);
        }
        notice(ui, form.notice.as_ref());
        ui.label(
            RichText::new(
                "Sync your results with a Beep server: open its Phones page and \
                 Link a phone to get a QR code.",
            )
            .weak(),
        );
        ui.add_space(8.0);
        if platform::CAN_SCAN && !form.with_password {
            if state != SignIn::Busy && primary(ui, "Scan QR code") {
                form.notice = None;
                platform::scan_qr();
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Or type in its address and code:").weak());
            ui.add_space(4.0);
        }
        field(ui, "Server address", address, "192.168.1.20:2022", false);
        if form.with_password {
            field(ui, "Email", &mut form.email, "you@example.com", false);
            field(ui, "Password", &mut form.password, "", true);
        } else {
            field(ui, "Code", &mut form.code, "ABCD-EFGH", false);
        }
        ui.add_space(8.0);
        match &state {
            SignIn::Busy => {
                ui.horizontal(|ui| {
                    spinner(ui);
                    ui.label(RichText::new("Signing in…").weak());
                });
            }
            SignIn::Failed(e) => {
                ui.label(RichText::new(e).color(super::RED));
                ui.add_space(4.0);
            }
            SignIn::Idle => {}
        }
        // Under Scan QR code, the typed code's Sign in is the lesser button.
        let sign_in = state != SignIn::Busy
            && if platform::CAN_SCAN && !form.with_password {
                secondary(ui, "Sign in", None)
            } else {
                primary(ui, "Sign in")
            };
        if sign_in {
            form.notice = None;
            go = Some(if form.with_password {
                Credentials::Password {
                    email: form.email.clone(),
                    password: form.password.clone(),
                }
            } else {
                Credentials::Code(form.code.clone())
            });
        }
        ui.add_space(4.0);
        let other = if form.with_password {
            "Use a code instead"
        } else {
            "Use email and password instead"
        };
        if ui.link(other).clicked() {
            form.with_password = !form.with_password;
        }
    });
    if let Some(how) = go {
        let address = address.clone();
        app.server.password.clear();
        server::start_sign_in(&app.store, &address, how);
    }
}

/// A labelled one-line box.
fn field(ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str, password: bool) {
    ui.label(RichText::new(label).small());
    let response = egui::TextEdit::singleline(text)
        .password(password)
        .hint_text(hint)
        .desired_width(ui.available_width())
        .min_size(egui::Vec2::new(0.0, 36.0))
        .vertical_align(egui::Align::Center)
        .show(ui)
        .response;
    response.widget_info(|| egui::WidgetInfo {
        label: Some(label.to_owned()),
        ..egui::WidgetInfo::text_edit(ui.is_enabled(), text.as_str(), text.as_str(), hint)
    });
    ui.add_space(4.0);
}
