//! Every level of a test, in a pop-up: the **Levels** button beside
//! Settings' summary of the test ("21 levels, 8.5 to 18.5 km/h, 22 min")
//! and beside the Test page's test opens it ([`Dialog::Levels`]). A row a
//! level, in columns: the level, its speed, its shuttles, the seconds each
//! takes, and the time and the distance run by its end. The rows scroll
//! inside the pop-up, under headings that stay; for the police test the
//! standard for officers (5.4) is marked in its level's row and said under
//! the table, with where the levels past it come from. The back key, a tap
//! outside and Close shut it (`App::close_dialog`), and while it's open
//! nothing behind it moves (pull to sync and the menu wait for
//! `App::dialog` to be `None`).
//!
//! The columns are as wide as their widest cell, the room left shared out
//! between them ([`Table::lay_out`]); when they don't fit (a small phone,
//! large text) the headings go short ("Lvl", "Sh"), and only then the
//! cells go down to the small text.

use super::{App, Dialog, chip, dialog};
use crate::beeplog::js_number;
use crate::tables::{self, Prog};
use egui::{Align, Color32, FontId, Layout, Rect, RichText, Sense, TextStyle, UiBuilder, Vec2};

/// The button's words.
pub const BUTTON: &str = "Levels";
/// The button's height: a touch target.
const TALL: f32 = 40.0;
/// The headings, and the short ones for when those don't fit.
pub const HEADS: [&str; 6] = ["Level", "km/h", "Shuttles", "s each", "Time", "Metres"];
pub const SHORT_HEADS: [&str; 6] = ["Lvl", "km/h", "Sh", "s", "Time", "m"];
/// The least room between one column's text and the next's.
const GAP: f32 = 8.0;
/// Room either side inside the pop-up, and the most it's ever wide.
const PAD: i8 = 16;
const WIDEST: f32 = 440.0;
/// A row's height, as a part of its text's size.
const ROW: f32 = 1.6;
/// The marker of the police test's standard.
const STAR: &str = "★";

/// A level's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub level: u32,
    /// "8.5"
    pub speed: String,
    pub shuttles: u32,
    /// The seconds a shuttle takes: "8.47" (the police test's to its
    /// table's tenth, "6.9").
    pub each: String,
    /// The time by the end of the level: "1:08".
    pub time: String,
    /// The metres run by the end of the level.
    pub metres: u32,
    /// The level of the police test's standard for officers.
    pub standard: bool,
}

impl Row {
    /// Its cells, in the columns' order.
    pub fn cells(&self) -> [String; 6] {
        let level = if self.standard {
            format!("{STAR} {}", self.level)
        } else {
            self.level.to_string()
        };
        [
            level,
            self.speed.clone(),
            self.shuttles.to_string(),
            self.each.clone(),
            self.time.clone(),
            self.metres.to_string(),
        ]
    }
}

/// Every level of `p` on an `m` metre course (15 m for the police test,
/// whatever `m`), level 1 first.
pub fn rows(m: u32, p: Prog) -> Vec<Row> {
    let m = tables::course_for(m, p);
    let tab = tables::shuttles(m, p);
    let police = p.is_police();
    (1..)
        .zip(&tab)
        .map(|(l, &n)| {
            let each = tables::shuttle_time(m, l, p);
            Row {
                level: l,
                speed: tables::speed_text_for(tables::speed(l, p), p),
                shuttles: n,
                each: if police {
                    format!("{each:.1}")
                } else {
                    format!("{each:.2}")
                },
                time: super::duration(tables::level_start(m, l + 1, p)),
                metres: tables::total_shuttles(m, l, n, p) * m,
                standard: police && l == tables::POLICE_STANDARD.0,
            }
        })
        .collect()
}

/// The pop-up's title: the course and the first speeds, "20 m, 8.5, 9,
/// 9.5...", or "UK police test, 15 m".
pub fn title(m: u32, p: Prog) -> String {
    let m = tables::course_for(m, p);
    if p.is_police() {
        return format!("UK police test, {m} m");
    }
    let s: Vec<String> = (1..=3).map(|l| js_number(tables::speed(l, p))).collect();
    format!("{m} m, {}...", s.join(", "))
}

