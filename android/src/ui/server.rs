//! The Status page's Servers box, under its Phone app box (a page of its
//! own in the menu before), one box that opens and shuts as the others do
//! ([`status::boxed`]): the Beep servers (`server/` in this repo) the
//! phone knows, and which one it syncs its results with
//! ([`crate::server`]).
//!
//! Each server, a hairline between: its name (or its address), whether the phone is
//! signed in to it and as whom, and **Use**, **Edit** and **Delete**. The
//! one in use says how its sync is going, with Sync now and Sign out on
//! the row with Edit and Delete, or, signed out, asks for a code from its
//! Phones page (scanned as a QR code, or typed), or the account's email
//! and password. **Add a server** asks
//! for a name and an address; so does Edit. Delete asks first. Using
//! another server keeps the sign-in of the one before, so switching back
//! needs no new code.
//!
//! A QR code read by the scanner, or one whose page opened the app
//! ([`take_link`]), opens the Status page and signs in to its server, saving it
//! first if it's new. One that opened the app asks first ([`link_dialog`]):
//! any web page can have such a link, and signing in sends the results there.

use super::status::{self, Dot};
use super::{App, Dialog, Page, chip, dialog, medium, primary, secondary, spinner};
use crate::platform;
use crate::server::{self, Credentials, Saved, SignIn};
use egui::RichText;

/// What's typed on the page.
#[derive(Debug, Default)]
pub(crate) struct Form {
    /// The server being added (`id` `None`) or edited, while one is.
    editing: Option<Editing>,
    code: String,
    email: String,
    password: String,
    /// Email and password rather than a code.
    with_password: bool,
    /// What became of the last QR code, or of the last Use.
    notice: Option<String>,
}

impl Form {
    /// The page is left: a server half added or edited is dropped, and so
    /// is a password typed.
    pub(super) fn leave(&mut self) {
        self.editing = None;
        self.password.clear();
        self.notice = None;
    }
}

/// A server's name and address as the add or edit form has them.
#[derive(Debug, Clone, Default)]
struct Editing {
    id: Option<u64>,
    name: String,
    address: String,
}

/// A QR code read by the scanner, or one whose page opened the app: shows
/// the Servers page and signs in to its server with it, asking first if it
/// opened the app, or says why it can't.
pub(super) fn take_link(app: &mut App) {
    let Some((link, from)) = server::take_link() else {
        return;
    };
    app.open(Page::Status);
    app.server.notice = None;
    let Some((address, code)) = link else {
        app.server.notice = Some(
            "That QR code isn't a Beep sign-in code. Scan the one on the server's \
             Phones page."
                .into(),
        );
        return;
    };
    if from == server::From::Link {
        // (The one in use already: nothing to ask, it says so.)
        let address_is = server::normalize_server(&address);
        let known = server::servers(&app.store)
            .iter()
            .any(|s| s.server == address_is && s.in_use && s.email.is_some());
        if !known {
            app.dialog = Some(Dialog::SignInLink(address, code));
            return;
        }
    }
    use_link(app, &address, code);
}

/// Signs in to the server at `address` with a QR code's `code`, saving the
/// server if it's new, or uses the sign-in it has.
fn use_link(app: &mut App, address: &str, code: String) {
    let id = server::find_or_add(&app.store, address);
    let saved = server::servers(&app.store).into_iter().find(|s| s.id == id);
    match saved {
        Some(s) if s.email.is_some() && s.in_use => {
            app.server.notice = Some(format!("Already signed in to {}.", s.title()));
        }
        Some(s) if s.email.is_some() => {
            server::use_server_soon(&app.store, id);
            app.server.notice = Some(format!("Signed in to {} already: using it now.", s.title()));
        }
        _ => {
            let form = &mut app.server;
            form.with_password = false;
            form.code = code.clone();
            server::start_sign_in(&app.store, id, Credentials::Code(code));
        }
    }
}

