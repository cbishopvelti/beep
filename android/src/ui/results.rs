//! The Results page, the first: a card a result, newest first
//! (`Store::results`), with the date and time in the phone's time zone
//! (`crate::health::local`), the course, the result large as
//! `level.shuttle`, the distance, the time, heart rate avg / max, and the
//! speeds when they aren't the standard ones (`Entry::speeds`); a score
//! edited on the result's page says so under it, with the recorded one
//! (the card's score, distance, Best and the chart are the edited one's:
//! `Store::results`); a "best"
//! mark, "★ PB" in purple, on the best of each course and speed progression (`Store::bests`:
//! a result on one progression isn't compared with another's). Above the list,
//! a banner while a test runs on the watch (`WatchState::run`) or on the
//! phone (`platform::test_active`), with the way to the Test page, the sync
//! button (`Input::SyncNow`) with what the sync is doing
//! (`Progress::words`), and a small progress chart of results over time
//! with a colour per course and progression that has results, up a level
//! axis (`Entry::level_position`: 7.5 of 10 halfway up level 7,
//! `ui/chart.rs`) or by a heart rate, interval training's too
//! (`chart::Metric`, chips above it), a dot a result and no lines between them. With results of more than one test type (a course and
//! speed progression: [`test_types`]), a row of small chips above the
//! chart, "All" and one a type with its dots' colour (so the chart's key);
//! tapping types shows theirs alone, chart and cards, as many types as are
//! lit, a tap on a lit one taking it off ([`State`]). With no
//! results, how to connect the watch, with the button that puts Beep Test
//! on it when the watch needs it (`ui::watch::update_offer`). Tapping a card opens it
//! (`Page::Result`).

use super::chart::Metric;
use super::{App, Page, card, chart, chip, medium, status};
use crate::beeplog;
use crate::health;
use crate::link;
use crate::platform;
use crate::store::{INTERVALS, Kind, LogState, Store, TestResult};
use crate::sync::{Input, Progress};
use crate::tables::{Alt, Prog};
use egui::{Frame, Margin, RichText};
use std::collections::BTreeMap;

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// What a result's card says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardText {
    /// "Sat 28 Nov, 14:05" (with the year when it isn't this year's).
    pub when: String,
    /// "20 m"; empty in interval training, which has none.
    pub course: String,
    /// "Treadmill (braking, air)", for a test run on one, on a line of its
    /// own (beside the score it runs past the card on a narrow phone).
    pub treadmill: Option<String>,
    /// "9.4".
    pub score: String,
    /// "1480 m · 9:03 · ♥ 160 / 187".
    pub facts: String,
    /// "8.0, 8.5, 9.0... km/h", when the test ran other speeds than the
    /// standard ones (as the watch's result screen says them).
    pub speeds: Option<String>,
    /// Said when its log isn't on the phone.
    pub log: Option<&'static str>,
    /// "Edited · recorded 8.1", when its score was edited.
    pub edited: Option<String>,
    /// The start of its note, when it has one ([`note_line`]).
    pub note: Option<String>,
}

impl CardText {
    /// The course after the score: "on 20 m".
    pub fn on(&self) -> Option<String> {
        (!self.course.is_empty()).then(|| format!("on {}", self.course))
    }
}

/// The most of a note a card shows, in characters.
const NOTE_LINE: usize = 60;

/// What a card shows of a note: its first line, cut at a word to
/// [`NOTE_LINE`] characters with "…" after it when there's more; `None`
/// for no note.
pub(crate) fn note_line(note: &str) -> Option<String> {
    let note = note.trim();
    let first = note.lines().next()?.trim_end();
    let mut line: String = first.chars().take(NOTE_LINE).collect();
    let cut = line.len() < first.len();
    if cut && let Some(i) = line.rfind(' ').filter(|&i| i > NOTE_LINE / 2) {
        line.truncate(i);
    }
    if cut || first.len() < note.len() {
        line = format!(
            "{}…",
            line.trim_end().trim_end_matches(['.', ',', ';', ':'])
        );
    }
    Some(line)
}

/// What a card says under an edited score.
pub(crate) fn edited_text(recorded: &crate::store::Entry) -> String {
    format!("Edited · recorded {}", recorded.score_text())
}

/// When a test was, in the phone's time zone: "Sat 28 Nov, 14:05", with
/// the year when it isn't `now_s`'s.
pub(crate) fn when(t_ms: i64, now_s: i64) -> String {
    let s = t_ms.div_euclid(1000);
    let (Some(t), Some(now)) = (health::local(s), health::local(now_s)) else {
        return health::local_time(s);
    };
    let day = WEEKDAYS[(t.weekday as usize).min(6)];
    let month = health::MONTHS[(t.month as usize).clamp(1, 12) - 1];
    let year = if t.year == now.year {
        String::new()
    } else {
        format!(" {}", t.year)
    };
    format!(
        "{day} {} {month}{year}, {:02}:{:02}",
        t.day, t.hour, t.minute
    )
}