/// The test in a line: "21 levels, 8.5 to 18.5 km/h, 22 min" (or "21
/// levels at 10.0 km/h, 25 min", when the speed doesn't go up).
pub fn summary(m: u32, p: Prog) -> String {
    let last = tables::levels(p);
    let speed = |l| tables::speed_text_for(tables::speed(l, p), p);
    let (first, top) = (speed(1), speed(last));
    let mins = (tables::test_length(m, p) / 60.0).round();
    if first == top {
        format!("{last} levels at {first} km/h, {mins} min")
    } else {
        format!("{last} levels, {first} to {top} km/h, {mins} min")
    }
}

/// The police test's standard for officers, in a line: "5.4 (35 shuttles,
/// 525 m, 3:35) is the standard for officers."
pub fn police_standard() -> String {
    let p = Prog::POLICE;
    let m = tables::POLICE_COURSE;
    let (l, s) = tables::POLICE_STANDARD;
    let n = tables::total_shuttles(m, l, s, p);
    let at = tables::level_start(m, l, p) + f64::from(s) * tables::shuttle_time(m, l, p);
    format!(
        "{l}.{s} ({n} shuttles, {} m, {}) is the standard for officers.",
        n * m,
        super::duration(at)
    )
}

/// What's said under the police test's table.
pub fn police_note() -> String {
    format!(
        "{STAR} {} Levels 6 and up are the table as it's commonly published, not the College of \
         Policing's own figures.",
        police_standard()
    )
}

/// What's said under every other table.
pub const NOTE: &str = "Time and metres are by the end of each level.";

/// The Levels button: true when tapped.
pub(super) fn button(ui: &mut egui::Ui) -> bool {
    chip::button(ui, BUTTON, TALL).clicked()
}

/// `words` with the Levels button beside them on the right (under them
/// when there isn't room for both): true when it's tapped.
pub(super) fn line_with_button(ui: &mut egui::Ui, words: RichText) -> bool {
    let button_w = chip::width(ui, BUTTON, TALL);
    let gap = ui.spacing().item_spacing.x;
    let words_w = ui.available_width() - button_w - gap;
    if words_w < 120.0 {
        ui.add(egui::Label::new(words).wrap());
        return ui.horizontal(button).inner;
    }
    // The words' own height, so the row centres them on the button.
    let words_h = egui::WidgetText::from(words.clone())
        .into_galley(ui, Some(egui::TextWrapMode::Wrap), words_w, TextStyle::Body)
        .size()
        .y;
    ui.horizontal(|ui| {
        ui.set_min_height(TALL);
        ui.allocate_ui_with_layout(
            Vec2::new(words_w, words_h),
            Layout::top_down(Align::Min),
            |ui| ui.add(egui::Label::new(words).wrap()),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), button)
            .inner
    })
    .inner
}

/// How the table is laid out: each column's width (points), its
/// headings, and the font of its cells (the headings are Small).
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub widths: Vec<f32>,
    pub heads: [&'static str; 6],
    pub font: FontId,
}

impl Table {
    /// The columns for `rows` in `width` points, the first that fits of:
    /// the headings in full with the cells in `body`; the short headings;
    /// the short headings with the cells in `small`. Each column is as wide
    /// as its widest cell or heading, and what's left over is shared out
    /// equally. `None` when even the last doesn't fit (it then shares the
    /// width out as it comes).
    pub fn lay_out(
        measure: impl Fn(&str, &FontId) -> f32,
        rows: &[Row],
        width: f32,
        body: &FontId,
        small: &FontId,
    ) -> (Table, bool) {
        let cells: Vec<[String; 6]> = rows.iter().map(Row::cells).collect();
        let tries = [(HEADS, body), (SHORT_HEADS, body), (SHORT_HEADS, small)];
        for (heads, font) in tries {
            let need: Vec<f32> = (0..6)
                .map(|c| {
                    cells
                        .iter()
                        .map(|r| measure(&r[c], font))
                        .fold(measure(heads[c], small), f32::max)
                })
                .collect();
            let spare = width - need.iter().sum::<f32>() - GAP * 5.0;
            if spare >= 0.0 {
                let widths = need.iter().map(|n| n + spare / 6.0).collect();
                let table = Table {
                    widths,
                    heads,
                    font: font.clone(),
                };
                return (table, true);
            }
        }
        let table = Table {
            widths: vec![(width - GAP * 5.0) / 6.0; 6],
            heads: SHORT_HEADS,
            font: small.clone(),
        };
        (table, false)
    }
}

