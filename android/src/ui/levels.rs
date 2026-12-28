//! Every level of a test, in a pop-up: the **Levels** button beside
//! Settings' summary of the test ("21 levels, 8.5 to 18.5 km/h, 22 min")
//! and beside the Test page's test opens it ([`Dialog::Levels`]). A row a
//! level, in columns: the level, its speed, its shuttles, the seconds each
//! takes, the time by its end, how long it **Lasts** (the level's own
//! time, rounded on its own, so it can be a second off the difference
//! between its row's Time and the one before, which are each rounded to
//! the second), and the distance run by its end. The
//! rows scroll inside the pop-up, under headings that stay; for the police
//! test the standard for officers (5.4) is said under the table, with where
//! the levels past it come from.
//!
//! **Targets** (`crate::targets`): a level with targets on it (the police
//! roles' standards, with Settings' "Police role levels on the rings" on,
//! and the runner's own) has its row tinted in the accent. Each row has a
//! chevron at its right (down shut, up open), and a tap on a row opens it
//! under the row, an accordion (one open at a time; a tap on it again
//! shuts it): its targets, a line each ("5.4 Officer"), the
//! runner's own a tap away from the target editor ([`TargetEdit`]: its
//! level and shuttle with big − and +, its name typed, where that is in
//! the test, Done, Cancel and Delete), and **Add a target**. They go with
//! any test, at the same level and shuttle of its table, and are the
//! phone's alone (`Input::SetTargets`). The back
//! key, a tap outside and Close shut it (`App::close_dialog`), and while
//! it's open nothing behind it moves (pull to sync and the menu wait for
//! `App::dialog` to be `None`).
//!
//! With Speeds on Custom, Settings' button opens it to edit
//! ([`App::edit_levels`]; the Test page's stays read-only and says where
//! to): an open row has **Change level** too, which opens a small editor
//! for that level on top
//! ([`Editing`]: big − and + for its speed, 0.5 km/h a step, and its
//! shuttles, with the time they give), and **Done** puts it in the table
//! and saves it as a setting like any other (`Input::SetTest`: the watch
//! gets it with `beeptest-set`), every later row's Time and Metres
//! following; Cancel, the back key or a tap outside drop it. **Add a
//! level** under the last row opens the editor on a new level after it,
//! **Remove the last level** takes it off. The first edit makes custom
//! speeds a table ([`Table::of`]: the levels shown, so nothing else moves).
//! Custom speeds that pass 25 km/h, faster than a table can go, are the
//! exception: the rows past it are dimmed and can't be tapped, the note
//! says a change keeps only the levels before them ([`fast_note`]), and
//! Remove the last level is off until the first edit (Add a level and the
//! editor go by the levels a table keeps, [`tables::Table::of`]'s).
//!
//! The columns are as wide as their widest cell, the room left shared out
//! between them ([`Table::lay_out`]); when they don't fit (a small phone,
//! large text) the headings go short ("Lvl", "Sh"), and only then the
//! cells go down to the small text, the room between the columns to half,
//! the text a size smaller again (seven columns at 320 dp and the phone's
//! text at 1.5), and last of all as small as it takes, for tables that run
//! for hours at slow speeds.

use super::{App, Dialog, chip, dialog};
use crate::beeplog::js_number;
use crate::platform;
use crate::sync::Input;
use crate::tables::{self, Prog};
use crate::targets::{self, Source, Target};
use egui::{Align, Color32, FontId, Layout, Rect, RichText, Sense, TextStyle, UiBuilder, Vec2};

/// The button's words.
pub const BUTTON: &str = "Levels";
/// The button's height: a touch target.
const TALL: f32 = 40.0;
/// How many columns there are.
const COLS: usize = 7;
/// The headings, and the short ones for when those don't fit.
pub const HEADS: [&str; COLS] = [
    "Level", "kmh", "Shuttles", "s each", "Time", "Lasts", "Metres",
];
pub const SHORT_HEADS: [&str; COLS] = ["Lvl", "kmh", "Sh", "s", "Time", "Lasts", "m"];
/// The least room between one column's text and the next's, and when
/// there's little room.
const GAP: f32 = 8.0;
const TIGHT: f32 = 4.0;
/// The size the cells go down to, as a part of the small text's, and the
/// least they go down to after that, for a table that still doesn't fit.
const TINY: f32 = 12.0 / 14.0;
const SMALLEST: f32 = 0.5;
/// Room either side inside the pop-up, and the most it's ever wide.
const PAD: i8 = 16;
const WIDEST: f32 = 440.0;
/// The level editor's most width.
const EDITOR_WIDEST: f32 = 380.0;
/// A row's height, as a part of its text's size.
const ROW: f32 = 1.6;
/// The room the rows' chevron takes at their right, past the last column.
const CHEVRON: f32 = 22.0;
/// The level editor's speed stepper: from, to and the step, km/h.
pub const SPEED: (f64, f64, f64) = (tables::TABLE_SPEEDS.0, tables::TABLE_SPEEDS.1, 0.5);
/// What Add a level and Remove the last level say (the shorter words when
/// the longer don't fit: a small phone, large text).
pub const ADD: &str = "Add a level";
pub const REMOVE: &str = "Remove the last level";
pub const REMOVE_SHORT: &str = "Remove last level";
/// What's said under a table that can be edited.
pub const EDIT_NOTE: &str = "Tap a level for its targets, or to change it. Time and metres are \
                             by the end of each level.";
/// What's said under custom speeds or a table opened from the Test page.
pub const WHERE_NOTE: &str = "Tap a level for its targets. Time and metres are by the end of \
                              each level. To change a level: Settings, then Levels.";
/// What's said first under every other table.
pub const TAP_NOTE: &str = "Tap a level for its targets.";
/// An open level's button to add a target.
pub const ADD_TARGET: &str = "Add a target";
/// What a target of the runner's own says, at the right of its line.
pub const EDIT: &str = "Edit";
/// What an open level with no targets says.
pub const NO_TARGETS: &str = "No targets on this level.";
/// The target editor's name box's hint, and its name.
pub const NAME_HINT: &str = "Name, as the rings show it";
pub const NAME: &str = "Target name";

/// A level's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub level: u32,
    /// "8.5"
    pub speed: String,
    pub shuttles: u32,
    /// The seconds a shuttle takes: "8.47" (the police test's to its
    /// table's tenth, "6.8").
    pub each: String,
    /// The time by the end of the level: "1:08".
    pub time: String,
    /// How long the level takes: "1:08".
    pub lasts: String,
    /// The metres run by the end of the level.
    pub metres: u32,
    /// How many targets are on it (`crate::targets::count`; [`rows`]
    /// leaves it 0).
    pub targets: usize,
}

impl Row {
    /// Its cells, in the columns' order.
    pub fn cells(&self) -> [String; COLS] {
        [
            self.level.to_string(),
            self.speed.clone(),
            self.shuttles.to_string(),
            self.each.clone(),
            self.time.clone(),
            self.lasts.clone(),
            self.metres.to_string(),
        ]
    }
}