/// "♥ 160 / 187" (average / highest), or "No heart rate" when none was
/// read.
pub(crate) fn heart_rate(avg: u32, max: u32) -> String {
    if max == 0 && avg == 0 {
        "No heart rate".into()
    } else {
        format!("♥ {avg} / {max}")
    }
}

/// What a result's treadmill setting `tm` is called (on a card, the
/// filter's chip): "Treadmill" with what its incline counted besides
/// speeding up, "Treadmill (braking, air)", or with a fixed one,
/// "Treadmill 2.0%"; `None` for a test run between two lines.
pub(crate) fn treadmill_label(tm: u32) -> Option<String> {
    if tm & link::TM_ON == 0 {
        return None;
    }
    if let Some(f) = link::tm_fixed(tm) {
        return Some(format!("Treadmill {:.1}%", f64::from(f) / 10.0));
    }
    let mut options = Vec::new();
    if let Some(b) = braking(tm) {
        options.push(b);
    }
    if tm & link::TM_AIR != 0 {
        options.push("air".to_string());
    }
    Some(if options.is_empty() {
        "Treadmill".into()
    } else {
        format!("Treadmill ({})", options.join(", "))
    })
}

/// What the treadmill setting `tm` counts of the braking: "braking" all of
/// it, "braking 50%" a share; `None` none.
pub(crate) fn braking(tm: u32) -> Option<String> {
    match link::tm_brake_pct(tm) {
        0 => None,
        100 => Some("braking".into()),
        p => Some(format!("braking {p}%")),
    }
}

/// What a card says of a test the phone ran alone (`Entry::on_phone`), in
/// place of its heart rate.
pub(crate) const ON_PHONE: &str = "📱 Run on the phone, no heart rate";

/// What the card for `r` says, at `now_s`.
pub(crate) fn card_text(r: &TestResult, now_s: i64) -> CardText {
    let e = &r.entry;
    let intervals = e.p.intervals().is_some();
    CardText {
        when: when(e.t, now_s),
        course: if intervals {
            String::new()
        } else {
            format!("{} m", e.m)
        },
        treadmill: treadmill_label(e.tm),
        score: e.score_text(),
        facts: format!(
            "{}{} · {}",
            if intervals {
                String::new()
            } else {
                format!("{} m · ", e.d)
            },
            super::duration(f64::from(e.dur)),
            if e.on_phone() {
                ON_PHONE.to_string()
            } else {
                heart_rate(e.avg, e.max)
            }
        ),
        speeds: e.speeds(),
        log: match r.log {
            LogState::Complete => None,
            LogState::Missing | LogState::Partial(_) => Some("Heart rate log still on the watch"),
            LogState::NoLog => Some("No heart rate log"),
        },
        edited: r.edited.map(|_| edited_text(&r.recorded_entry())),
        note: note_line(&r.note),
    }
}

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let now = health::now_s();
    let running = app.view.watch.run.is_some();
    // One the phone runs alone (or is waiting for the watch to join).
    let on_phone = !running && platform::test_active();
    if (running || on_phone) && running_banner(ui, on_phone) {
        app.open(Page::Test);
        return;
    }
    sync_row(ui, running);
    if app.view.results.is_empty() {
        how_to_connect(app, ui);
        return;
    }
    let types = test_types(&app.view.results);
    app.results.keep(&types);
    if types.len() >= 2
        && let Some(tap) = type_filter(ui, &app.view.results, &types, &app.results.filter)
    {
        app.results.tap(tap, &types);
    }
    let filter = app.results.filter.clone();
    let shows = |r: &TestResult| shows(&filter, r.entry.kind());
    // On the chart one way or another: by level or by heart rate.
    let charted = |r: &&TestResult| {
        shows(r) && (r.entry.kind() != INTERVALS || r.entry.avg > 0 || r.entry.max > 0)
    };
    if app.view.results.iter().filter(charted).count() >= 2 {
        app.results.read_hard(&app.store, &app.view.results);
        let metric = app.results.metric;
        let mut series =
            chart::progress_series_by(&app.view.results, |r| app.results.charted_at(r));
        series.retain(|s| self::shows(&filter, s.kind()));
        let mut tapped = None;
        let mut expand = false;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            // The units by the heading, so a legend with long speed
            // progressions can take its own lines without running into them.
            ui.scope(|ui| {
                // No taller than the heading (a row is a touch's height
                // at the least).
                ui.spacing_mut().interact_size.y = 0.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Progress").font(medium(16.0)).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(metric.unit()).small().weak());
                    });
                });
            });
            tapped = metric_chips(ui, metric);
            if series.is_empty() {
                ui.label(RichText::new(none_text(metric, &filter)).weak());
                return;
            }
            // Tapped, it opens on a page of its own.
            let zones = super::heart::chart_zones(ui, &app.view.heart);
            let chart = chart::progress(ui, &series, 130.0, metric, &zones);
            chart.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Open the progress chart")
            });
            if chart.clicked() {
                expand = true;
            }
            // With the filter above, its chips are the key.
            if types.len() < 2 {
                chart::series_legend(ui, &series);
            }
        });
        if let Some(m) = tapped {
            app.results.metric = m;
        }
        if expand {
            app.open(Page::Progress);
            return;
        }
        ui.add_space(4.0);
    }
    let mut open = None;
    for r in app.view.results.iter().filter(|r| shows(r)) {
        let best = app.view.is_best(r);
        if result_card(ui, r, best, now) {
            open = Some(r.entry.f.clone());
        }
    }
    if let Some(f) = open {
        app.open(Page::Result(f));
    }
}

