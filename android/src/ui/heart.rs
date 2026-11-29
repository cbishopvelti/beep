//! Settings' "Heart rate" section, the pop-up that asks whether to take a
//! rate a test saw, and the zone colours (`crate::heart`).
//!
//! - **Age**, **Resting** and **Maximum**, each a stepper (hold a button to
//!   run through the numbers). Setting the age sets the other two from it;
//!   either can then be changed. What the steppers gathered is saved when
//!   the finger lifts (or the page is left).
//! - The pop-up ([`dialog`]): "Update to 192" takes the rate seen, "Keep
//!   185" keeps the saved one and isn't asked again for that rate. It isn't
//!   opened while a test counts down or runs, or over the menu or another
//!   pop-up ([`offer`]).

use super::{App, Dialog, card, dialog, status};
use crate::heart::{self, AGE, GAP, Heart, MAX, MIN};
use crate::platform;
use egui::{Color32, RichText, Sense, Vec2};

/// The age, and the rates, the steppers start from when none is set.
pub const FIRST_AGE: u32 = 30;
const FIRST_MAX: u32 = 190;

/// The section's own state: what the steppers gathered, not yet saved.
#[derive(Debug, Default)]
pub(crate) struct State {
    draft: Option<Heart>,
}

impl State {
    /// Saves what the steppers gathered, if anything.
    pub fn flush(&mut self, app_error: &mut Option<String>, store: &crate::store::Store) {
        if let Some(h) = self.draft.take() {
            if let Err(e) = heart::save(store, h) {
                *app_error = Some(format!("Couldn't save your heart rate: {e}"));
            }
            platform::changed();
        }
    }
}

/// A zone's colour, readable as text on the page.
pub(crate) fn zone_color(ui: &egui::Ui, zone: u8) -> Color32 {
    match zone {
        0 => ui.visuals().weak_text_color(),
        1 => Color32::from_rgb(0x7a, 0x8a, 0xa6),
        2 => super::ACCENT,
        3 => status::green_text(ui),
        4 => status::amber_text(ui),
        _ => super::RED,
    }
}

/// What the age gives, in a line.
pub(crate) fn from_age_words(age: u32) -> String {
    format!(
        "At {age}: resting {}, maximum {} (220 less your age). Change either if you know yours.",
        heart::min_for_age(age),
        heart::max_for_age(age)
    )
}

fn value(v: Option<u32>, unit: &str) -> String {
    v.map_or_else(|| "Not set".to_string(), |v| format!("{v}{unit}"))
}

/// Draws the section (its heading is the page's).
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let h = app.heart.draft.unwrap_or(app.view.heart);
    let mut next = h;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let dir = stepper(
            ui,
            "Age",
            &value(h.age, ""),
            ("Younger", h.age.is_none_or(|a| a > AGE.0)),
            ("Older", h.age.is_none_or(|a| a < AGE.1)),
        );
        if dir != 0 {
            let age = h.age.map_or(FIRST_AGE, |a| a.saturating_add_signed(dir));
            next = h.with_age(age);
        }
        // Each rate's own range, short of the other.
        let top = h.max.map_or(MIN.1, |m| m.saturating_sub(GAP).min(MIN.1));
        let dir = stepper(
            ui,
            "Resting heart rate",
            &value(h.min, " bpm"),
            ("Lower resting", h.min.is_none_or(|m| m > MIN.0)),
            ("Higher resting", h.min.is_none_or(|m| m < top)),
        );
        if dir != 0 {
            let first = heart::min_for_age(h.age.unwrap_or(FIRST_AGE));
            next = h.with_min(h.min.map_or(first, |m| m.saturating_add_signed(dir)));
        }
        let bottom = h.min.map_or(MAX.0, |m| (m + GAP).max(MAX.0));
        let dir = stepper(
            ui,
            "Maximum heart rate",
            &value(h.max, " bpm"),
            ("Lower maximum", h.max.is_none_or(|m| m > bottom)),
            ("Higher maximum", h.max.is_none_or(|m| m < MAX.1)),
        );
        if dir != 0 {
            next = h.with_max(h.max.map_or(FIRST_MAX, |m| m.saturating_add_signed(dir)));
        }
        let small = |ui: &mut egui::Ui, words: &str| {
            ui.add(egui::Label::new(RichText::new(words).small().weak()).wrap());
        };
        if let Some(age) = h.age {
            small(ui, &from_age_words(age));
        } else {
            small(
                ui,
                "Set your age and both rates are worked out from it. You can then change either.",
            );
        }
        small(
            ui,
            "The Test page shows your heart rate as a % of the way from resting to maximum, \
             coloured by zone. If a test sees a rate past these, you're asked whether to update \
             them. They stay on this phone.",
        );
    });
    if next != h {
        app.heart.draft = Some(next);
    }
    if app.heart.draft.is_some() {
        if ui.input(|i| i.pointer.any_down()) {
            ui.ctx().request_repaint();
        } else {
            app.heart.flush(&mut app.error, &app.store);
        }
    }
}