/// How long `level` of `p` lasts on an `m` metre course, seconds: from its
/// start to its end, run as a new level.
pub fn lasts(m: u32, level: u32, p: Prog) -> f64 {
    tables::level_end(m, level, p) - tables::level_start(m, level, p)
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
                time: super::duration(tables::level_end(m, l, p)),
                lasts: super::duration(lasts(m, l, p)),
                metres: tables::total_shuttles(m, l, n, p) * m,
                targets: 0,
            }
        })
        .collect()
}

/// The pop-up's title: the course and the first speeds, "20 m, 8.5, 9,
/// 9.5...", "UK police test, 15 m", or "20 m, custom table".
pub fn title(m: u32, p: Prog) -> String {
    let m = tables::course_for(m, p);
    if p.is_police() {
        return format!("UK police test, {m} m");
    }
    if p.is_table() {
        return format!("{m} m, custom table");
    }
    let s: Vec<String> = (1..=3).map(|l| js_number(tables::speed(l, p))).collect();
    format!("{m} m, {}...", s.join(", "))
}

/// A level being changed in the level editor: the level (one past the
/// last while it's being added) and what it's set to there, not yet in
/// the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Editing {
    pub level: u32,
    /// Its speed, hundredths of a km/h.
    pub cs: u32,
    pub shuttles: u32,
    /// A new level after the last (Add a level).
    pub adding: bool,
}

impl Editing {
    /// The editor on `level` of `p` on an `m` metre course, as it is;
    /// `None` for a level a table of it hasn't got ([`tables::Table::of`]:
    /// custom speeds past 25 km/h).
    pub fn level(m: u32, p: Prog, level: u32) -> Option<Editing> {
        let t = tables::Table::of(m, p);
        let v = t.speed(level);
        (v.is_finite() && t.shuttles(level) > 0).then(|| Editing {
            level,
            cs: (v * 100.0).round() as u32,
            shuttles: t.shuttles(level),
            adding: false,
        })
    }

    /// The editor on a new level after the last ([`tables::Table::next_level`]);
    /// `None` with 21 levels already.
    pub fn add(m: u32, p: Prog) -> Option<Editing> {
        let t = tables::Table::of(m, p);
        let (v, n) = t.next_level(m)?;
        Some(Editing {
            level: t.levels() + 1,
            cs: (v * 100.0).round() as u32,
            shuttles: n,
            adding: true,
        })
    }

    /// Its speed, km/h.
    pub fn speed(&self) -> f64 {
        f64::from(self.cs) / 100.0
    }

    /// The speed a step slower (`dir` -1) or faster (1), on the 0.5 km/h
    /// grid and within 3 to 25 km/h.
    pub fn step_speed(&mut self, dir: i32) {
        let v = super::test_settings::step(self.speed(), dir, SPEED);
        self.cs = (v * 100.0).round() as u32;
    }

    /// A shuttle fewer (`dir` -1) or more (1), within 1 to 99.
    pub fn step_shuttles(&mut self, dir: i32) {
        let (lo, hi) = tables::TABLE_SHUTTLES;
        self.shuttles = self.shuttles.saturating_add_signed(dir).clamp(lo, hi);
    }

    /// The table with this level in it (added, or in place of the one
    /// there).
    pub fn table(&self, m: u32, p: Prog) -> Option<tables::Table> {
        tables::Table::of(m, p).with_level(self.level, self.speed(), self.shuttles)
    }

    /// The progression Done saves: the table with this level in it; `None`
    /// when that's no change (a level left as it was isn't an edit, so
    /// custom speeds stay custom speeds).
    pub fn done(&self, m: u32, p: Prog) -> Option<Prog> {
        let t = self.table(m, p)?;
        (self.adding || t != tables::Table::of(m, p)).then_some(on_table(t, p))
    }

    /// What it gives on an `m` metre course with progression `p` (custom
    /// speeds or a table), in a line: "8 shuttles, 1:04".
    pub fn lasts_text(&self, m: u32, p: Prog) -> String {
        let m = tables::course_for(m, p);
        let each = f64::from(m) * 3.6 / self.speed();
        let mut at = 0.0;
        for _ in 0..self.shuttles {
            at += each;
        }
        let word = if self.shuttles == 1 {
            "shuttle"
        } else {
            "shuttles"
        };
        format!("{} {word}, {}", self.shuttles, super::duration(at))
    }

    /// Where that puts the level, in a line: "8.00 s a shuttle. Level 2
    /// ends at 2:11, 300 m in."
    pub fn ends_text(&self, m: u32, p: Prog) -> String {
        let m = tables::course_for(m, p);
        let each = f64::from(m) * 3.6 / self.speed();
        let Some(t) = self.table(m, p) else {
            return String::new();
        };
        let t = on_table(t, p);
        let end = tables::level_end(m, self.level, t);
        let metres = tables::total_shuttles(m, self.level, self.shuttles, t) * m;
        format!(
            "{each:.2} s a shuttle. Level {} ends at {}, {metres} m in.",
            self.level,
            super::duration(end)
        )
    }
}

/// Settings' Remove the last level: the table without it; `None` with one
/// level, and for custom speeds a table can't keep every level of (past
/// 25 km/h), where it would take off more than the last.
pub fn remove_last(m: u32, p: Prog) -> Option<Prog> {
    let t = tables::Table::of(m, p);
    if t.levels() < tables::levels(p) {
        return None;
    }
    t.without_last().map(|t| on_table(t, p))
}

/// The table `t` in place of the speeds of `p`, alternating levels as it
/// does.
fn on_table(t: tables::Table, p: Prog) -> Prog {
    Prog::Table(t).with_alt(p.alt())
}

/// What's said under the table with alternating levels: "After each new
/// level, back 2 for 50% of its shuttles. Time and metres count those too."
pub fn alt_note(alt: tables::Alt) -> String {
    format!(
        "After each new level, back {} for {}% of its shuttles. Time and metres count those too.",
        alt.back, alt.pct
    )
}

/// What's said under custom speeds that pass 25 km/h, with `kept` of
/// their `levels` levels the ones a table keeps: "Levels 18 to 21 are over
/// 25 km/h, faster than a table can go: a change here keeps levels 1 to
/// 17."
pub fn fast_note(kept: u32, levels: u32) -> String {
    let over = if levels == kept + 1 {
        format!("Level {levels} is")
    } else {
        format!("Levels {} to {levels} are", kept + 1)
    };
    let keeps = if kept == 1 {
        "level 1".to_string()
    } else {
        format!("levels 1 to {kept}")
    };
    format!("{over} over 25 kmh, faster than a table can go: a change here keeps {keeps}.")
}

/// The test in a line: "21 levels, 8.5 to 18.5 km/h, 22 min" (or "21
/// levels at 10.0 km/h, 25 min", when the speed doesn't go up).
pub fn summary(m: u32, p: Prog) -> String {
    let last = tables::levels(p);
    let speed = |l| tables::speed_text_for(tables::speed(l, p), p);
    let (first, top) = (speed(1), speed(last));
    let mins = (tables::test_length(m, p) / 60.0).round();
    let levels = if last == 1 {
        "1 level".to_string()
    } else {
        format!("{last} levels")
    };
    let own = if p.is_table() { "Your own table: " } else { "" };
    let alt = if p.alt().is_some() {
        " with the steps back"
    } else {
        ""
    };
    if first == top {
        format!("{own}{levels} at {first} kmh, {mins} min{alt}")
    } else {
        format!("{own}{levels}, {first} to {top} kmh, {mins} min{alt}")
    }
}