/// The chips for what the progress chart goes up by; the one tapped.
pub(super) fn metric_chips(ui: &mut egui::Ui, on: Metric) -> Option<Metric> {
    let mut tapped = None;
    filter_row(ui, |ui| {
        for m in Metric::CHIPS {
            if chip::choice(ui, m.label(), m == on, chip::FILTER).clicked() {
                tapped = Some(m);
            }
        }
    });
    tapped
}

/// What the chart says with nothing on it for `metric`.
pub(super) fn none_text(metric: Metric, filter: &[Kind]) -> &'static str {
    match metric {
        Metric::Level if filter == [INTERVALS] => {
            "Interval training has no level. Pick one of the heart rates."
        }
        Metric::Level => "No results.",
        _ => "No heart rates in these results.",
    }
}

/// Results' own state: the test types it shows, none for all of them,
/// what its chart goes up by, and on the progress chart's page the dates it covers and the result
/// whose dot was tapped. Kept while the app runs, whichever page is open.
#[derive(Debug, Default)]
pub struct State {
    /// In the order they were picked; empty for all of them.
    pub filter: Vec<Kind>,
    pub range: super::progress::Range,
    pub picked: Vec<String>,
    /// What the progress chart goes up by.
    pub metric: Metric,
    /// The average heart rate of the hard parts of each interval session
    /// whose log has been read for it ([`State::read_hard`]), by the log's
    /// name.
    hard: BTreeMap<String, Option<u32>>,
}

/// A chip of the filter tapped ([`type_filter`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    /// All: every type again.
    All,
    /// A type: shown with those already picked, or no longer if it was.
    Type(Kind),
}

impl State {
    /// Reads the hard parts' average of the interval sessions in `results`
    /// that it hasn't yet, when the chart goes by it: it's in their logs
    /// alone, so each log is read once.
    pub(super) fn read_hard(&mut self, store: &Store, results: &[TestResult]) {
        if self.metric != Metric::Hard {
            return;
        }
        for r in results {
            let e = &r.entry;
            if e.p.intervals().is_some()
                && r.log == LogState::Complete
                && !self.hard.contains_key(&e.f)
            {
                let hard = store.log(&e.f).and_then(|l| beeplog::hard_average(&l));
                self.hard.insert(e.f.clone(), hard);
            }
        }
    }

    /// The hard parts' average of `r`, as read.
    pub(super) fn hard(&self, r: &TestResult) -> Option<u32> {
        self.hard.get(&r.entry.f).copied().flatten()
    }

    /// Where `r` goes up the chart, `None` when it isn't on it.
    pub(super) fn charted_at(&self, r: &TestResult) -> Option<f64> {
        self.metric.of(r, self.hard(r))
    }

    /// Drops the picked types no longer in `types` (their results have
    /// all gone): with none left, all of them again.
    pub(crate) fn keep(&mut self, types: &[Kind]) {
        self.filter.retain(|k| types.contains(k));
    }

    /// What tapping a chip does: All shows every type; a type is added to
    /// those shown or, already one of them, taken off (the last one off
    /// is All again). Every type picked is All too, so All lights.
    pub(crate) fn tap(&mut self, tap: Tap, types: &[Kind]) {
        match tap {
            Tap::All => self.filter.clear(),
            Tap::Type(k) => {
                if let Some(i) = self.filter.iter().position(|&f| f == k) {
                    self.filter.remove(i);
                } else {
                    self.filter.push(k);
                }
            }
        }
        if types.iter().all(|t| self.filter.contains(t)) {
            self.filter.clear();
        }
    }
}