/// Words for the Servers box's head: "Using Home", or that there's none.
pub(crate) fn head_words(list: &[Saved]) -> String {
    match list.iter().find(|s| s.in_use) {
        Some(s) => format!("Using {}", s.title()),
        None if list.is_empty() => "No servers".into(),
        None => "No server in use".into(),
    }
}

/// Draws the Servers box: its head's dot is the server in use's (as the
/// Phone app box's Server row has it), its words that server's name.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let list = server::servers(&app.store);
    let (dot, _) = super::status_page::server_summary(&list, server::syncing(), platform::now_ms());
    let words = head_words(&list);
    status::boxed(ui, "Servers", dot, &words, |ui| {
        list_body(app, ui, &list, dot);
    });
}

/// What's in the box: each server, a hairline between, then Add a server.
fn list_body(app: &mut App, ui: &mut egui::Ui, list: &[Saved], dot: Dot) {
    if let Some(n) = &app.server.notice {
        ui.label(RichText::new(n).color(super::RED));
        status::line(ui);
    }
    if list.is_empty() && app.server.editing.is_none() {
        ui.label("No servers yet.");
        ui.label(
            RichText::new(
                "Sync your results with a Beep server: open its Phones page and Link a \
                 phone to get a QR code, then scan it here, or add the server by its \
                 address.",
            )
            .weak(),
        );
        status::line(ui);
    }
    for s in list {
        let editing = app
            .server
            .editing
            .as_ref()
            .is_some_and(|e| e.id == Some(s.id));
        if editing {
            edit_card(app, ui);
        } else {
            server_card(app, ui, s, dot);
        }
        status::line(ui);
    }
    ui.add_space(4.0);
    let adding = app.server.editing.as_ref().is_some_and(|e| e.id.is_none());
    if adding {
        edit_card(app, ui);
    } else if app.server.editing.is_none() {
        if primary(ui, "Add a server") {
            edit_form(app, None);
        }
        if platform::CAN_SCAN {
            ui.add_space(4.0);
            if secondary(ui, "Scan QR code", None) {
                app.server.notice = None;
                platform::scan_qr();
            }
        }
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(
            "Results, edits, notes and deletes go both ways with the server in use. \
             Using another, signing out or deleting one leaves the results on this phone.",
        )
        .small()
        .weak(),
    );
}

