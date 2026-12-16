//! The Technical settings page, in the menu after Settings: what changes how a test sounds, shows and is
//! recorded, and how the phone reaches the watch, rather than the test
//! itself, so Settings keeps to what sets the test (the treadmill's
//! incline, braking and weight included: Chris counts them as the test's).
//!
//! - **Sounds** (Beep on the phone, Say at each new level), **Rings** (Test
//!   ring levels, Police role levels with the bell and the voice) and
//!   **Recording** (Record GPS speed on the watch): `ui/test_settings.rs`'s
//!   [`technical`](super::test_settings::technical).
//! - **Theme** ([`super::settings::theme`]).
//! - **Watch**: Connect to the watch directly, without Gadgetbridge, with
//!   the watch it connects to ([`super::settings::watch`]).
//! - **Server**: signing in to a Beep server to sync results with it
//!   ([`super::server`]).
//! - The app's version.

use super::{App, section};
use egui::RichText;

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    super::test_settings::technical(app, ui);

    ui.add_space(12.0);
    super::settings::theme(app, ui);

    ui.add_space(12.0);
    section(ui, "Watch");
    super::settings::watch(app, ui);

    ui.add_space(12.0);
    section(ui, "Server");
    super::server::show(app, ui);

    ui.add_space(12.0);
    ui.label(RichText::new(format!("Beep Test {}", env!("CARGO_PKG_VERSION"))).weak());
}