/// Whether results of type `k` show with `filter` picked: all of them
/// with none picked.
pub(crate) fn shows(filter: &[Kind], k: Kind) -> bool {
    filter.is_empty() || filter.contains(&k)
}

/// The test types in `results`, a course, speed progression and
/// treadmill setting each (as the chart's colours and Best: a result
/// compares only with its own type's), in the chart's order (20 m first,
/// the standard speeds first, between two lines before a treadmill); then
/// interval training.
pub(crate) fn test_types(results: &[TestResult]) -> Vec<Kind> {
    let intervals = results.iter().any(|r| r.entry.kind() == INTERVALS);
    chart::progress_series(results)
        .into_iter()
        .map(|s| s.kind())
        .chain(intervals.then_some(INTERVALS))
        .collect()
}

/// What the filter calls a test type, short enough for a chip: "20 m";
/// on other speeds, how the watch's Mode menu says them after the
/// course, "20 m · 8.5, 9.5", "20 m · 8.5 +0.25" or "20 m · Table"; the
/// police test (always on 15 m), "UK police" ("UK police (printed)" on its
/// printed times); then alternating levels, "20 m · Alternating" (as
/// they're set at first) or "20 m · Alternating (3 back, 40%)"; then on a
/// treadmill
/// [`treadmill_short`], "20 m · Treadmill" (as it's set at first),
/// "20 m · Treadmill (air)", "20 m · Treadmill 2.0%".
pub(crate) fn type_label((m, p, tm): Kind) -> String {
    if p.intervals().is_some() {
        return "Intervals".into();
    }
    let speeds = p.base();
    let mut course = if speeds == Prog::POLICE_DOC {
        "UK police (printed)".into()
    } else if speeds.is_police() {
        "UK police".into()
    } else if speeds == Prog::STANDARD {
        format!("{m} m")
    } else {
        format!("{m} m · {}", p.short())
    };
    if let Some(alt) = p.alt() {
        course.push_str(" · Alternating");
        if alt != Alt::default() {
            course.push_str(&format!(" ({})", alt.words()));
        }
    }
    match treadmill_short(tm) {
        Some(t) => format!("{course} · {t}"),
        None => course,
    }
}

/// [`treadmill_label`] short enough for a chip on a narrow phone: the
/// options as they're set at first (braking and air) go without saying,
/// others are named ("(braking)", "(air)", "(turns only)").
pub(crate) fn treadmill_short(tm: u32) -> Option<String> {
    if tm & link::TM_ON == 0 {
        return None;
    }
    if link::tm_fixed(tm).is_some() {
        return treadmill_label(tm);
    }
    if !matches!(link::tm_brake_pct(tm), 0 | 100) {
        return treadmill_label(tm);
    }
    Some(
        match (tm & link::TM_BRAKE != 0, tm & link::TM_AIR != 0) {
            (true, true) => "Treadmill",
            (true, false) => "Treadmill (braking)",
            (false, true) => "Treadmill (air)",
            (false, false) => "Treadmill (turns only)",
        }
        .into(),
    )
}

/// The filter: "All", then a chip a test type with the colour of its
/// dots on the chart, so it's the chart's key too; as many types lit as
/// are picked (`on`, none for All). Small chips ([`chip::FILTER`]), close
/// together, so a phone's width holds most of them. What was tapped.
/// `results` are all there are, which the colours go by.
pub(super) fn type_filter(
    ui: &mut egui::Ui,
    results: &[TestResult],
    types: &[Kind],
    on: &[Kind],
) -> Option<Tap> {
    let colors = chart::kind_colors(results);
    let mut tapped = None;
    filter_row(ui, |ui| {
        if chip::choice(ui, ALL, on.is_empty(), chip::FILTER).clicked() {
            tapped = Some(Tap::All);
        }
        for &k in types {
            let (text, lit) = (type_label(k), on.contains(&k));
            let chip = match colors.iter().find(|c| c.0 == k) {
                Some(&(_, dot)) => chip::choice_dot(ui, &text, lit, chip::FILTER, dot),
                None => chip::choice(ui, &text, lit, chip::FILTER),
            };
            if chip.clicked() {
                tapped = Some(Tap::Type(k));
            }
        }
    });
    tapped
}

/// A row of filter chips ([`chip::FILTER`] high) that wraps, with a
/// little space under it.
pub(super) fn filter_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = chip::FILTER;
        ui.spacing_mut().item_spacing = egui::Vec2::new(5.0, 5.0);
        ui.horizontal_wrapped(add);
    });
    ui.add_space(4.0);
}

