//! Settings' "Heart rate" section, the pop-up that asks whether to take a
//! rate a test saw, and the zone colours (`crate::heart`).
//!
//! - **Age**, **Resting** and **Maximum**, each a stepper (hold a button to
//!   run through the numbers). Setting the age sets the other two from it;
//!   either can then be changed. What the steppers gathered is saved when
//!   the finger lifts (or the page is left).
//! - **The rings' colours** on the Test page: the heart rate through the
//!   test is kept as it's heard ([`Trail`], by seconds into the test), and
//!   each part of a ring is drawn in the colour of the heart rate when it
//!   was run ([`arc`]): a continuous range through the zones' colours
//!   ([`ring_color`]), each zone's own colour at its middle.
//! - The pop-up ([`dialog`]): "Update to 192" takes the rate seen, "Keep
//!   185" keeps the saved one and isn't asked again for that rate. It isn't
//!   opened while a test counts down or runs, or over the menu or another
//!   pop-up ([`offer`]).

use super::{App, Dialog, card, dialog, status};
use crate::heart::{self, AGE, GAP, Heart, MAX, MIN};
use crate::platform;
use egui::{Color32, Pos2, RichText, Sense, Vec2};
use std::f32::consts::TAU;

/// The age, and the rates, the steppers start from when none is set.
pub const FIRST_AGE: u32 = 30;
const FIRST_MAX: u32 = 190;

/// The section's own state: what the steppers gathered, not yet saved.
#[derive(Debug, Default)]
pub(crate) struct State {
    draft: Option<Heart>,
    /// The heart rate through the test that's running.
    pub trail: Trail,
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

/// The rings' colours: each zone's own at its middle (zone 1's at 55%, zone
/// 5's at 95%), and "below zone 1" at 45% and under.
const RING_STOPS: [(f32, Color32); 6] = [
    (45.0, Color32::from_rgb(0x8a, 0x8f, 0x98)),
    (55.0, Color32::from_rgb(0x7a, 0x8a, 0xa6)),
    (65.0, super::ACCENT),
    (75.0, super::GREEN),
    (85.0, super::AMBER),
    (95.0, super::RED),
];

/// The colour of a heart rate `percent` on the rings: a continuous range
/// through the zones' colours.
pub(crate) fn ring_color(percent: f32) -> Color32 {
    let (first, last) = (RING_STOPS[0], RING_STOPS[RING_STOPS.len() - 1]);
    if percent.is_nan() || percent <= first.0 {
        return first.1;
    }
    for pair in RING_STOPS.windows(2) {
        let ((p0, c0), (p1, c1)) = (pair[0], pair[1]);
        if percent <= p1 {
            return c0.lerp_to_gamma(c1, (percent - p0) / (p1 - p0));
        }
    }
    last.1
}

/// SPIKE: one colour a zone, and the zones' lines (`BEEP_RING_ZONES`).
pub(crate) fn spike_zones() -> bool {
    std::env::var_os("BEEP_RING_ZONES").is_some()
}

/// SPIKE: how much of a band's width the fill for `percent` of the
/// maximum takes ([`area`]).
pub(crate) fn band_share(percent: f32) -> f32 {
    0.2 + 0.8 * ((percent - 50.0) / 50.0).clamp(0.0, 1.0)
}

/// How far apart two readings can be and still be joined, and how far from
/// one a time can be and still take it, s.
const JOIN_S: f32 = 8.0;
const NEAR_S: f32 = 4.0;
/// The least time between two readings kept, s.
const EVERY_S: f32 = 0.25;

/// The running test's heart rate so far ([`Trail::stats`]), bpm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stats {
    pub avg: u32,
    pub min: u32,
    pub max: u32,
}

/// The heart rate through the running test: (seconds into the test, bpm),
/// in order, as the Test page's snapshot gave them.
#[derive(Debug, Default)]
pub(crate) struct Trail {
    samples: Vec<(f32, f32)>,
}

impl Trail {
    /// Notes the heart rate `bpm` at `t` s into the test that's `running`.
    /// A countdown, or a time before the last one (another test), starts
    /// it afresh.
    pub fn record(&mut self, running: bool, t: f64, bpm: Option<u32>) {
        let t = t as f32;
        if !running || self.samples.last().is_some_and(|l| t < l.0 - 1.0) {
            self.samples.clear();
        }
        if let Some(bpm) = bpm
            && running
            && self.samples.last().is_none_or(|l| t - l.0 >= EVERY_S)
        {
            self.samples.push((t, bpm as f32));
        }
    }