/// A saved server, in the box. The one in use has `dot` before its name:
/// how it's doing (signed in, how its last sync went), as the box's head.
fn server_card(app: &mut App, ui: &mut egui::Ui, s: &Saved, dot: Dot) {
    let (signing, state) = server::sign_in_state();
    let signing_here = signing == Some(s.id) && state != SignIn::Idle;
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            if s.in_use {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 5.0, dot.color());
            }
            ui.label(RichText::new(s.title()).font(medium(17.0)).strong());
            if s.in_use {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    chip::tinted(ui, "In use", chip::Kind::Label, super::ACCENT);
                });
            }
        });
        if !s.name.trim().is_empty() {
            ui.label(RichText::new(server::host_of(&s.server)).weak());
        }
        ui.add_space(4.0);
        match &s.email {
            Some(email) => {
                ui.label(format!("Signed in as {email}"));
            }
            None => {
                if let Some(why) = &s.last.signed_out {
                    ui.label(RichText::new(format!("Signed out: {why}")).color(super::RED));
                } else {
                    ui.label(RichText::new("Not signed in").weak());
                }
            }
        }
        if server::switching() == Some(s.id) {
            ui.horizontal(|ui| {
                spinner(ui);
                ui.label(RichText::new("Switching to this one…").weak());
            });
        }
        let synced_here = s.in_use && s.email.is_some();
        if synced_here {
            sync_status(ui, s);
        } else if (s.in_use && s.email.is_none()) || signing_here {
            ui.add_space(8.0);
            sign_in_form(app, ui, s.id, &state, signing_here);
        }
        ui.add_space(8.0);
        let mut chosen = None;
        // Filter-chip high, so Sync now, Sign out, Edit and Delete fit on
        // one row on a phone (they wrap where even that is too narrow).
        const H: f32 = chip::FILTER;
        chip::row(ui, |ui| {
            // Signed in to the server in use: Sync now and Sign out go on
            // the row with Edit and Delete.
            if synced_here {
                if chip::button_tinted(ui, "Sync now", H, super::ACCENT).clicked() {
                    chosen = Some("sync");
                }
                if chip::button(ui, "Sign out", H).clicked() {
                    chosen = Some("sign out");
                }
            }
            if !s.in_use
                && server::switching() != Some(s.id)
                && chip::button(ui, "Use", H).clicked()
            {
                chosen = Some("use");
            }
            if chip::button(ui, "Edit", H).clicked() {
                chosen = Some("edit");
            }
            if chip::button_tinted(ui, "Delete", H, super::RED).clicked() {
                chosen = Some("delete");
            }
        });
        match chosen {
            Some("sync") => server::sync_soon(&app.store),
            Some("sign out") => {
                app.server.notice = None;
                let store = app.store.clone();
                std::thread::spawn(move || server::sign_out(&store));
            }
            Some("use") => {
                app.server.notice = None;
                server::clear_sign_in();
                server::use_server_soon(&app.store, s.id);
            }
            Some("edit") => edit_form(app, Some(s.id)),
            Some("delete") => app.dialog = Some(Dialog::DeleteServer(s.id)),
            _ => {}
        }
    });
}

/// Opens the edit form on the saved server `id`, or the add form.
pub(super) fn edit_form(app: &mut App, id: Option<u64>) {
    app.server.notice = None;
    let saved = id.and_then(|id| server::servers(&app.store).into_iter().find(|s| s.id == id));
    app.server.editing = Some(match saved {
        Some(s) => Editing {
            id: Some(s.id),
            name: s.name.clone(),
            address: shown_address(&s.server),
        },
        None => Editing::default(),
    });
}

/// How the server in use's sync is going.
fn sync_status(ui: &mut egui::Ui, s: &Saved) {
    if server::syncing() {
        ui.horizontal(|ui| {
            spinner(ui);
            ui.label(RichText::new("Syncing results…").weak());
        });
    } else if let Some(e) = &s.last.error {
        ui.label(RichText::new(format!("The last sync didn't work: {e}")).color(super::RED));
    } else if let Some(at) = s.last.at {
        // ms, as `when` takes seconds.
        let now = platform::now_ms();
        let when = super::status::when(at / 1000, now / 1000);
        ui.label(RichText::new(format!("Results synced {when}")).weak());
    } else {
        ui.label(RichText::new("Not synced yet.").weak());
    }
}