/// The filter's chip for every test type.
pub(crate) const ALL: &str = "All";

/// A card's first row: when, and "★ PB" at the end of it, in the purple
/// of the personal best's mark on the Test page's ring. The date
/// wraps in the room the chip leaves rather than running under it (a
/// narrow phone with large text). The date's response, and the chip's.
pub(super) fn when_row(
    ui: &mut egui::Ui,
    when: RichText,
    best: bool,
) -> (egui::Response, Option<egui::Response>) {
    const BEST: &str = "★ PB";
    ui.horizontal(|ui| {
        let chip_w = if best {
            chip::width(ui, BEST, chip::HEIGHT) + ui.spacing().item_spacing.x
        } else {
            0.0
        };
        let room = (ui.available_width() - chip_w).max(0.0);
        let date = ui
            .scope(|ui| {
                ui.set_max_width(room);
                ui.add(egui::Label::new(when).wrap())
            })
            .inner;
        let chip = ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let purple = super::ring_text::PURPLE_TEXT.on(&[ui.visuals().panel_fill]);
                best.then(|| chip::tinted(ui, BEST, chip::Kind::Label, purple))
            })
            .inner;
        (date, chip)
    })
    .inner
}

/// A result's card; true when it was tapped.
pub(super) fn result_card(ui: &mut egui::Ui, r: &TestResult, best: bool, now: i64) -> bool {
    let text = card_text(r, now);
    let ((), response) = card(ui, |ui| {
        // Rows as high as their text, not a touch target each: the whole
        // card is the target.
        ui.spacing_mut().interact_size.y = 20.0;
        ui.spacing_mut().item_spacing.y = 2.0;
        when_row(ui, RichText::new(&text.when).small().weak(), best);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&text.score).font(medium(34.0)).strong());
            ui.add_space(2.0);
            if let Some(on) = text.on() {
                ui.label(RichText::new(on).weak());
            }
        });
        if let Some(edited) = &text.edited {
            ui.label(RichText::new(edited).small().weak());
        }
        ui.label(&text.facts);
        if let Some(speeds) = &text.speeds {
            ui.label(RichText::new(speeds).small().weak());
        }
        if let Some(treadmill) = &text.treadmill {
            ui.add(egui::Label::new(RichText::new(treadmill).small().weak()).wrap());
        }
        if let Some(log) = text.log {
            ui.label(RichText::new(log).small().weak());
        }
        if let Some(note) = &text.note {
            ui.add(egui::Label::new(RichText::new(note).italics()).wrap());
        }
    });
    let id = ui.id().with(("result-card", &r.entry.f));
    let tap = ui.interact(response.rect, id, egui::Sense::click());
    tap.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            format!(
                "Result {}{}{}{}, {}",
                text.score,
                if text.edited.is_some() {
                    " (edited)"
                } else {
                    ""
                },
                text.on().map(|on| format!(" {on}")).unwrap_or_default(),
                text.speeds
                    .as_ref()
                    .map(|speeds| match text.on() {
                        Some(_) => format!(" at {speeds}"),
                        None => format!(" ({speeds})"),
                    })
                    .unwrap_or_default(),
                text.when
            ),
        )
    });
    if tap.hovered() {
        ui.painter().rect_stroke(
            response.rect,
            16.0,
            ui.visuals().widgets.hovered.bg_stroke,
            egui::StrokeKind::Inside,
        );
    }
    tap.clicked()
}

/// What the sync is doing, and the button that starts one. While the
/// banner says a test is running, it doesn't say it again.
fn sync_row(ui: &mut egui::Ui, running: bool) {
    let progress = platform::progress();
    let words = progress.words();
    let words = if running && progress == Progress::Busy {
        "Syncs when it ends".to_string()
    } else if words.is_empty() {
        "Not synced yet".to_string()
    } else {
        words
    };
    // An update of the watch app holds the sync back until it ends.
    let update = platform::watch_app_update();
    let words = if update.in_flight() {
        "Updating the watch app...".to_string()
    } else {
        words
    };
    if words_and_sync_now(ui, progress.active() || update.in_flight(), &words)
        .1
        .clicked()
        && !update.in_flight()
    {
        platform::dispatch(Input::SyncNow);
    }
    ui.add_space(4.0);
}