    /// The heart rate at `t` s into the test: between the readings either
    /// side when they're close, else the nearest when that's close; `None`
    /// where none was heard (the phone was elsewhere, or the watch lost).
    pub fn bpm_at(&self, t: f64) -> Option<f32> {
        let t = t as f32;
        let i = self.samples.partition_point(|s| s.0 <= t);
        let before = i.checked_sub(1).map(|i| self.samples[i]);
        let after = self.samples.get(i).copied();
        match (before, after) {
            (Some(a), Some(b)) if b.0 - a.0 <= JOIN_S => {
                Some(a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0).max(1e-3))
            }
            (a, b) => [a, b]
                .into_iter()
                .flatten()
                .filter(|s| (s.0 - t).abs() <= NEAR_S)
                .min_by(|x, y| (x.0 - t).abs().total_cmp(&(y.0 - t).abs()))
                .map(|s| s.1),
        }
    }

    /// The readings kept, for the Test page's graph: (seconds into the
    /// test, bpm), in order.
    pub fn series(&self) -> Vec<(f64, f64)> {
        self.samples
            .iter()
            .map(|s| (f64::from(s.0), f64::from(s.1)))
            .collect()
    }

    /// The test's heart rate so far: its average (of the readings kept),
    /// its lowest and its highest, bpm. `None` until one is heard.
    pub fn stats(&self) -> Option<Stats> {
        let n = self.samples.len();
        if n == 0 {
            return None;
        }
        let sum: f64 = self.samples.iter().map(|s| f64::from(s.1)).sum();
        let low = self
            .samples
            .iter()
            .map(|s| s.1)
            .fold(f32::INFINITY, f32::min);
        let high = self.samples.iter().map(|s| s.1).fold(0.0, f32::max);
        Some(Stats {
            avg: (sum / n as f64).round() as u32,
            min: low.round() as u32,
            max: high.round() as u32,
        })
    }

    /// SPIKE: how high in a ring's band the heart rate at `t` s is drawn,
    /// 0 (its inner edge) to 1: 45% of the maximum to 100%.
    pub fn height_at(&self, heart: &Heart, t: f64) -> Option<f32> {
        let percent = heart.percent_of(f64::from(self.bpm_at(t)?))? as f32;
        if spike_zones() {
            return Some(((percent - 50.0) / 50.0).clamp(0.0, 1.0));
        }
        Some(((percent - 45.0) / 55.0).clamp(0.0, 1.0))
    }

    /// The ring's colour for `t` s into the test, with the rates `heart`:
    /// `None` with no maximum set or no heart rate heard about then.
    pub fn color_at(&self, heart: &Heart, t: f64) -> Option<Color32> {
        let percent = heart.percent_of(f64::from(self.bpm_at(t)?))?;
        if spike_zones() {
            // One colour a zone: the zone's own.
            let zone = ((percent / 10.0).floor() as i32 - 4).clamp(0, 5) as usize;
            return Some(RING_STOPS[zone].1);
        }
        Some(ring_color(percent as f32))
    }
}

impl App {
    /// Fills the running test's heart rate trail with a made-up climb from
    /// 95 bpm to `bpm` now, `t` s in (the desktop's screenshots use it: its
    /// pretend watch joins a test part-way, with nothing heard before).
    pub fn demo_heart_trail(&mut self, t: f64, bpm: u32) {
        let trail = &mut self.heart.trail;
        trail.samples.clear();
        let mut at = 0.0;
        while at < t {
            let share = (at / t).powf(0.7) as f32;
            // SPIKE: a heart's ripple, so the line isn't a ruled curve.
            let ripple = if std::env::var_os("BEEP_RING_LINE").is_some() {
                (3.0 * (at / 21.0).sin() + 1.5 * (at / 8.0).sin()) as f32
            } else {
                0.0
            };
            trail
                .samples
                .push((at as f32, 95.0 + (bpm as f32 - 95.0) * share + ripple));
            at += 1.0;
        }
    }
}

/// Keeps the trail of the test that's counting down or running, whichever
/// page is open.
pub(super) fn track(app: &mut App) {
    if platform::test_active() {
        let s = platform::test_snapshot(&app.view.watch, &app.view.settings);
        let running = s.phase == crate::run::Phase::Running;
        app.heart.trail.record(running, s.t, s.bpm);
    }
}