/// The police test's standard for officers, in a line, on `p`'s times:
/// "5.4 (35 shuttles, 525 m, 3:36) is the standard for officers." (3:35 on
/// the printed times).
pub fn police_standard(p: Prog) -> String {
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

/// What's said under the police test's table, on `p`'s times.
pub fn police_note(p: Prog) -> String {
    let times = if p.base() == Prog::POLICE_DOC {
        "Levels 1 to 5 are the College of Policing's printed times, the rest its recording's."
    } else {
        "The times are the College of Policing's own recording, to level 17."
    };
    format!("{TAP_NOTE} {} {times}", police_standard(p))
}

/// What's said under every other table.
pub const NOTE: &str = "Tap a level for its targets. Time and metres are by the end of each \
                        level.";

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
/// headings and their font, the font of its cells, and the room between
/// the columns.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub widths: Vec<f32>,
    pub heads: [&'static str; COLS],
    pub head_font: FontId,
    pub font: FontId,
    pub gap: f32,
}

impl Table {
    /// The columns for `rows` in `width` points, the first that fits of:
    /// the headings in full (in `small`) with the cells in `body`; the
    /// short headings; the short headings with the cells in `small`; that
    /// with half the room between the columns; and that with the headings
    /// and cells a size smaller than `small` ([`TINY`]); and last that
    /// smaller still, as small as it takes, down to half of `small`
    /// ([`SMALLEST`]). Each column is as wide as its widest cell or
    /// heading, and what's left over is shared out equally. False when even
    /// the last doesn't fit (it then shares the width out as it comes).
    pub fn lay_out(
        measure: impl Fn(&str, &FontId) -> f32,
        rows: &[Row],
        width: f32,
        body: &FontId,
        small: &FontId,
    ) -> (Table, bool) {
        let cells: Vec<[String; COLS]> = rows.iter().map(Row::cells).collect();
        let tiny = FontId::new(small.size * TINY, small.family.clone());
        let need = |heads: [&str; COLS], head_font: &FontId, font: &FontId| -> Vec<f32> {
            (0..COLS)
                .map(|c| {
                    cells
                        .iter()
                        .map(|r| measure(&r[c], font))
                        .fold(measure(heads[c], head_font), f32::max)
                })
                .collect()
        };
        let fit = |heads: [&'static str; COLS], head_font: &FontId, font: &FontId, gap: f32| {
            let need = need(heads, head_font, font);
            let spare = width - need.iter().sum::<f32>() - gap * (COLS - 1) as f32;
            (spare >= 0.0).then(|| Table {
                widths: need.iter().map(|n| n + spare / COLS as f32).collect(),
                heads,
                head_font: head_font.clone(),
                font: font.clone(),
                gap,
            })
        };
        let tries = [
            (HEADS, small, body, GAP),
            (SHORT_HEADS, small, body, GAP),
            (SHORT_HEADS, small, small, GAP),
            (SHORT_HEADS, small, small, TIGHT),
            (SHORT_HEADS, &tiny, &tiny, TIGHT),
        ];
        for (heads, head_font, font, gap) in tries {
            if let Some(table) = fit(heads, head_font, font, gap) {
                return (table, true);
            }
        }
        // As small as it takes: the size the text's width says, then a
        // little smaller at a time while it still doesn't (a font's widths
        // don't quite go as its size).
        let wide: f32 = need(SHORT_HEADS, &tiny, &tiny).iter().sum();
        let room = width - TIGHT * (COLS - 1) as f32;
        let mut size = tiny.size * (room / wide).min(1.0);
        while room > 0.0 && size >= small.size * SMALLEST {
            let font = FontId::new(size, small.family.clone());
            if let Some(table) = fit(SHORT_HEADS, &font, &font, TIGHT) {
                return (table, true);
            }
            size *= 0.97;
        }
        let table = Table {
            widths: vec![(width - TIGHT * (COLS - 1) as f32) / COLS as f32; COLS],
            heads: SHORT_HEADS,
            head_font: tiny.clone(),
            font: tiny,
            gap: TIGHT,
        };
        (table, false)
    }

    /// How wide the whole line is.
    fn width(&self) -> f32 {
        self.widths.iter().sum::<f32>() + self.gap * (COLS - 1) as f32
    }
}

/// A line of the table: `cells` each at the right of its column, in
/// `font` and `color`, as labels (TalkBack reads them, the tests find
/// them), on `fill` when there's one. With `tap`, the line is a button of that name (a level's
/// row), with a chevron at its right that points down while it's shut and
/// up while it's `open`: true when it's tapped.
#[allow(clippy::too_many_arguments)]
fn line(
    ui: &mut egui::Ui,
    table: &Table,
    cells: &[String],
    font: &FontId,
    color: Color32,
    fill: Option<Color32>,
    tap: Option<&str>,
    open: bool,
) -> bool {
    let height = (font.size * ROW).max(if tap.is_some() { 40.0 } else { 24.0 });
    let sense = if tap.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let wide = table.width() + if tap.is_some() { CHEVRON } else { 0.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(wide, height), sense);
    if let Some(name) = tap {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    }
    let back = rect.expand2(Vec2::new(6.0, 0.0));
    if let Some(fill) = fill {
        ui.painter().rect_filled(back, 6.0, fill);
    }
    if tap.is_some() && (response.hovered() || response.is_pointer_button_down_on()) {
        ui.painter()
            .rect_filled(back, 6.0, super::ACCENT.gamma_multiply(0.15));
    }
    if tap.is_some() {
        // The chevron: a "v" shut, a "^" open, in the middle of its room.
        let c = egui::pos2(rect.right() - CHEVRON / 2.0 + 2.0, rect.center().y);
        let (w, h) = (font.size * 0.32, font.size * 0.18);
        let dy = if open { -h } else { h };
        let stroke = egui::Stroke::new(1.6_f32, color.gamma_multiply(0.8));
        ui.painter().line(
            vec![
                egui::pos2(c.x - w, c.y - dy),
                egui::pos2(c.x, c.y + dy),
                egui::pos2(c.x + w, c.y - dy),
            ],
            stroke,
        );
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
        x += w + table.gap;
    }
    tap.is_some() && response.clicked()
}

/// The name of an open level's button to change it: "Change level 2".
pub fn change_name(level: u32) -> String {
    format!("Change level {level}")
}

/// The name of a level's row, a button that opens or shuts it: "Show
/// level 2", "Hide level 2".
pub fn row_name(level: u32, open: bool) -> String {
    if open {
        format!("Hide level {level}")
    } else {
        format!("Show level {level}")
    }
}

/// The name of one of the runner's own targets in an open level, a button
/// that opens the target editor on it: "Change target 5.4 My best".
pub fn target_name(score: &str, name: &str) -> String {
    format!("Change target {score} {name}")
}

/// A target being added or changed in the target editor: which of the
/// runner's own it is (`None` for a new one), and what it's set to there,
/// not yet saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetEdit {
    pub index: Option<usize>,
    pub level: u32,
    pub shuttle: u32,
    pub name: String,
}