/// How the sync is going, and "⟳ Sync watch" at the end of the row: the
/// words wrap in the room the button leaves, or, when that's under half
/// the row (a narrow phone with large text), have the row and the button
/// goes under them. The words' response, and the button's.
pub(super) fn words_and_sync_now(
    ui: &mut egui::Ui,
    spinning: bool,
    words: &str,
) -> (egui::Response, egui::Response) {
    const SYNC_NOW: &str = "⟳ Sync watch";
    const TALL: f32 = 40.0;
    let button_w = chip::width(ui, SYNC_NOW, TALL) + ui.spacing().item_spacing.x;
    let beside = ui.available_width() - button_w >= ui.available_width() / 2.0;
    let sync_now = |ui: &mut egui::Ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            chip::button(ui, SYNC_NOW, TALL)
        })
        .inner
    };
    let (words, button) = ui
        .horizontal(|ui| {
            ui.set_min_height(TALL);
            if spinning {
                super::spinner(ui);
            }
            let room = if beside {
                ui.available_width() - button_w
            } else {
                ui.available_width()
            };
            let words = ui
                .scope(|ui| {
                    ui.set_max_width(room.max(0.0));
                    ui.add(egui::Label::new(RichText::new(words).weak()).wrap())
                })
                .inner;
            (words, beside.then(|| sync_now(ui)))
        })
        .inner;
    let button = match button {
        Some(button) => button,
        None => {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), TALL),
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| chip::button(ui, SYNC_NOW, TALL),
            )
            .inner
        }
    };
    (words, button)
}

/// The banner while a test runs on the watch, or on this phone
/// (`on_phone`); true when its link to the Test page (which follows the
/// test, and stops it) was tapped.
fn running_banner(ui: &mut egui::Ui, on_phone: bool) -> bool {
    let (title, under) = if on_phone {
        (
            "A test is running on this phone",
            "It goes on until you stop it on the Test page.",
        )
    } else {
        (
            "A test is running on the watch",
            "Its result comes over when it ends.",
        )
    };
    let amber = super::AMBER;
    let tapped = Frame::new()
        .fill(amber.gamma_multiply(0.15))
        .stroke(egui::Stroke::new(1.0_f32, amber))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(title)
                    .font(medium(16.0))
                    .color(status::amber_text(ui)),
            );
            ui.label(RichText::new(under).small());
            ui.link("Follow it on the Test page").clicked()
        })
        .inner;
    ui.add_space(8.0);
    tapped
}