/// Opens the pop-up for what the tests saw, when there's something and
/// nothing is in its way.
pub(super) fn offer(app: &mut App) {
    if let Some(s) = app.view.suggest
        && app.dialog.is_none()
        && !app.menu_open
        && !platform::test_active()
    {
        app.dialog = Some(Dialog::Heart(s));
    }
}

/// "Update your maximum heart rate?"
pub(super) fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::Heart(s)) = app.dialog else {
        return;
    };
    let (title, words) = s.words();
    let mut take = false;
    let mut keep = false;
    let modal = dialog::modal(ctx, "heart_rate").show(ctx, |ui| {
        dialog::begin(ui);
        dialog::title(ui, &title);
        ui.add_space(4.0);
        dialog::text(ui, &words);
        dialog::actions(ui, |ui| {
            take = dialog::button(ui, &format!("Update to {}", s.seen), Some(super::ACCENT));
            keep = dialog::button(ui, &format!("Keep {}", s.saved), None);
        });
    });
    if take || keep || modal.should_close() {
        // Shut any other way (the back key, a tap outside): kept, as "Keep".
        if let Err(e) = heart::answer(&app.store, s, take) {
            app.error = Some(format!("Couldn't save your heart rate: {e}"));
        }
        app.dialog = None;
        app.view.suggest = None;
        platform::changed();
    }
}

/// A stepper's row, as the Beep test section's (a copy, with buttons that
/// repeat while held): `label` on the left, then "−", the value and "+" (each
/// button named for TalkBack and the tests, and on only while it can go
/// that way). Under the label when they don't fit beside it. -1, 0 or 1.
fn stepper(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    (less, can_less): (&str, bool),
    (more, can_more): (&str, bool),
) -> i32 {
    const TALL: f32 = 40.0;
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = |t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    };
    // The value's room: its longest ("Not set", "100 bpm"), so the buttons
    // don't move as it changes.
    let value_w = width("000 bpm").max(width(value)) + 8.0;
    let controls = TALL + value_w + TALL + 2.0 * 6.0;
    let beside = width(label) + ui.spacing().item_spacing.x + controls <= ui.available_width();
    let mut dir = 0;
    let mut add = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if round_button(ui, "−", less, can_less) {
            dir = -1;
        }
        ui.allocate_ui_with_layout(
            Vec2::new(value_w, TALL),
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| ui.label(RichText::new(value).strong()),
        );
        if round_button(ui, "+", more, can_more) {
            dir = 1;
        }
    };
    if beside {
        ui.horizontal(|ui| {
            ui.set_min_height(TALL);
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right to left: drawn from the "+" back.
                ui.allocate_ui_with_layout(
                    Vec2::new(controls, TALL),
                    egui::Layout::left_to_right(egui::Align::Center),
                    &mut add,
                );
            });
        });
    } else {
        ui.label(label);
        ui.horizontal(|ui| {
            ui.set_min_height(TALL);
            add(ui);
        });
    }
    dir
}

/// A round outlined button with `text` ("−", "+") in it, named `name`.
fn round_button(ui: &mut egui::Ui, text: &str, name: &str, enabled: bool) -> bool {
    const SIZE: f32 = 40.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIZE), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
    let visuals = ui.visuals();
    let color = if enabled {
        super::ACCENT
    } else {
        visuals.weak_text_color().gamma_multiply(0.5)
    };
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.circle_filled(
            rect.center(),
            SIZE / 2.0,
            super::ACCENT.gamma_multiply(0.15),
        );
    }
    painter.circle_stroke(
        rect.center(),
        SIZE / 2.0 - 1.0,
        egui::Stroke::new(1.5_f32, color),
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(24.0),
        color,
    );
    enabled && (response.clicked() || repeats(ui, &response))
}

/// How long a button is held before it repeats, and how often it then
/// does, s.
const REPEAT_AFTER: f64 = 0.8;
const REPEAT_EVERY: f64 = 0.1;

/// Whether a button held down steps again this frame: after
/// [`REPEAT_AFTER`] (past where a short press is still a tap), every
/// [`REPEAT_EVERY`], so a number far off doesn't take a tap a step.
fn repeats(ui: &egui::Ui, response: &egui::Response) -> bool {
    if !response.is_pointer_button_down_on() {
        return false;
    }
    let (now, since) = ui.input(|i| (i.time, i.pointer.press_start_time()));
    let Some(since) = since else {
        return false;
    };
    ui.ctx().request_repaint();
    let first = since + REPEAT_AFTER;
    if now < first {
        return false;
    }
    // (A time kept from an earlier press counts as none.)
    let last: f64 = ui
        .data(|d| d.get_temp(response.id))
        .filter(|&l| l >= first)
        .unwrap_or(first - REPEAT_EVERY);
    let due = now - last >= REPEAT_EVERY;
    if due {
        ui.data_mut(|d| d.insert_temp(response.id, now));
    }
    due
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_age_line_gives_both_rates() {
        assert_eq!(
            from_age_words(35),
            "At 35: resting 65, maximum 185 (220 less your age). Change either if you know yours."
        );
        assert_eq!(value(None, " bpm"), "Not set");
        assert_eq!(value(Some(65), " bpm"), "65 bpm");
    }
}