/// A line of the table: `cells` each at the right of its column, in
/// `font` and `color`, as labels (TalkBack reads them, the tests find
/// them), on `fill` when there's one.
fn line(
    ui: &mut egui::Ui,
    table: &Table,
    cells: &[String],
    font: &FontId,
    color: Color32,
    fill: Option<Color32>,
) {
    let width: f32 = table.widths.iter().sum::<f32>() + GAP * 5.0;
    let height = (font.size * ROW).max(24.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if let Some(fill) = fill {
        ui.painter()
            .rect_filled(rect.expand2(Vec2::new(6.0, 0.0)), 6.0, fill);
    }
    let mut x = rect.left();
    for (text, w) in cells.iter().zip(&table.widths) {
        let cell = Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(*w, height));
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(cell)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.add(
                    egui::Label::new(RichText::new(text).font(font.clone()).color(color))
                        .extend()
                        .selectable(false),
                );
            },
        );
        x += w + GAP;
    }
}

/// The pop-up, while it's open.
pub(super) fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::Levels { m, p }) = app.dialog else {
        return;
    };
    let rows = rows(m, p);
    let screen = ctx.content_rect();
    let bottom = dialog::bottom(ctx);
    let outer = (screen.width() - 24.0).min(WIDEST);
    let inner = outer - 2.0 * f32::from(PAD);
    let frame = dialog::frame(ctx).inner_margin(egui::Margin {
        left: PAD,
        right: PAD,
        top: 20,
        bottom: 12,
    });
    let mut close = false;
    let modal = dialog::modal(ctx, "levels").frame(frame).show(ctx, |ui| {
        ui.set_width(inner);
        ui.spacing_mut().item_spacing.y = 6.0;
        dialog::title(ui, &title(m, p));
        let body = TextStyle::Body.resolve(ui.style());
        let small = TextStyle::Small.resolve(ui.style());
        let measure = |text: &str, font: &FontId| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        };
        let (table, _) = Table::lay_out(measure, &rows, inner, &body, &small);
        let weak = ui.visuals().weak_text_color();
        let ink = ui.visuals().text_color();
        let stripe = ink.gamma_multiply(0.05);
        let mark = super::ACCENT.gamma_multiply(0.22);
        ui.add_space(2.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let heads: Vec<String> = table.heads.iter().map(|h| h.to_string()).collect();
        line(ui, &table, &heads, &small, weak, None);
        // What the rows may take: the screen above the navigation bar (or
        // the keyboard), less the room around the pop-up, what's above
        // the rows, and the note and Close under them.
        let note = if p.is_police() {
            police_note()
        } else {
            NOTE.to_string()
        };
        let note_h = ui
            .painter()
            .layout(note.clone(), small.clone(), Color32::PLACEHOLDER, inner)
            .size()
            .y;
        let above = ui.min_rect().height() + 20.0;
        let under = 8.0 + note_h + 10.0 + 40.0 + 12.0;
        let room = (screen.height() - bottom - 48.0 - above - under).max(120.0);
        egui::ScrollArea::vertical()
            .id_salt("levels_rows")
            .max_height(room)
            .min_scrolled_height(room)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, row) in rows.iter().enumerate() {
                    let fill = if row.standard {
                        Some(mark)
                    } else {
                        (i % 2 == 0).then_some(stripe)
                    };
                    line(ui, &table, &row.cells(), &table.font, ink, fill);
                }
            });
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(RichText::new(note).small().color(weak))
                .wrap()
                .selectable(false),
        );
        dialog::actions(ui, |ui| {
            close = dialog::button(ui, "Close", Some(super::ACCENT));
        });
    });
    if close || modal.should_close() {
        app.close_dialog();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_is_a_row() {
        let r = rows(20, Prog::STANDARD);
        assert_eq!(r.len(), 21);
        assert_eq!(
            r[0].cells(),
            ["1", "8.0", "7", "9.00", "1:03", "140"].map(String::from)
        );
        let last = r.last().unwrap();
        assert_eq!(last.cells()[..3], ["21", "18.5", "16"].map(String::from));
        assert_eq!(last.metres, 4940);
        assert_eq!(
            last.time,
            super::super::duration(tables::test_length(20, Prog::STANDARD))
        );
        // 8.5, 9.0, 9.5...: by the rule.
        let r = rows(20, Prog::Preset(4));
        assert_eq!(
            r[0].cells(),
            ["1", "8.5", "8", "8.47", "1:08", "160"].map(String::from)
        );
        assert_eq!(r[20].cells()[..3], ["21", "18.5", "16"].map(String::from));
        // The police test, on 15 m whatever was asked, its standard marked.
        let r = rows(20, Prog::POLICE);
        assert_eq!(r.len(), 13);
        assert_eq!(
            r[0].cells(),
            ["1", "7.8", "7", "6.9", "0:48", "105"].map(String::from)
        );
        assert_eq!(r[4].cells()[0], "★ 5");
        assert_eq!(r.iter().filter(|r| r.standard).count(), 1);
        assert_eq!(r[12].cells()[..2], ["13", "14.0"].map(String::from));
    }

    #[test]
    fn titles_and_summaries() {
        assert_eq!(title(20, Prog::Preset(4)), "20 m, 8.5, 9, 9.5...");
        assert_eq!(title(15, Prog::STANDARD), "15 m, 8, 9, 9.5...");
        assert_eq!(
            title(18, Prog::custom(8.5, 0.25).unwrap()),
            "18 m, 8.5, 8.75, 9..."
        );
        assert_eq!(title(20, Prog::POLICE), "UK police test, 15 m");
        assert_eq!(
            summary(20, Prog::Preset(4)),
            format!(
                "21 levels, 8.5 to 18.5 km/h, {} min",
                (tables::test_length(20, Prog::Preset(4)) / 60.0).round()
            )
        );
        assert_eq!(
            summary(20, Prog::POLICE),
            "13 levels, 7.8 to 14.0 km/h, 10 min"
        );
        assert!(
            summary(20, Prog::custom(10.0, 0.0).unwrap()).starts_with("21 levels at 10.0 km/h, ")
        );
        assert_eq!(
            police_standard(),
            "5.4 (35 shuttles, 525 m, 3:35) is the standard for officers."
        );
    }

    #[test]
    fn the_headings_go_short_before_the_text_goes_small() {
        let body = FontId::proportional(20.0);
        let small = FontId::proportional(15.0);
        // A character's width a half of the font's size.
        let measure = |t: &str, f: &FontId| t.chars().count() as f32 * f.size / 2.0;
        let rows = rows(20, Prog::STANDARD);
        let (t, fits) = Table::lay_out(measure, &rows, 400.0, &body, &small);
        assert!(fits);
        assert_eq!((t.heads, t.font.size), (HEADS, 20.0));
        let sum = |t: &Table| t.widths.iter().sum::<f32>() + GAP * 5.0;
        assert!((sum(&t) - 400.0).abs() < 0.01);
        let (t, fits) = Table::lay_out(measure, &rows, 260.0, &body, &small);
        assert!(fits);
        assert_eq!((t.heads, t.font.size), (SHORT_HEADS, 20.0));
        let (t, fits) = Table::lay_out(measure, &rows, 210.0, &body, &small);
        assert!(fits);
        assert_eq!((t.heads, t.font.size), (SHORT_HEADS, 15.0));
        assert!(sum(&t) <= 210.01);
        let (_, fits) = Table::lay_out(measure, &rows, 100.0, &body, &small);
        assert!(!fits);
    }
}