impl TargetEdit {
    /// A new target on `level` of `p` on an `m` metre course: at its last
    /// shuttle, with no name yet.
    pub fn add(m: u32, p: Prog, level: u32) -> TargetEdit {
        TargetEdit {
            index: None,
            level,
            shuttle: shuttles_of(m, p, level),
            name: String::new(),
        }
    }

    /// The editor on the runner's own target `index` of `own`.
    pub fn change(own: &[Target], index: usize) -> Option<TargetEdit> {
        let t = own.get(index)?;
        Some(TargetEdit {
            index: Some(index),
            level: t.level,
            shuttle: t.shuttle,
            name: t.name.clone(),
        })
    }

    /// "5.4"
    pub fn score(&self) -> String {
        format!("{}.{}", self.level, self.shuttle)
    }

    /// A level down (`dir` -1) or up (1), within the test's levels, the
    /// shuttle brought into the new level's.
    pub fn step_level(&mut self, m: u32, p: Prog, dir: i32) {
        self.level = self
            .level
            .saturating_add_signed(dir)
            .clamp(1, tables::levels(p).max(1));
        self.shuttle = self.shuttle.clamp(1, shuttles_of(m, p, self.level));
    }

    /// A shuttle earlier (`dir` -1) or later (1), within the level's.
    pub fn step_shuttle(&mut self, m: u32, p: Prog, dir: i32) {
        self.shuttle = self
            .shuttle
            .saturating_add_signed(dir)
            .clamp(1, shuttles_of(m, p, self.level));
    }

    /// Where it is in the test, in a line: "35 shuttles, 525 m, 3:35 in."
    pub fn where_text(&self, m: u32, p: Prog) -> String {
        let m = tables::course_for(m, p);
        let (l, s) = (self.level, self.shuttle);
        let n = tables::total_shuttles(m, l, s, p);
        let at = tables::level_start(m, l, p) + f64::from(s) * tables::shuttle_time(m, l, p);
        let word = if n == 1 { "shuttle" } else { "shuttles" };
        format!("{n} {word}, {} m, {} in.", n * m, super::duration(at))
    }

    /// The runner's own targets with this one in them (added, or in place
    /// of the one it was), in order; `None` without a name.
    pub fn done(&self, own: &[Target]) -> Option<Vec<Target>> {
        let t = Target::new(self.level, self.shuttle, &self.name)?;
        let mut list = own.to_vec();
        match self.index.filter(|&i| i < list.len()) {
            Some(i) => list[i] = t,
            None => list.push(t),
        }
        Some(targets::sorted(list))
    }

    /// The runner's own targets without this one.
    pub fn deleted(&self, own: &[Target]) -> Vec<Target> {
        let mut list = own.to_vec();
        if let Some(i) = self.index.filter(|&i| i < list.len()) {
            list.remove(i);
        }
        list
    }
}

/// How many shuttles `level` of `p` has on an `m` metre course (1 for a
/// level past the test's).
fn shuttles_of(m: u32, p: Prog, level: u32) -> u32 {
    let tab = tables::shuttles(tables::course_for(m, p), p);
    level
        .checked_sub(1)
        .and_then(|i| tab.get(i as usize))
        .copied()
        .unwrap_or(1)
        .max(1)
}

/// What the pop-up asks for this frame.
enum Act {
    None,
    Close,
    Edit(Editing),
    Remove,
    Open(Option<u32>),
    Target(TargetEdit),
}

/// The pop-up, while it's open: the table, and the level editor or the
/// target editor on top of it while a level or a target is being changed.
pub(super) fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::Levels {
        m,
        p,
        editable,
        open,
        editing,
        target,
    }) = app.dialog.clone()
    else {
        return;
    };
    let (roles, own) = (app.view.settings.roles, app.view.settings.targets.clone());
    let mut rows = rows(m, p);
    for r in &mut rows {
        r.targets = targets::count(r.level, roles, &own);
    }
    // The levels a table keeps of them (fewer for custom speeds past 25
    // km/h): only those can be changed.
    let n = tables::levels(p);
    let kept = tables::Table::of(m, p).levels();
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
    let mut act = Act::None;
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
        let (table, _) = Table::lay_out(measure, &rows, inner - CHEVRON, &body, &small);
        let weak = ui.visuals().weak_text_color();
        let ink = ui.visuals().text_color();
        let stripe = ink.gamma_multiply(0.05);
        let shown = super::ACCENT.gamma_multiply(0.3);
        // A level with targets: its row in the accent, paler.
        let marked = super::ACCENT.gamma_multiply(0.14);
        ui.add_space(2.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let heads: Vec<String> = table.heads.iter().map(|h| h.to_string()).collect();
        line(
            ui,
            &table,
            &heads,
            &table.head_font,
            weak,
            None,
            None,
            false,
        );
        // What the rows may take: the screen above the navigation bar (or
        // the keyboard), less the room around the pop-up, what's above
        // the rows, and the note and Close under them.
        let note = if p.is_police() {
            police_note(p)
        } else if editable && kept < n {
            format!("{EDIT_NOTE} {}", fast_note(kept, n))
        } else if editable {
            EDIT_NOTE.to_string()
        } else if p.is_own() {
            WHERE_NOTE.to_string()
        } else {
            NOTE.to_string()
        };
        let note = match p.alt() {
            Some(alt) => format!("{note} {}", alt_note(alt)),
            None => note,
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
                    let is_open = open == Some(row.level);
                    let fill = if is_open {
                        Some(shown)
                    } else if row.targets > 0 {
                        Some(marked)
                    } else {
                        (i % 2 == 0).then_some(stripe)
                    };
                    let can = editable && row.level <= kept;
                    let color = if editable && !can { weak } else { ink };
                    if line(
                        ui,
                        &table,
                        &row.cells(),
                        &table.font,
                        color,
                        fill,
                        Some(&row_name(row.level, is_open)),
                        is_open,
                    ) {
                        act = Act::Open((!is_open).then_some(row.level));
                    }
                    if is_open {
                        let a = open_level(
                            ui,
                            m,
                            p,
                            row.level,
                            can,
                            roles,
                            &own,
                            table.width() + CHEVRON,
                        );
                        if !matches!(a, Act::None) {
                            act = a;
                        }
                    }
                }
                if editable {
                    ui.add_space(10.0);
                    let remove = if chip::width(ui, REMOVE, TALL) <= inner {
                        REMOVE
                    } else {
                        REMOVE_SHORT
                    };
                    let add = |ui: &mut egui::Ui| {
                        ui.add_enabled_ui(kept < tables::TABLE_LEVELS, |ui| {
                            chip::button(ui, ADD, TALL).clicked()
                        })
                        .inner
                    };
                    let take = |ui: &mut egui::Ui| {
                        ui.add_enabled_ui(remove_last(m, p).is_some(), |ui| {
                            chip::button(ui, remove, TALL).clicked()
                        })
                        .inner
                    };
                    // Side by side when they fit, else one under the other.
                    let gap = 8.0;
                    let both = chip::width(ui, ADD, TALL) + gap + chip::width(ui, remove, TALL);
                    ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                    let (added, removed) = if both <= inner {
                        ui.horizontal(|ui| (add(ui), take(ui))).inner
                    } else {
                        (ui.horizontal(add).inner, ui.horizontal(take).inner)
                    };
                    if let Some(e) = Editing::add(m, p).filter(|_| added) {
                        act = Act::Edit(e);
                    }
                    if removed {
                        act = Act::Remove;
                    }
                    ui.add_space(4.0);
                }
            });
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(RichText::new(note).small().color(weak))
                .wrap()
                .selectable(false),
        );
        dialog::actions(ui, |ui| {
            if dialog::button(ui, "Close", Some(super::ACCENT)) {
                act = Act::Close;
            }
        });
    });
    if editing.is_none() && target.is_none() && modal.should_close() {
        act = Act::Close;
    }
    if let Some(e) = editing {
        editor(app, ctx, m, p, e);
        return;
    }
    if let Some(t) = target {
        target_editor(app, ctx, m, p, t, &own);
        return;
    }
    match act {
        Act::None => {}
        Act::Close => app.close_dialog(),
        Act::Edit(e) => set_editing(app, Some(e)),
        Act::Remove => {
            if let Some(p) = remove_last(m, p) {
                save(app, p);
            }
        }
        Act::Open(level) => {
            if let Some(Dialog::Levels { open, .. }) = &mut app.dialog {
                *open = level;
            }
        }
        Act::Target(t) => set_target(app, Some(t)),
    }
}

