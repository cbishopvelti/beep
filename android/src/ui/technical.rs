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
//! - **App**: a box with the app's version and when it was built, in the
//!   phone's time zone ([`crate::built`]).

use super::{App, card, section};
use crate::health;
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
    section(ui, "App");
    card(ui, |ui| {
        // Lines of text, not buttons: no touch-sized rows.
        ui.spacing_mut().interact_size.y = ui.text_style_height(&egui::TextStyle::Body);
        row(ui, "Version", crate::VERSION);
        row(ui, "Built", &built_at(crate::built()));
    });
}

/// A line of the App box: the name on the left, the value on the right.
fn row(ui: &mut egui::Ui, name: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(name).weak());
        // A line's height, or right to left would take the whole page's.
        let size = egui::vec2(
            ui.available_width(),
            ui.text_style_height(&egui::TextStyle::Body),
        );
        ui.allocate_ui_with_layout(
            size,
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| ui.label(value),
        );
    });
}

/// "16 Dec 2026, 15:48" in the phone's time zone ("Unknown" when the
/// build didn't say).
pub(crate) fn built_at(unix_s: i64) -> String {
    match health::local(unix_s) {
        Some(t) if unix_s > 0 => format!(
            "{} {} {}, {:02}:{:02}",
            t.day,
            health::MONTHS[(t.month as usize - 1).min(11)],
            t.year,
            t.hour,
            t.minute
        ),
        _ => "Unknown".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::built_at;

    #[test]
    fn build_date() {
        // Midday UTC, so the date is the same in any time zone.
        assert!(built_at(1_797_422_400).starts_with("16 Dec 2026, "));
        assert_eq!(built_at(0), "Unknown");
    }
}
