//! The small outlined chips, as blink's (`src/ui/chip.rs`): "PB" on a
//! card, "Change" and "Allow" beside the direct link's watch, and the
//! rows of choices in Settings' "Beep test" ("20 m", "15 m", "Other").
//! Painted to one fixed height, text
//! centred, so a row of them lines up whatever's inside.

use egui::{Color32, Pos2, Response, Sense, Stroke, StrokeKind, TextStyle, Vec2};

/// Every chip is this tall.
pub const HEIGHT: f32 = 22.0;
/// A filter's chips (Results' test types, the progress chart's dates):
/// small text, so a row holds more of them, and no taller than a tap
/// needs.
pub const FILTER: f32 = 30.0;
/// Space either side of the text.
const PAD: f32 = 8.0;
/// A dot's radius ([`choice_dot`]).
const DOT: f32 = 4.0;

/// What a chip is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Shows something; not tappable.
    Label,
    /// Tap it.
    Button,
}

pub fn show(ui: &mut egui::Ui, text: &str, kind: Kind) -> Response {
    paint(ui, text, kind, None, HEIGHT, None, None)
}

/// A chip in `color`: its edge, its text and a faint fill, so it stands
/// out from the plain ones ("PB").
pub fn tinted(ui: &mut egui::Ui, text: &str, kind: Kind, color: Color32) -> Response {
    paint(ui, text, kind, Some(color), HEIGHT, None, None)
}

/// A chip a touch target high (`height`), for a choice made with it (the
/// test's distance), filled with the accent when `on`, and selected (for
/// TalkBack, and the tests) then.
pub fn choice(ui: &mut egui::Ui, text: &str, on: bool, height: f32) -> Response {
    let tint = on.then_some(super::ACCENT);
    paint(ui, text, Kind::Button, tint, height, Some(on), None)
}

/// A [`choice`] with a dot in `dot` before its text: a filter that is
/// also a chart's key (Results' test types).
pub fn choice_dot(ui: &mut egui::Ui, text: &str, on: bool, height: f32, dot: Color32) -> Response {
    let tint = on.then_some(super::ACCENT);
    paint(ui, text, Kind::Button, tint, height, Some(on), Some(dot))
}

/// A chip to tap, not a choice ("⟳ Sync watch"), a touch target high.
pub fn button(ui: &mut egui::Ui, text: &str, height: f32) -> Response {
    paint(ui, text, Kind::Button, None, height, None, None)
}

/// A [`button`] in `color` (a list's "Delete", in red).
pub fn button_tinted(ui: &mut egui::Ui, text: &str, height: f32, color: Color32) -> Response {
    paint(ui, text, Kind::Button, Some(color), height, None, None)
}

/// How wide a chip of `height` with `text` is, before it's drawn (to leave
/// room for it).
pub fn width(ui: &egui::Ui, text: &str, height: f32) -> f32 {
    let (font, pad) = font_and_pad(ui, height);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER);
    pad + galley.size().x + pad
}

fn font_and_pad(ui: &egui::Ui, height: f32) -> (egui::FontId, f32) {
    if height > FILTER {
        (TextStyle::Body.resolve(ui.style()), 2.0 * PAD)
    } else if height > HEIGHT {
        (TextStyle::Small.resolve(ui.style()), 1.25 * PAD)
    } else {
        (TextStyle::Small.resolve(ui.style()), PAD)
    }
}

fn paint(
    ui: &mut egui::Ui,
    text: &str,
    kind: Kind,
    tint: Option<Color32>,
    height: f32,
    selected: Option<bool>,
    dot: Option<Color32>,
) -> Response {
    let (font, pad) = font_and_pad(ui, height);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font,
        tint.unwrap_or(ui.visuals().text_color()),
    );
    // A dot's room: the dot, and a gap before the text.
    let lead = if dot.is_some() { DOT * 2.0 + DOT } else { 0.0 };
    let size = Vec2::new(pad + lead + galley.size().x + pad, height);
    let sense = if kind == Kind::Label {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, body) = ui.allocate_exact_size(size, sense);
    body.widget_info(|| {
        let typ = if kind == Kind::Label {
            egui::WidgetType::Label
        } else {
            egui::WidgetType::Button
        };
        match selected {
            Some(on) => egui::WidgetInfo::selected(typ, ui.is_enabled(), on, text),
            None => egui::WidgetInfo::labeled(typ, ui.is_enabled(), text),
        }
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.visuals();
        let hot = kind != Kind::Label && body.hovered();
        let stroke = if hot {
            visuals.widgets.hovered.bg_stroke
        } else {
            visuals.widgets.noninteractive.bg_stroke
        };
        let painter = ui.painter();
        if let Some(c) = tint {
            painter.rect_filled(rect, height / 2.0, c.gamma_multiply(0.15));
        }
        painter.rect_stroke(
            rect,
            height / 2.0,
            Stroke::new(1.0_f32, tint.unwrap_or(stroke.color)),
            StrokeKind::Inside,
        );
        if let Some(c) = dot {
            painter.circle_filled(Pos2::new(rect.min.x + pad + DOT, rect.center().y), DOT, c);
        }
        let at = Pos2::new(
            rect.min.x + pad + lead,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(at, galley, tint.unwrap_or(visuals.text_color()));
    }
    body
}

/// The space above and under a card's contents.
pub const GAP: f32 = 10.0;

/// A row of chips that wraps, spaced evenly.
pub fn row<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope(|ui| {
        // Rows take their height from this before the closure runs, so
        // it's set out here, or each row is a touch target high.
        ui.spacing_mut().interact_size.y = HEIGHT;
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        ui.horizontal_wrapped(add).inner
    })
    .inner
}

/// A chip of a setting's row ([`choices`]).
pub struct Choice {
    pub text: String,
    /// The one chosen.
    pub on: bool,
}

/// A setting's row: `label`, then a chip for each choice, beside the label
/// on the right when they fit there, else on their own line under it,
/// wrapping if even that is too narrow (a small phone with large text).
/// Returns which was tapped.
pub fn choices(ui: &mut egui::Ui, label: &str, chips: &[Choice]) -> Option<usize> {
    const TALL: f32 = 40.0;
    const GAP: f32 = 6.0;
    let label_w = ui
        .painter()
        .layout_no_wrap(
            label.to_owned(),
            TextStyle::Body.resolve(ui.style()),
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
    let chips_w: f32 = chips
        .iter()
        .map(|c| width(ui, &c.text, TALL) + GAP)
        .sum::<f32>()
        - GAP;
    let beside = label_w + ui.spacing().item_spacing.x + chips_w <= ui.available_width();
    let mut tapped = None;
    let mut add = |ui: &mut egui::Ui, i: usize, c: &Choice| {
        if choice(ui, &c.text, c.on, TALL).clicked() {
            tapped = Some(i);
        }
    };
    if beside {
        ui.horizontal(|ui| {
            ui.set_min_height(44.0);
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                // Right to left: the last first.
                for (i, c) in chips.iter().enumerate().rev() {
                    add(ui, i, c);
                }
            });
        });
    } else {
        ui.label(label);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
            for (i, c) in chips.iter().enumerate() {
                add(ui, i, c);
            }
        });
    }
    tapped
}