/// An open level, under its row, `width` wide: its targets, a line each
/// (the police roles' with `roles` on, and the runner's own `own`, each a
/// button that opens the target editor on it), then Add a target, and
/// Change level when it `can` be changed.
#[allow(clippy::too_many_arguments)]
fn open_level(
    ui: &mut egui::Ui,
    m: u32,
    p: Prog,
    level: u32,
    can: bool,
    roles: bool,
    own: &[Target],
    width: f32,
) -> Act {
    let mut act = Act::None;
    let items = targets::on_level(level, roles, own);
    let back = super::ACCENT.gamma_multiply(0.08);
    let weak = ui.visuals().weak_text_color();
    let strong = ui.visuals().strong_text_color();
    let small = TextStyle::Small.resolve(ui.style());
    let body = TextStyle::Body.resolve(ui.style());
    let response = egui::Frame::new()
        .fill(back)
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .outer_margin(egui::Margin {
            left: -6,
            right: -6,
            top: 2,
            bottom: 4,
        })
        .show(ui, |ui| {
            ui.set_width(width - 4.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            if items.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(NO_TARGETS).font(small.clone()).color(weak))
                        .selectable(false),
                );
            }
            // The police roles' that share a point in one line, as the
            // rings have them; the runner's own a line each.
            let mut lines: Vec<(u32, String, Option<usize>)> = Vec::new();
            for item in &items {
                match (item.source, lines.last_mut()) {
                    (Source::Police, Some((s, names, None))) if *s == item.shuttle => {
                        names.push_str(", ");
                        names.push_str(&item.name);
                    }
                    (Source::Police, _) => lines.push((item.shuttle, item.name.clone(), None)),
                    (Source::Own(i), _) => lines.push((item.shuttle, item.name.clone(), Some(i))),
                }
            }
            let score_w = ui
                .painter()
                .layout_no_wrap("10.10".into(), body.clone(), Color32::PLACEHOLDER)
                .size()
                .x;
            let edit_w = ui
                .painter()
                .layout_no_wrap(EDIT.into(), small.clone(), Color32::PLACEHOLDER)
                .size()
                .x;
            for (shuttle, names, own_i) in lines {
                let score = format!("{level}.{shuttle}");
                let x = ui.min_rect().left();
                let right = ui.min_rect().left() + ui.available_width();
                let room =
                    right - (x + score_w + 8.0) - if own_i.is_some() { edit_w + 8.0 } else { 0.0 };
                let color = if own_i.is_some() {
                    strong
                } else {
                    ui.visuals().text_color()
                };
                let galley =
                    ui.painter()
                        .layout(names.clone(), body.clone(), color, room.max(40.0));
                let height = (galley.size().y + 8.0).max(if own_i.is_some() { 40.0 } else { 28.0 });
                let sense = if own_i.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (rect, r) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), height), sense);
                if let Some(i) = own_i {
                    let name = target_name(&score, &names);
                    r.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &name)
                    });
                    if r.hovered() || r.is_pointer_button_down_on() {
                        ui.painter().rect_filled(
                            rect.expand2(Vec2::new(4.0, 0.0)),
                            6.0,
                            super::ACCENT.gamma_multiply(0.15),
                        );
                    }
                    ui.painter().text(
                        egui::pos2(rect.right() - 2.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        EDIT,
                        small.clone(),
                        super::ACCENT,
                    );
                    if r.clicked()
                        && let Some(t) = TargetEdit::change(own, i)
                    {
                        act = Act::Target(t);
                    }
                } else {
                    // TalkBack, and the tests, read it as one.
                    r.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            true,
                            format!("{score} {names}"),
                        )
                    });
                }
                let y = if height > 40.0 {
                    rect.top() + 4.0
                } else {
                    rect.center().y - galley.size().y / 2.0
                };
                ui.painter().text(
                    egui::pos2(x, y),
                    egui::Align2::LEFT_TOP,
                    &score,
                    body.clone(),
                    strong,
                );
                ui.painter()
                    .galley(egui::pos2(x + score_w + 8.0, y), galley, color);
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            ui.horizontal_wrapped(|ui| {
                if chip::button(ui, ADD_TARGET, TALL).clicked() {
                    act = Act::Target(TargetEdit::add(m, p, level));
                }
                if can
                    && chip::button(ui, &change_name(level), TALL).clicked()
                    && let Some(e) = Editing::level(m, p, level)
                {
                    act = Act::Edit(e);
                }
            });
        })
        .response;
    // Brought into sight as it opens.
    let id = egui::Id::new("levels_open_shown");
    let was = ui.ctx().data(|d| d.get_temp::<u32>(id));
    if was != Some(level) {
        ui.scroll_to_rect(response.rect, None);
        ui.ctx().data_mut(|d| d.insert_temp(id, level));
    }
    act
}

/// Opens (or with `None` shuts) the target editor.
fn set_target(app: &mut App, t: Option<TargetEdit>) {
    if let Some(Dialog::Levels { target, .. }) = &mut app.dialog {
        *target = t;
    }
}

/// Saves the runner's own targets `list`, and shows the level of `at` open
/// (or none with `None`).
fn save_targets(app: &mut App, list: Vec<Target>, at: Option<u32>) {
    platform::dispatch(Input::SetTargets(list));
    if let Some(Dialog::Levels { open, target, .. }) = &mut app.dialog {
        (*open, *target) = (at, None);
    }
}