/// No results yet: how to connect the watch.
fn how_to_connect(app: &mut App, ui: &mut egui::Ui) {
    super::empty(
        ui,
        "No results yet",
        "Results come over from the watch by themselves once it's connected.",
    );
    ui.add_space(16.0);
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(
            RichText::new(format!(
                "Beep Test {} or later on the watch",
                super::watch::NEEDS
            ))
            .font(medium(16.0))
            .strong(),
        );
        ui.label(super::watch::OLDER);
        // Install it from here, if the watch needs it: it may never have
        // answered. (Sending the same again is the Watch page's.)
        let watch = app.view.watch.clone();
        super::watch::update_offer(ui, &watch, false);
    });
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(
            RichText::new("Through Gadgetbridge")
                .font(medium(16.0))
                .strong(),
        );
        ui.label(RichText::new(
            "Connect the watch in Gadgetbridge, and turn on \"Allow Intents\" in \
                 Gadgetbridge's settings for the Bangle.js.",
        ));
    });
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new("Or directly").font(medium(16.0)).strong());
        ui.label(RichText::new(
            "Without Gadgetbridge: turn on \"Connect to the watch directly\" in \
                 Technical settings and pick the watch.",
        ));
        ui.add_space(4.0);
        if super::secondary(ui, "Open Technical settings", None) {
            app.open(Page::Technical);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Entry;

    #[test]
    fn the_filter_picks_as_many_types_as_are_tapped() {
        let a = (20, Prog::STANDARD, 0);
        let b = (15, Prog::STANDARD, 0);
        let c = (20, Prog::POLICE, 0);
        let types = [a, b, c];
        let mut s = State::default();
        assert!(shows(&s.filter, a) && shows(&s.filter, c));
        s.tap(Tap::Type(b), &types);
        s.tap(Tap::Type(a), &types);
        assert_eq!(s.filter, [b, a]);
        assert!(shows(&s.filter, a) && shows(&s.filter, b) && !shows(&s.filter, c));
        // Tapped again, off.
        s.tap(Tap::Type(b), &types);
        assert_eq!(s.filter, [a]);
        // The last one off: all of them.
        s.tap(Tap::Type(a), &types);
        assert!(s.filter.is_empty());
        // Every one picked: all of them, so All lights.
        for t in types {
            s.tap(Tap::Type(t), &types);
        }
        assert!(s.filter.is_empty());
        s.tap(Tap::Type(c), &types);
        s.tap(Tap::All, &types);
        assert!(s.filter.is_empty());
        // A type whose results have all gone drops out.
        s.tap(Tap::Type(a), &types);
        s.tap(Tap::Type(c), &types);
        s.keep(&[a, b]);
        assert_eq!(s.filter, [a]);
        s.keep(&[b]);
        assert!(s.filter.is_empty());
    }

    fn result(log: LogState) -> TestResult {
        TestResult {
            entry: Entry {
                f: "beeptest.1795000000.csv".into(),
                t: 1_795_000_000_123,
                m: 20,
                p: crate::tables::Prog::STANDARD,
                l: 9,
                s: 4,
                d: 1480,
                dur: 543,
                max: 187,
                avg: 160,
                late: None,
                tm: 0,
            },
            log,
            edited: None,
            note: String::new(),
        }
    }

    /// A test type's chip: the course, then on other speeds what the
    /// watch's Mode menu calls them; the police test by name.
    #[test]
    fn a_test_type_is_named_short_enough_for_a_chip() {
        assert_eq!(type_label((20, Prog::STANDARD, 0)), "20 m");
        assert_eq!(type_label((15, Prog::STANDARD, 0)), "15 m");
        assert_eq!(type_label((20, Prog::Preset(2), 0)), "20 m · 8.5, 9.5");
        assert_eq!(type_label((15, Prog::POLICE, 0)), "UK police");
        let custom = Prog::custom(8.5, 0.25).unwrap();
        assert_eq!(type_label((25, custom, 0)), "25 m · 8.5 +0.25");
        // On a treadmill: what its incline counted, or the fixed one.
        // Alternating levels, how only when it isn't as they're set at first.
        let alt = |p: Prog, back, pct| type_label((20, p.with_alt(Alt::new(back, pct)), 0));
        assert_eq!(alt(Prog::STANDARD, 2, 100), "20 m · Alternating");
        assert_eq!(
            alt(Prog::STANDARD, 2, 50),
            "20 m · Alternating (2 back, 50%)"
        );
        assert_eq!(
            alt(custom, 3, 40),
            "20 m · 8.5 +0.25 · Alternating (3 back, 40%)"
        );
        assert_eq!(alt(Prog::POLICE, 2, 100), "UK police · Alternating");
        assert_eq!(type_label((20, Prog::STANDARD, 7)), "20 m · Treadmill");
        assert_eq!(
            type_label((20, Prog::STANDARD, 5)),
            "20 m · Treadmill (air)"
        );
        assert_eq!(
            type_label((20, Prog::STANDARD, 3)),
            "20 m · Treadmill (braking)"
        );
        assert_eq!(
            type_label((15, Prog::STANDARD, 1)),
            "15 m · Treadmill (turns only)"
        );
        let two = link::with_fixed(link::TM_ON, Some(20));
        assert_eq!(
            type_label((20, Prog::STANDARD, two)),
            "20 m · Treadmill 2.0%"
        );
        assert_eq!(
            type_label((20, Prog::STANDARD, link::with_fixed(1, Some(0)))),
            "20 m · Treadmill 0.0%"
        );
    }

    /// The types are the chart's, in its order, each once.
    #[test]
    fn test_types_are_each_course_and_speeds_once() {
        let on = |m: u32, p: Prog, t: i64| {
            let mut r = result(LogState::Complete);
            r.entry.m = m;
            r.entry.p = p;
            r.entry.t = t;
            r
        };
        let results = [
            on(15, Prog::POLICE, 1),
            on(20, Prog::Preset(2), 2),
            on(15, Prog::STANDARD, 3),
            on(20, Prog::STANDARD, 4),
            on(20, Prog::STANDARD, 5),
        ];
        assert_eq!(
            test_types(&results),
            [
                (20, Prog::STANDARD, 0),
                (20, Prog::Preset(2), 0),
                (15, Prog::STANDARD, 0),
                (15, Prog::POLICE, 0),
            ]
        );
        // On a treadmill, a type of its own for each setting, after the
        // same course and speeds between lines; a fixed incline's type
        // doesn't keep the options it didn't use.
        let tm = |tm: u32, t: i64| {
            let mut r = on(20, Prog::STANDARD, t);
            r.entry.tm = tm;
            r
        };
        let fixed = |tm| link::with_fixed(tm, Some(20));
        let results = [
            on(20, Prog::STANDARD, 1),
            tm(7, 2),
            tm(1, 3),
            tm(fixed(7), 4),
            tm(fixed(1), 5),
        ];
        assert_eq!(
            test_types(&results),
            [
                (20, Prog::STANDARD, 0),
                (20, Prog::STANDARD, 1),
                (20, Prog::STANDARD, 7),
                (20, Prog::STANDARD, fixed(1)),
            ]
        );
        assert!(test_types(&[]).is_empty());
    }

    /// A card shows a note's first line, cut at a word when it's long.
    #[test]
    fn a_card_shows_the_start_of_a_note() {
        assert_eq!(note_line(""), None);
        assert_eq!(note_line(" \n "), None);
        assert_eq!(note_line("Windy").as_deref(), Some("Windy"));
        assert_eq!(
            note_line("Windy\nwet grass").as_deref(),
            Some("Windy…"),
            "more lines"
        );
        assert_eq!(
            note_line("Windy.\nWet grass").as_deref(),
            Some("Windy…"),
            "no full stop before the dots"
        );
        let long =
            "Sports hall floor, a bit slippy near the far line, felt strong until level nine";
        let line = note_line(long).unwrap();
        assert_eq!(
            line,
            "Sports hall floor, a bit slippy near the far line, felt…"
        );
        assert!(line.chars().count() <= NOTE_LINE + 1);
        let r = result(LogState::Complete);
        assert_eq!(card_text(&r, 1_795_000_000).note, None);
        let r = TestResult {
            note: "Hall".into(),
            ..r
        };
        assert_eq!(card_text(&r, 1_795_000_000).note.as_deref(), Some("Hall"));
    }

    /// An edited score (the store hands it out in the entry) says so,
    /// with the recorded one; the card's score and distance are the
    /// edited one's.
    #[test]
    fn an_edited_score_says_so_on_its_card() {
        let mut r = result(LogState::Complete);
        (r.entry.l, r.entry.s, r.entry.d) = (7, 3, 1080);
        r.edited = Some(crate::store::Edited {
            score: crate::tables::Score {
                level: 9,
                shuttle: 4,
            },
            d: 1480,
            pending: false,
        });
        let text = card_text(&r, 1_795_000_000);
        assert_eq!(text.score, "7.3");
        assert!(text.facts.starts_with("1080 m · "), "{}", text.facts);
        assert_eq!(text.edited.as_deref(), Some("Edited · recorded 9.4"));
    }

    #[test]
    fn a_card_says_the_result_large_and_the_rest_under_it() {
        let now = 1_795_000_000 + 3600;
        let text = card_text(&result(LogState::Complete), now);
        assert_eq!(text.score, "9.4");
        assert_eq!(text.course, "20 m");
        assert_eq!(text.facts, "1480 m · 9:03 · ♥ 160 / 187");
        assert_eq!(text.speeds, None, "the standard speeds aren't said");
        assert_eq!(text.log, None);
        assert_eq!(text.edited, None);
        // The phone's time zone, as health::local has it, without the
        // year this year.
        let l = health::local(1_795_000_000).unwrap();
        assert_eq!(
            text.when,
            format!(
                "{} {} {}, {:02}:{:02}",
                WEEKDAYS[l.weekday as usize],
                l.day,
                health::MONTHS[l.month as usize - 1],
                l.hour,
                l.minute
            )
        );
        // A year later, with it.
        let later = card_text(&result(LogState::Complete), now + 400 * 86_400);
        assert!(
            later.when.contains(&format!(" {},", l.year)),
            "{}",
            later.when
        );
    }

    #[test]
    fn a_card_says_the_speeds_when_they_arent_the_standard_ones() {
        let mut r = result(LogState::Complete);
        for (p, words) in [(1, "8.0, 8.5, 9.0... kmh"), (2, "8.5, 9.5, 10.0... kmh")] {
            r.entry.p = crate::tables::Prog::Preset(p);
            assert_eq!(card_text(&r, 0).speeds.as_deref(), Some(words));
        }
    }

    #[test]
    fn a_card_says_when_its_log_isnt_here() {
        let now = 1_795_000_000;
        assert!(card_text(&result(LogState::Missing), now).log.is_some());
        assert_eq!(
            card_text(&result(LogState::Partial(300)), now).log,
            card_text(&result(LogState::Missing), now).log
        );
        assert_eq!(
            card_text(&result(LogState::NoLog), now).log,
            Some("No heart rate log")
        );
    }

    #[test]
    fn no_heart_rate_says_so() {
        assert_eq!(heart_rate(0, 0), "No heart rate");
        assert_eq!(heart_rate(150, 172), "♥ 150 / 172");
        let mut r = result(LogState::Complete);
        r.entry.avg = 0;
        r.entry.max = 0;
        r.entry.dur = 3723;
        assert_eq!(card_text(&r, 0).facts, "1480 m · 1:02:03 · No heart rate");
        // Run on the phone: it says so.
        r.entry.f = "beepphone.1795000000.csv".into();
        assert_eq!(
            card_text(&r, 0).facts,
            "1480 m · 1:02:03 · 📱 Run on the phone, no heart rate"
        );
    }
}