/// Signing in to the server `id`: Scan QR code (where the phone can), or
/// a code typed in, or the account's email and password.
fn sign_in_form(app: &mut App, ui: &mut egui::Ui, id: u64, state: &SignIn, here: bool) {
    let form = &mut app.server;
    let busy = here && *state == SignIn::Busy;
    let mut go = None;
    if platform::CAN_SCAN && !form.with_password {
        if !busy && primary(ui, "Scan QR code") {
            form.notice = None;
            platform::scan_qr();
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Or type in the code from its Phones page:").weak());
        ui.add_space(4.0);
    }
    if form.with_password {
        field(ui, "Email", &mut form.email, "you@example.com", false);
        field(ui, "Password", &mut form.password, "", true);
    } else {
        field(ui, "Code", &mut form.code, "ABCD-EFGH", false);
    }
    ui.add_space(4.0);
    if here {
        match state {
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
    }
    // Under Scan QR code, the typed code's Sign in is the lesser button.
    let sign_in = !busy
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
    if let Some(how) = go {
        app.server.password.clear();
        server::start_sign_in(&app.store, id, how);
    }
}

/// The add or edit form: a name and an address, Save and Cancel.
fn edit_card(app: &mut App, ui: &mut egui::Ui) {
    let Some(e) = app.server.editing.as_mut() else {
        return;
    };
    let mut save = false;
    let mut cancel = false;
    ui.vertical(|ui| {
        ui.label(
            RichText::new(if e.id.is_some() {
                "Edit server"
            } else {
                "Add a server"
            })
            .font(medium(17.0))
            .strong(),
        );
        ui.add_space(4.0);
        field(ui, "Name", &mut e.name, "Home", false);
        field(
            ui,
            "Server address",
            &mut e.address,
            "192.168.1.20:2022",
            false,
        );
        ui.add_space(4.0);
        let ok = !e.address.trim().is_empty();
        ui.add_enabled_ui(ok, |ui| save = primary(ui, "Save"));
        ui.add_space(4.0);
        cancel = secondary(ui, "Cancel", None);
    });
    if save {
        let e = app.server.editing.take().unwrap_or_default();
        match e.id {
            Some(id) => server::edit(&app.store, id, &e.name, &e.address),
            None => {
                server::add(&app.store, &e.name, &e.address);
            }
        }
    } else if cancel {
        app.server.editing = None;
    }
}

/// An address as the edit form shows it: without the scheme the phone
/// would put back anyway.
fn shown_address(server: &str) -> String {
    let host = server::host_of(server);
    if server::normalize_server(&host) == server {
        host
    } else {
        server.to_string()
    }
}

/// The confirm before deleting a server.
pub(super) fn delete_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::DeleteServer(id)) = app.dialog.clone() else {
        return;
    };
    let Some(s) = server::servers(&app.store).into_iter().find(|s| s.id == id) else {
        app.dialog = None;
        return;
    };
    let mut delete = false;
    let mut cancel = false;
    let modal = dialog::modal(ctx, "delete_server").show(ctx, |ui| {
        dialog::begin(ui);
        dialog::title(ui, &format!("Delete {}?", s.title()));
        ui.add_space(4.0);
        dialog::text(
            ui,
            if s.email.is_some() {
                "It goes from this list, and this phone signs out of it. The results \
                 stay on this phone and on the server."
            } else {
                "It goes from this list. The results stay on this phone."
            },
        );
        dialog::actions(ui, |ui| {
            delete = dialog::button(ui, "Delete", Some(super::RED));
            cancel = dialog::button(ui, "Cancel", None);
        });
    });
    if delete {
        app.dialog = None;
        if app
            .server
            .editing
            .as_ref()
            .is_some_and(|e| e.id == Some(id))
        {
            app.server.editing = None;
        }
        let store = app.store.clone();
        std::thread::spawn(move || server::delete(&store, id));
    } else if cancel || modal.should_close() {
        app.dialog = None;
    }
}

/// The question before signing in with a link that opened the app: a web
/// page or another app may have sent it, and the results go to its server.
pub(super) fn link_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::SignInLink(address, code)) = app.dialog.clone() else {
        return;
    };
    let mut yes = false;
    let mut cancel = false;
    let host = server::host_of(&address);
    let modal = dialog::modal(ctx, "sign_in_link").show(ctx, |ui| {
        dialog::begin(ui);
        dialog::title(ui, &format!("Sync with {host}?"));
        ui.add_space(4.0);
        dialog::text(
            ui,
            "A link asked to sign this phone in to that server. Your results, heart rate logs \
             and notes will be sent to it. Only go on if it's your own Beep server.",
        );
        dialog::actions(ui, |ui| {
            yes = dialog::button(ui, "Sign in", None);
            cancel = dialog::button(ui, "Cancel", None);
        });
    });
    if yes {
        app.dialog = None;
        use_link(app, &address, code);
    } else if cancel || modal.should_close() {
        app.dialog = None;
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