/// The target editor, on top of the levels: its level and shuttle, each
/// with a big − and +, its name typed, where that is in the test, and
/// Done, Cancel and (for one of the runner's own) Delete.
fn target_editor(
    app: &mut App,
    ctx: &egui::Context,
    m: u32,
    p: Prog,
    mut t: TargetEdit,
    own: &[Target],
) {
    let screen = ctx.content_rect();
    let inner = (screen.width() - 40.0).min(EDITOR_WIDEST) - 2.0 * f32::from(PAD) - 8.0;
    let frame = dialog::frame(ctx).inner_margin(egui::Margin {
        left: PAD + 4,
        right: PAD + 4,
        top: 20,
        bottom: 12,
    });
    let (mut done, mut cancel, mut delete) = (false, false, false);
    let before = t.clone();
    let modal = dialog::modal(ctx, "target_edit")
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(inner);
            ui.spacing_mut().item_spacing.y = 6.0;
            let title = if t.index.is_some() {
                "Change target"
            } else {
                "New target"
            };
            dialog::title(ui, title);
            ui.add_space(4.0);
            ui.label(RichText::new("Name").weak());
            let id = egui::Id::new("target_name");
            let mut name = t.name.clone();
            let out = egui::TextEdit::singleline(&mut name)
                .id(id)
                .desired_width(f32::INFINITY)
                .char_limit(targets::NAME_MAX)
                .hint_text(NAME_HINT)
                .margin(egui::Margin::symmetric(8, 10))
                .font(TextStyle::Body)
                .show(ui);
            let response = out.response;
            let stroke = if response.has_focus() {
                egui::Stroke::new(1.5_f32, super::ACCENT)
            } else {
                egui::Stroke::new(1.0_f32, ui.visuals().weak_text_color().gamma_multiply(0.6))
            };
            ui.painter().rect_stroke(
                response.rect,
                ui.visuals().widgets.inactive.corner_radius,
                stroke,
                egui::StrokeKind::Inside,
            );
            response.widget_info(|| egui::WidgetInfo {
                label: Some(NAME.to_owned()),
                ..egui::WidgetInfo::text_edit(ui.is_enabled(), &name, &name, NAME_HINT)
            });
            if name != t.name {
                t.name = name;
            }
            ui.add_space(4.0);
            let dir = big_stepper(
                ui,
                "Level",
                &t.level.to_string(),
                ("Lower level", t.level > 1),
                ("Higher level", t.level < tables::levels(p)),
            );
            if dir != 0 {
                t.step_level(m, p, dir);
            }
            let of = shuttles_of(m, p, t.level);
            let dir = big_stepper(
                ui,
                "Shuttle",
                &format!("{} of {of}", t.shuttle),
                ("Earlier shuttle", t.shuttle > 1),
                ("Later shuttle", t.shuttle < of),
            );
            if dir != 0 {
                t.step_shuttle(m, p, dir);
            }
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(t.score())
                        .font(dialog::medium(18.0))
                        .color(ui.visuals().strong_text_color()),
                )
                .wrap()
                .selectable(false),
            );
            dialog::text(ui, &t.where_text(m, p));
            let named = !targets::clean_name(&t.name).is_empty();
            dialog::actions(ui, |ui| {
                done = ui
                    .add_enabled_ui(named, |ui| dialog::button(ui, "Done", Some(super::ACCENT)))
                    .inner;
                cancel = dialog::button(ui, "Cancel", None);
                if t.index.is_some() {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        delete = dialog::button(ui, "Delete", Some(super::RED));
                    });
                }
            });
        });
    if done && let Some(list) = t.done(own) {
        save_targets(app, list, Some(t.level));
    } else if delete {
        save_targets(app, t.deleted(own), Some(t.level));
    } else if cancel || modal.should_close() {
        set_target(app, None);
    } else if t != before {
        set_target(app, Some(t));
    }
}

/// Opens (or with `None` shuts) the level editor.
fn set_editing(app: &mut App, e: Option<Editing>) {
    if let Some(Dialog::Levels { editing, .. }) = &mut app.dialog {
        *editing = e;
    }
}

/// Saves `p` as the test's speeds (the watch gets it as any other change
/// of setting), and the pop-up shows it.
fn save(app: &mut App, new: Prog) {
    platform::dispatch(Input::SetTest {
        m: None,
        p: Some(new),
        gps: None,
        beep: None,
    });
    if let Some(Dialog::Levels { p, editing, .. }) = &mut app.dialog {
        *p = new;
        *editing = None;
    }
}

/// The level editor, on top of the table: the level's speed and shuttles,
/// each with a big − and +, the time they give, and Cancel and Done.
fn editor(app: &mut App, ctx: &egui::Context, m: u32, p: Prog, mut e: Editing) {
    let screen = ctx.content_rect();
    let inner = (screen.width() - 40.0).min(EDITOR_WIDEST) - 2.0 * f32::from(PAD) - 8.0;
    let frame = dialog::frame(ctx).inner_margin(egui::Margin {
        left: PAD + 4,
        right: PAD + 4,
        top: 20,
        bottom: 12,
    });
    let (mut done, mut cancel) = (false, false);
    let before = e;
    let modal = dialog::modal(ctx, "level_edit")
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(inner);
            ui.spacing_mut().item_spacing.y = 6.0;
            let title = if e.adding {
                format!("New level {}", e.level)
            } else {
                format!("Level {}", e.level)
            };
            dialog::title(ui, &title);
            ui.add_space(4.0);
            let (lo, hi, _) = SPEED;
            let v = e.speed();
            let dir = big_stepper(
                ui,
                "Speed",
                &format!("{} kmh", tables::speed_text(v)),
                ("Slower", v > lo),
                ("Faster", v < hi),
            );
            if dir != 0 {
                e.step_speed(dir);
            }
            let (lo, hi) = tables::TABLE_SHUTTLES;
            let dir = big_stepper(
                ui,
                "Shuttles",
                &e.shuttles.to_string(),
                ("Fewer shuttles", e.shuttles > lo),
                ("More shuttles", e.shuttles < hi),
            );
            if dir != 0 {
                e.step_shuttles(dir);
            }
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(e.lasts_text(m, p))
                        .font(dialog::medium(18.0))
                        .color(ui.visuals().strong_text_color()),
                )
                .wrap()
                .selectable(false),
            );
            dialog::text(ui, &e.ends_text(m, p));
            dialog::actions(ui, |ui| {
                done = dialog::button(ui, "Done", Some(super::ACCENT));
                cancel = dialog::button(ui, "Cancel", None);
            });
        });
    if done {
        match e.done(m, p) {
            Some(new) => save(app, new),
            None => set_editing(app, None),
        }
    } else if cancel || modal.should_close() {
        set_editing(app, None);
    } else if e != before {
        set_editing(app, Some(e));
    }
}