/// An arc of the ring of radius `r` around `c`, from `a0` to `a1` of a turn
/// past twelve o'clock, clockwise, `width` thick, with round ends when
/// `round`: each part in `color_at`'s colour for its place (the fraction of
/// a turn), or `plain` where that's `None`. One mesh, its colours blended
/// between points a couple of points apart, with soft edges.
#[allow(clippy::too_many_arguments)]
pub(crate) fn arc(
    painter: &egui::Painter,
    c: Pos2,
    r: f32,
    a0: f32,
    a1: f32,
    width: f32,
    plain: Color32,
    round: bool,
    color_at: impl Fn(f32) -> Option<Color32>,
) {
    let span = a1 - a0;
    if span <= 0.0005 {
        return;
    }
    let n = ((span * TAU * r / 2.0).ceil() as usize).clamp(2, 720);
    let feather = 1.0 / painter.ctx().pixels_per_point();
    let half = width / 2.0;
    // Across the stroke: clear, the colour, the colour, clear.
    let radii = [r + half + feather, r + half, r - half, r - half - feather];
    let mut mesh = egui::Mesh::default();
    let mut ends = [plain; 2];
    for i in 0..=n {
        let turn = a0 + span * i as f32 / n as f32;
        let color = color_at(turn).unwrap_or(plain);
        if i == 0 {
            ends[0] = color;
        }
        ends[1] = color;
        let a = TAU * turn - TAU / 4.0;
        let dir = Vec2::new(a.cos(), a.sin());
        for (k, radius) in radii.into_iter().enumerate() {
            let shade = if k == 0 || k == 3 {
                Color32::TRANSPARENT
            } else {
                color
            };
            mesh.colored_vertex(c + radius * dir, shade);
        }
        if i > 0 {
            let at = (i as u32 - 1) * 4;
            for k in 0..3 {
                let (p, q) = (at + k, at + 4 + k);
                mesh.add_triangle(p, q, p + 1);
                mesh.add_triangle(p + 1, q, q + 1);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    if round {
        for (turn, color) in [(a0, ends[0]), (a1, ends[1])] {
            let a = TAU * turn - TAU / 4.0;
            painter.circle_filled(c + r * Vec2::new(a.cos(), a.sin()), half, color);
        }
    }
}

/// SPIKE: the heart rate as a line within the band of the ring of radius
/// `r`, `width` thick, from `a0` to `a1` of a turn: `height_at` (0 at the
/// band's inner edge, 1 at its outer) for each place, broken where it's
/// `None`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn line(
    painter: &egui::Painter,
    c: Pos2,
    r: f32,
    a0: f32,
    a1: f32,
    width: f32,
    lane: f32,
    ink: Color32,
    height_at: impl Fn(f32) -> Option<f32>,
) {
    let span = a1 - a0;
    if span <= 0.0005 {
        return;
    }
    let stroke = egui::Stroke::new((width * 0.09).clamp(1.5, 2.5), ink);
    let pad = stroke.width / 2.0 + (width * 0.1).max(1.5);
    let (r, width) = (r + lane / 2.0, width - lane);
    let n = ((span * TAU * r / 2.0).ceil() as usize).clamp(2, 720);
    let mut run: Vec<Pos2> = Vec::new();
    let mut flush = |run: &mut Vec<Pos2>| {
        if run.len() > 1 {
            painter.add(egui::Shape::line(std::mem::take(run), stroke));
        }
        run.clear();
    };
    for i in 0..=n {
        let turn = a0 + span * i as f32 / n as f32;
        match height_at(turn) {
            Some(h) => {
                let radius = r - width / 2.0 + pad + (width - 2.0 * pad) * h;
                let a = TAU * turn - TAU / 4.0;
                run.push(c + radius * Vec2::new(a.cos(), a.sin()));
            }
            None => flush(&mut run),
        }
    }
    flush(&mut run);
}

/// SPIKE: the heart rate as the band's own height: the ring of radius `r`
/// filled from its inner edge up to `height_at` of its `width`, in
/// `color_at`'s colour; its whole width in `plain` where no rate was heard.
#[allow(clippy::too_many_arguments)]
pub(crate) fn area(
    painter: &egui::Painter,
    c: Pos2,
    r: f32,
    a0: f32,
    a1: f32,
    width: f32,
    plain: Color32,
    color_at: impl Fn(f32) -> Option<Color32>,
    height_at: impl Fn(f32) -> Option<f32>,
) {
    let span = a1 - a0;
    if span <= 0.0005 {
        return;
    }
    let n = ((span * TAU * r / 2.0).ceil() as usize).clamp(2, 720);
    let feather = 1.0 / painter.ctx().pixels_per_point();
    let inner = r - width / 2.0;
    let mut mesh = egui::Mesh::default();
    for i in 0..=n {
        let turn = a0 + span * i as f32 / n as f32;
        let color = color_at(turn).unwrap_or(plain);
        // A fifth of the band at the least, so a low rate still shows.
        let top = inner + width * height_at(turn).map_or(1.0, |h| 0.2 + 0.8 * h);
        let radii = [top + feather, top, inner, inner - feather];
        let a = TAU * turn - TAU / 4.0;
        let dir = Vec2::new(a.cos(), a.sin());
        for (k, radius) in radii.into_iter().enumerate() {
            let shade = if k == 0 || k == 3 {
                Color32::TRANSPARENT
            } else {
                color
            };
            mesh.colored_vertex(c + radius * dir, shade);
        }
        if i > 0 {
            let at = (i as u32 - 1) * 4;
            for k in 0..3 {
                let (p, q) = (at + k, at + 4 + k);
                mesh.add_triangle(p, q, p + 1);
                mesh.add_triangle(p + 1, q, q + 1);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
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
            "The Test page shows your heart rate as a % of your maximum, coloured by zone. If a test sees a rate past these, you're asked whether to update \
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
    fn the_rings_colour_is_each_zones_at_its_middle_and_blends_between() {
        assert_eq!(ring_color(65.0), crate::ui::ACCENT);
        assert_eq!(ring_color(75.0), crate::ui::GREEN);
        assert_eq!(ring_color(85.0), crate::ui::AMBER);
        assert_eq!(ring_color(95.0), crate::ui::RED);
        assert_eq!(ring_color(130.0), crate::ui::RED);
        assert_eq!(ring_color(0.0), ring_color(45.0));
        assert_eq!(ring_color(f32::NAN), ring_color(45.0));
        // Between two zones' middles: between their colours, and never a
        // jump from one percent to the next.
        let mid = ring_color(80.0);
        assert_eq!(mid, crate::ui::GREEN.lerp_to_gamma(crate::ui::AMBER, 0.5));
        let mut last = ring_color(40.0);
        for p in 400..1000 {
            let c = ring_color(p as f32 / 10.0);
            let far = (0..3)
                .map(|i| (i32::from(c.to_array()[i]) - i32::from(last.to_array()[i])).abs())
                .max()
                .unwrap();
            assert!(far <= 3, "{p}: {last:?} to {c:?}");
            last = c;
        }
    }

    #[test]
    fn the_trail_gives_the_tests_average_lowest_and_highest() {
        let mut t = Trail::default();
        assert_eq!(t.stats(), None);
        assert!(t.series().is_empty());
        t.record(true, 1.0, Some(100));
        assert_eq!(
            t.stats(),
            Some(Stats {
                avg: 100,
                min: 100,
                max: 100
            })
        );
        t.record(true, 2.0, Some(131));
        t.record(true, 3.0, None);
        t.record(true, 4.0, Some(90));
        // (107 of 321 / 3.)
        assert_eq!(
            t.stats(),
            Some(Stats {
                avg: 107,
                min: 90,
                max: 131
            })
        );
        assert_eq!(t.series(), [(1.0, 100.0), (2.0, 131.0), (4.0, 90.0)]);
        // A new test: afresh.
        t.record(false, -3.0, None);
        assert_eq!(t.stats(), None);
    }

    #[test]
    fn the_trail_gives_the_heart_rate_at_a_time() {
        let mut t = Trail::default();
        assert_eq!(t.bpm_at(10.0), None);
        // The countdown keeps nothing.
        t.record(false, -2.0, Some(90));
        assert_eq!(t.bpm_at(-2.0), None);
        t.record(true, 10.0, Some(100));
        t.record(true, 10.1, Some(140)); // too soon after: left out
        t.record(true, 12.0, Some(120));
        t.record(true, 13.0, None);
        t.record(true, 40.0, Some(160));
        assert_eq!(t.bpm_at(10.0), Some(100.0));
        assert_eq!(t.bpm_at(11.0), Some(110.0));
        assert_eq!(t.bpm_at(12.0), Some(120.0));
        // Past a reading with none close after: the nearest, while close.
        assert_eq!(t.bpm_at(15.0), Some(120.0));
        assert_eq!(t.bpm_at(25.0), None);
        assert_eq!(t.bpm_at(37.0), Some(160.0));
        assert_eq!(t.bpm_at(43.0), Some(160.0));
        assert_eq!(t.bpm_at(50.0), None);
        assert_eq!(t.bpm_at(7.0), Some(100.0));
        // Its colour: 120 of 180 is 67%; none without a maximum.
        let heart = Heart {
            age: None,
            min: Some(60),
            max: Some(180),
        };
        assert_eq!(
            t.color_at(&heart, 12.0),
            Some(ring_color((120.0_f64 / 180.0 * 100.0) as f32))
        );
        assert_eq!(t.color_at(&Heart::default(), 12.0), None);
        assert_eq!(t.color_at(&heart, 25.0), None);
        // Another test (its time starts again): afresh.
        t.record(true, 0.5, Some(95));
        assert_eq!(t.bpm_at(12.0), None);
        assert_eq!(t.bpm_at(0.5), Some(95.0));
        // And a countdown clears it.
        t.record(false, -3.0, None);
        assert_eq!(t.bpm_at(0.5), None);
    }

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
