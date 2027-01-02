//! The progress chart on a page of its own, opened by tapping it on
//! Results: taller, with chips for the dates it covers ([`Range`]: the
//! last month, 3 months, 6 months, year, or all of them) under Results'
//! test type chips (the same filter) and those of what it
//! goes up by (`chart::Metric`: the level, or a heart rate), and a dot tapped shows its result's
//! card under it (or each one's, when it's several over one another), which
//! opens the result. Back (the arrow, the back key)
//! goes to Results; back from a result opened here comes here.

use super::chart::Metric;
use super::{App, Page, card, chart, chip, medium, results};
use crate::health;
use crate::store::{INTERVALS, TestResult};
use egui::RichText;

/// The dates the chart covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Range {
    Month,
    Months3,
    Months6,
    Year,
    #[default]
    All,
}

impl Range {
    /// The chips, in order.
    pub const CHIPS: [Range; 5] = [
        Range::Month,
        Range::Months3,
        Range::Months6,
        Range::Year,
        Range::All,
    ];

    /// What its chip says.
    pub fn label(self) -> &'static str {
        match self {
            Range::Month => "1 month",
            Range::Months3 => "3 months",
            Range::Months6 => "6 months",
            Range::Year => "1 year",
            Range::All => "All time",
        }
    }

    /// What the chart says with no results in it.
    fn none_text(self) -> &'static str {
        match self {
            Range::Month => "No results in the last month.",
            Range::Months3 => "No results in the last 3 months.",
            Range::Months6 => "No results in the last 6 months.",
            Range::Year => "No results in the last year.",
            Range::All => "No results.",
        }
    }

    /// Its days, `None` for all of them.
    fn days(self) -> Option<i64> {
        match self {
            Range::Month => Some(31),
            Range::Months3 => Some(92),
            Range::Months6 => Some(183),
            Range::Year => Some(365),
            Range::All => None,
        }
    }

    /// From and to, Unix s, at `now_s`: the last of its days up to now;
    /// `None` for all of them (the chart goes from the first result to the
    /// last).
    pub fn window(self, now_s: i64) -> Option<(i64, i64)> {
        self.days().map(|d| (now_s - d * 86_400, now_s))
    }
}

/// How tall the chart is on a screen `screen_h` points high: about half
/// of it, at least as tall as Results' and no taller than a tablet needs.
pub fn chart_height(screen_h: f32) -> f32 {
    (screen_h * 0.45).clamp(220.0, 480.0)
}

/// The range chips; the one tapped.
fn range_chips(ui: &mut egui::Ui, on: Range) -> Option<Range> {
    let mut tapped = None;
    results::filter_row(ui, |ui| {
        for r in Range::CHIPS {
            if chip::choice(ui, r.label(), r == on, chip::FILTER).clicked() {
                tapped = Some(r);
            }
        }
    });
    tapped
}

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let now = health::now_s();
    let types = results::test_types(&app.view.results);
    app.results.keep(&types);
    if types.len() >= 2
        && let Some(tap) = results::type_filter(ui, &app.view.results, &types, &app.results.filter)
    {
        app.results.tap(tap, &types);
    }
    if let Some(m) = results::metric_chips(ui, app.results.metric) {
        app.results.metric = m;
    }
    if let Some(r) = range_chips(ui, app.results.range) {
        app.results.range = r;
    }
    let filter = app.results.filter.clone();
    let range = app.results.range;
    let window = range.window(now);
    app.results.read_hard(&app.store, &app.view.results);
    let metric = app.results.metric;
    let mut series = chart::progress_series_by(&app.view.results, |r| app.results.charted_at(r));
    series.retain(|s| results::shows(&filter, s.kind()));
    let mut picked = std::mem::take(&mut app.results.picked);
    let shown = |r: &TestResult| {
        app.results.charted_at(r).is_some()
            && results::shows(&filter, r.entry.kind())
            && window.is_none_or(|(a, b)| (a..=b).contains(&r.entry.t.div_euclid(1000)))
    };
    let count = app.view.results.iter().filter(|r| shown(r)).count();
    // Not those of the dot picked that the chips have since hidden.
    picked.retain(|f| app.view.result(f).is_some_and(shown));
    app.results.picked.clone_from(&picked);
    let height = chart_height(ui.ctx().content_rect().height());
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.scope(|ui| {
            ui.spacing_mut().interact_size.y = 0.0;
            ui.horizontal(|ui| {
                let n = match count {
                    1 => "1 result".to_string(),
                    n => format!("{n} results"),
                };
                ui.label(RichText::new(n).font(medium(16.0)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(metric.unit()).small().weak());
                });
            });
        });
        if count == 0 {
            let none = match metric {
                Metric::Level if filter == [INTERVALS] => results::none_text(metric, &filter),
                Metric::Level | Metric::Levels | Metric::Time => range.none_text(),
                _ => results::none_text(metric, &filter),
            };
            ui.add_sized(
                egui::Vec2::new(ui.available_width(), height),
                egui::Label::new(RichText::new(none).weak()).wrap(),
            );
        } else {
            let zones = super::heart::chart_zones(ui, &app.view.heart);
            let (chart, tapped) =
                chart::progress_in(ui, &series, height, window, &picked, metric, &zones);
            chart.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Progress chart")
            });
            if let Some(f) = tapped {
                app.results.picked = f;
            }
            if types.len() < 2 {
                chart::series_legend(ui, &series);
            }
        }
    });
    ui.add_space(4.0);
    let mut open = None;
    let picked: Vec<&TestResult> = app
        .results
        .picked
        .iter()
        .filter_map(|f| app.view.result(f))
        .collect();
    for r in &picked {
        // (A card says the other two.)
        if metric == Metric::Hard
            && let Some(bpm) = app.results.hard(r)
        {
            ui.label(format!("Hard parts: ♥ {bpm} bpm on average"));
        }
        if results::result_card(ui, r, app.view.is_best(r), now) {
            open = Some(r.entry.f.clone());
        }
    }
    if picked.is_empty() && count > 0 {
        ui.add_space(4.0);
        ui.label(RichText::new("Tap a dot to see its result.").small().weak());
    }
    if let Some(f) = open {
        app.open(Page::Result(f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_end_now_and_all_has_none() {
        let now = 1_800_000_000;
        assert_eq!(Range::Month.window(now), Some((now - 31 * 86_400, now)));
        assert_eq!(Range::Year.window(now), Some((now - 365 * 86_400, now)));
        assert_eq!(Range::All.window(now), None);
        assert_eq!(Range::default(), Range::All);
        let labels: Vec<_> = Range::CHIPS.iter().map(|r| r.label()).collect();
        assert_eq!(
            labels,
            ["1 month", "3 months", "6 months", "1 year", "All time"]
        );
    }

    #[test]
    fn the_chart_is_about_half_the_screen() {
        assert_eq!(chart_height(891.0), 891.0 * 0.45);
        assert_eq!(chart_height(300.0), 220.0);
        assert_eq!(chart_height(2400.0), 480.0);
    }
}