/// A stepper of the level editor, a thumb's size: `label` over a row of a
/// big "−", the value, and a big "+" (each button named for TalkBack and
/// the tests, and on only while it can go that way). -1, 0 or 1.
pub(super) fn big_stepper(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    (less, can_less): (&str, bool),
    (more, can_more): (&str, bool),
) -> i32 {
    const SIZE: f32 = 52.0;
    ui.label(RichText::new(label).weak());
    let mut dir = 0;
    ui.horizontal(|ui| {
        ui.set_min_height(SIZE);
        ui.spacing_mut().item_spacing.x = 0.0;
        if super::test_settings::round_button(ui, "−", less, can_less, SIZE) {
            dir = -1;
        }
        let value_w = (ui.available_width() - SIZE).max(0.0);
        // As big as fits between the buttons ("25.0 km/h" on a small
        // phone with large text).
        let mut font = dialog::medium(22.0);
        let wide = ui
            .painter()
            .layout_no_wrap(value.to_owned(), font.clone(), Color32::PLACEHOLDER)
            .size()
            .x;
        if wide > value_w - 8.0 && wide > 0.0 {
            font.size *= ((value_w - 8.0) / wide).max(0.5);
        }
        ui.allocate_ui_with_layout(
            Vec2::new(value_w, SIZE),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                ui.label(
                    RichText::new(value)
                        .font(font)
                        .color(ui.visuals().strong_text_color()),
                )
            },
        );
        if super::test_settings::round_button(ui, "+", more, can_more, SIZE) {
            dir = 1;
        }
    });
    dir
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
            ["1", "8.0", "7", "9.00", "1:03", "1:03", "140"].map(String::from)
        );
        // Lasts: the level's own time, rounded on its own, so it can be a
        // second off the difference of two rows' Times (each rounded too):
        // level 4 lasts 64.8 s, from 3:07.6 to 4:12.4.
        assert_eq!(r[1].cells()[4..6], ["2:07", "1:04"].map(String::from));
        assert_eq!(r[2].time, "3:08");
        assert_eq!((r[3].time.as_str(), r[3].lasts.as_str()), ("4:12", "1:05"));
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
            ["1", "8.5", "8", "8.47", "1:08", "1:08", "160"].map(String::from)
        );
        assert_eq!(r[20].cells()[..3], ["21", "18.5", "16"].map(String::from));
        // The police test, on 15 m whatever was asked.
        let r = rows(20, Prog::POLICE);
        assert_eq!(r.len(), 17);
        assert_eq!(
            r[0].cells(),
            ["1", "7.9", "7", "6.8", "0:48", "0:48", "105"].map(String::from)
        );
        assert_eq!(r[4].cells()[0], "5");
        assert!(r.iter().all(|r| r.targets == 0));
        assert_eq!(r[16].cells()[..2], ["17", "15.8"].map(String::from));
        // Every level's Lasts is its own time, and they add up to the test.
        for p in [Prog::STANDARD, Prog::POLICE, Prog::Preset(4)] {
            let mut sum = 0.0;
            for l in 1..=tables::levels(p) {
                let d = lasts(20, l, p);
                let m = tables::course_for(20, p);
                let n = tables::shuttles(m, p)[l as usize - 1];
                assert!((d - f64::from(n) * tables::shuttle_time(m, l, p)).abs() < 1e-9);
                sum += d;
            }
            assert!((sum - tables::test_length(20, p)).abs() < 1e-6, "{p}");
        }
    }

    fn table(s: &str) -> Prog {
        Prog::parse_text(s).unwrap()
    }

    /// A custom table's rows: its own speeds and shuttles on any course,
    /// its own number of levels.
    #[test]
    fn a_tables_rows_are_its_levels() {
        let p = table("t8.5x7;9x8;9.5x8");
        let r = rows(20, p);
        assert_eq!(r.len(), 3);
        assert_eq!(
            r[0].cells(),
            ["1", "8.5", "7", "8.47", "0:59", "0:59", "140"].map(String::from)
        );
        assert_eq!(
            r[1].cells(),
            ["2", "9.0", "8", "8.00", "2:03", "1:04", "300"].map(String::from)
        );
        assert_eq!(r[2].cells()[..3], ["3", "9.5", "8"].map(String::from));
        // 15 m: the same shuttles, shorter ones.
        let r = rows(15, p);
        assert_eq!(r[0].cells()[2..4], ["7", "6.35"].map(String::from));
        assert_eq!(r[2].metres, 23 * 15);
        assert_eq!(title(20, p), "20 m, custom table");
        assert_eq!(
            summary(20, p),
            "Your own table: 3 levels, 8.5 to 9.5 kmh, 3 min"
        );
        assert_eq!(
            summary(20, table("t10x10")),
            "Your own table: 1 level at 10.0 kmh, 1 min"
        );
    }

    /// The level editor: a level's speed and shuttles, what they give, and
    /// what Done saves.
    #[test]
    fn the_level_editor_changes_one_level_and_the_rest_follow() {
        let custom = Prog::custom(8.5, 0.5).unwrap();
        let mut e = Editing::level(20, custom, 2).unwrap();
        assert_eq!((e.level, e.cs, e.shuttles, e.adding), (2, 900, 8, false));
        assert_eq!(e.lasts_text(20, custom), "8 shuttles, 1:04");
        // Left as it was, Done is no edit: the speeds stay custom ones.
        assert_eq!(e.done(20, custom), None);
        // 4 more shuttles: 32 s more, so every later level 32 s later.
        for _ in 0..4 {
            e.step_shuttles(1);
        }
        assert_eq!(e.lasts_text(20, custom), "12 shuttles, 1:36");
        assert_eq!(
            e.ends_text(20, custom),
            "8.00 s a shuttle. Level 2 ends at 2:44, 400 m in."
        );
        let p = e.done(20, custom).unwrap();
        assert!(p.is_table());
        let (was, now) = (rows(20, custom), rows(20, p));
        assert_eq!(now.len(), 21);
        assert_eq!(now[0], was[0], "level 1 as it was");
        assert_eq!(now[1].shuttles, 12);
        assert_eq!(now[1].lasts, "1:36");
        assert_eq!(
            tables::level_start(20, 2, p),
            tables::level_start(20, 2, custom)
        );
        for l in 3..=22 {
            let moved = tables::level_start(20, l, p) - tables::level_start(20, l, custom);
            assert!((moved - 32.0).abs() < 1e-9, "level {l}: {moved}");
        }
        for l in 2..=21 {
            if l > 2 {
                assert_eq!(now[l - 1].lasts, was[l - 1].lasts, "level {l}");
            }
            assert_eq!(now[l - 1].metres, was[l - 1].metres + 80, "level {l}");
        }
        // Speed: 0.5 km/h a step, from 3 to 25; shuttles 1 to 99.
        let mut e = Editing::level(20, p, 1).unwrap();
        e.step_speed(1);
        assert_eq!(e.cs, 900);
        e.cs = 2475;
        e.step_speed(1);
        assert_eq!(e.cs, 2500);
        e.step_speed(1);
        assert_eq!(e.cs, 2500);
        e.cs = 310;
        e.step_speed(-1);
        assert_eq!(e.cs, 300);
        e.step_speed(-1);
        assert_eq!(e.cs, 300);
        e.shuttles = 1;
        e.step_shuttles(-1);
        assert_eq!(e.shuttles, 1);
        e.shuttles = 99;
        e.step_shuttles(1);
        assert_eq!(e.shuttles, 99);
        // Add a level: after the last, from it; Done adds it.
        let t = table("t8.5x7;9x8;9.5x8");
        let add = Editing::add(20, t).unwrap();
        assert_eq!((add.level, add.cs, add.adding), (4, 1000, true));
        assert_eq!(add.shuttles, tables::minute_rule(20, 10.0));
        assert_eq!(add.done(20, t).unwrap().text(), "t8.5x7;9x8;9.5x8;10x9");
        // Remove the last level, down to one.
        assert_eq!(remove_last(20, t).unwrap().text(), "t8.5x7;9x8");
        assert_eq!(remove_last(20, table("t8.5x7")), None);
        // 21 levels: no more.
        assert_eq!(Editing::add(20, p), None);
    }

    /// Custom speeds past 25 km/h: a table keeps the levels before (14 +2
    /// on 20 m: 14 to 24 km/h, 6 of 21), so the editor has only those, and
    /// Remove the last level, which would take off 16 at once, is off.
    #[test]
    fn custom_speeds_past_25_kmh_edit_only_the_levels_a_table_keeps() {
        let fast = Prog::custom(14.0, 2.0).unwrap();
        assert_eq!(tables::levels(fast), 21);
        assert_eq!(tables::Table::of(20, fast).levels(), 6);
        let e = Editing::level(20, fast, 6).unwrap();
        assert_eq!((e.cs, e.shuttles), (2400, 21));
        assert_eq!(Editing::level(20, fast, 7), None);
        assert_eq!(Editing::level(20, fast, 9), None);
        assert_eq!(Editing::level(20, fast, 0), None);
        assert_eq!(remove_last(20, fast), None);
        // Add a level goes on from the levels kept.
        let add = Editing::add(20, fast).unwrap();
        assert_eq!((add.level, add.cs), (7, 2500));
        // 8.5 +1: levels 18 to 21 are past 25 km/h.
        let steep = Prog::custom(8.5, 1.0).unwrap();
        assert_eq!(tables::Table::of(20, steep).levels(), 17);
        assert_eq!(remove_last(20, steep), None);
        assert_eq!(
            fast_note(17, 21),
            "Levels 18 to 21 are over 25 kmh, faster than a table can go: a change here keeps \
             levels 1 to 17."
        );
        assert_eq!(
            fast_note(20, 21),
            "Level 21 is over 25 kmh, faster than a table can go: a change here keeps levels 1 \
             to 20."
        );
        // Speeds that stay under: every level, and Remove as before.
        let custom = Prog::custom(8.5, 0.5).unwrap();
        assert!(Editing::level(20, custom, 21).is_some());
        assert_eq!(remove_last(20, custom).map(tables::levels), Some(20));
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
                "21 levels, 8.5 to 18.5 kmh, {} min",
                (tables::test_length(20, Prog::Preset(4)) / 60.0).round()
            )
        );
        assert_eq!(
            summary(20, Prog::POLICE),
            "17 levels, 7.9 to 15.8 kmh, 14 min"
        );
        assert!(
            summary(20, Prog::custom(10.0, 0.0).unwrap()).starts_with("21 levels at 10.0 kmh, ")
        );
        assert_eq!(
            police_standard(Prog::POLICE),
            "5.4 (35 shuttles, 525 m, 3:36) is the standard for officers."
        );
        assert_eq!(
            police_standard(Prog::POLICE_DOC),
            "5.4 (35 shuttles, 525 m, 3:35) is the standard for officers."
        );
        assert_eq!(
            summary(20, Prog::POLICE_DOC),
            "17 levels, 7.8 to 15.8 kmh, 14 min"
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
        let sum = |t: &Table| t.width();
        assert!((sum(&t) - 400.0).abs() < 0.01);
        assert_eq!((t.gap, t.head_font.size), (GAP, 15.0));
        let (t, fits) = Table::lay_out(measure, &rows, 320.0, &body, &small);
        assert!(fits);
        assert_eq!((t.heads, t.font.size), (SHORT_HEADS, 20.0));
        let (t, fits) = Table::lay_out(measure, &rows, 260.0, &body, &small);
        assert!(fits);
        assert_eq!((t.heads, t.font.size, t.gap), (SHORT_HEADS, 15.0, GAP));
        assert!(sum(&t) <= 260.01);
        // Then the room between the columns halves, then the text goes a
        // size smaller, headings too.
        let (t, fits) = Table::lay_out(measure, &rows, 230.0, &body, &small);
        assert!(fits);
        assert_eq!((t.font.size, t.gap), (15.0, TIGHT));
        assert!(sum(&t) <= 230.01);
        let (t, fits) = Table::lay_out(measure, &rows, 205.0, &body, &small);
        assert!(fits);
        let tiny = 15.0 * TINY;
        assert_eq!((t.font.size, t.head_font.size, t.gap), (tiny, tiny, TIGHT));
        assert!(sum(&t) <= 205.01);
        // Smaller still, down to half the small text, before it gives up.
        let (t, fits) = Table::lay_out(measure, &rows, 170.0, &body, &small);
        assert!(fits);
        assert!(t.font.size < tiny && t.font.size >= 7.5, "{t:?}");
        assert_eq!(t.head_font, t.font);
        assert!(sum(&t) <= 170.01);
        let (_, fits) = Table::lay_out(measure, &rows, 100.0, &body, &small);
        assert!(!fits);
    }

    /// A table that runs for hours at slow speeds (21 levels of 3 km/h x
    /// 99 on 50 m: "60.00" s a shuttle, "34:39:00" by the end) at 320 dp
    /// with the phone's text at 1.5 (264 points for the table, the body
    /// text 25.5, the small 21): the text goes smaller than the tiny size
    /// until it fits, not over the next column.
    #[test]
    fn a_table_of_hours_goes_smaller_till_it_fits() {
        let body = FontId::proportional(25.5);
        let small = FontId::proportional(21.0);
        let measure = |t: &str, f: &FontId| t.chars().count() as f32 * f.size / 2.0;
        let slow = table(&format!("t{}", vec!["3x99"; 21].join(";")));
        let rows = rows(50, slow);
        assert_eq!(rows[20].time, "34:39:00");
        let (t, fits) = Table::lay_out(measure, &rows, 264.0, &body, &small);
        assert!(fits, "{t:?}");
        assert!(t.font.size < 21.0 * TINY, "{t:?}");
        assert!(t.width() <= 264.01);
        for r in &rows {
            for (cell, w) in r.cells().iter().zip(&t.widths) {
                assert!(measure(cell, &t.font) <= *w, "{cell:?} in {w}");
            }
        }
    }

    /// Alternating levels: a row a level still, its times with the steps
    /// back before it, and an edit keeps alternating.
    #[test]
    fn alternating_levels_count_the_steps_back() {
        let alt = tables::Alt::new(2, 50);
        let p = Prog::STANDARD.with_alt(alt);
        let (all, plain) = (rows(20, p), rows(20, Prog::STANDARD));
        assert_eq!(all.len(), 21);
        // Level 3: levels 1, 2, 1 for 4 of its shuttles at 9 s, and 3.
        assert_eq!((all[2].shuttles, all[2].metres), (8, 27 * 20));
        assert_eq!(
            all[2].time,
            super::super::duration(63.0 + 64.0 + 36.0 + 8.0 * 7.2 / 0.95)
        );
        assert!(all.iter().zip(&plain).all(|(a, b)| a.lasts == b.lasts));
        assert_eq!(
            summary(20, p),
            "21 levels, 8.0 to 18.5 kmh, 33 min with the steps back"
        );
        let e = Editing {
            shuttles: 9,
            ..Editing::level(20, p, 1).unwrap()
        };
        let edited = e.done(20, p).unwrap();
        assert!(edited.is_table() && edited.alt() == alt);
        assert_eq!(remove_last(20, edited).unwrap().alt(), alt);
        assert_eq!(Editing::level(20, p, 1).unwrap().done(20, p), None);
    }
}
