//! The Technical settings page, opened from the foot of Settings (and from
//! the Treadmill's "Options in Technical settings"), with a back arrow to
//! Settings: what sets how the test is recorded and worked out rather than
//! the test itself, so Settings keeps to the test.
//!
//! - **Recording**: Record GPS speed on the watch, and **Treadmill
//!   incline**: Count braking, Count air resistance and Body weight, for
//!   each level's own incline (`ui/test_settings.rs`'s
//!   [`technical`](super::test_settings::technical)).
//! - **Watch**: Connect to the watch directly, without Gadgetbridge, with
//!   the watch it connects to ([`super::settings::watch`]).
//! - The app's version.

use super::{App, section};
use egui::RichText;

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    super::test_settings::technical(app, ui);

    ui.add_space(12.0);
    section(ui, "Watch");
    super::settings::watch(app, ui);

    ui.add_space(12.0);
    ui.label(RichText::new(format!("Beep Test {}", env!("CARGO_PKG_VERSION"))).weak());
}
