//! The progress chart on a page of its own, opened by tapping it on
//! Results: taller, with chips for the dates it covers ([`Range`]: the
//! last month, 3 months, 6 months, year, or all of them) under Results'
//! test type chips (the same filter), and a dot tapped shows that result's
//! card under it, which opens the result. Back (the arrow, the back key)
//! goes to Results; back from a result opened here comes here.

use super::{App, Page, card, chart, chip, medium, results};
use crate::health;
use crate::store::TestResult;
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
    const TALL: f32 = 36.0;
    let mut tapped = None;
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = TALL;
        ui.spacing_mut().item_spacing = egui::Vec2::new(6.0, 6.0);
        ui.horizontal_wrapped(|ui| {
            for r in Range::CHIPS {
                if chip::choice(ui, r.label(), r == on, TALL).clicked() {
                    tapped = Some(r);
                }
            }
        });
    });
    ui.add_space(4.0);
    tapped
}

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let now = health::now_s();
    let types = results::test_types(&app.view.results);
    if app.results.filter.is_some_and(|f| !types.contains(&f)) {
        app.results.filter = None;
    }
    if types.len() >= 2
        && let Some(pick) = results::type_filter(ui, &types, app.results.filter)
    {
        app.results.filter = pick;
    }
    if let Some(r) = range_chips(ui, app.results.range) {
        app.results.range = r;
    }
    let filter = app.results.filter;
    let range = app.results.range;
    let window = range.window(now);
    let mut series = chart::progress_series(&app.view.results);
    series.retain(|s| filter.is_none_or(|f| s.kind() == f));
    let shown = |r: &TestResult| {
        filter.is_none_or(|f| r.entry.kind() == f)
            && window.is_none_or(|(a, b)| (a..=b).contains(&r.entry.t.div_euclid(1000)))
    };
    let count = app.view.results.iter().filter(|r| shown(r)).count();
    // A dot picked that the chips have since hidden: none.
    let picked = app
        .results
        .picked
        .clone()
        .filter(|f| app.view.result(f).is_some_and(shown));
    app.results.picked = picked.clone();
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
                    ui.label(RichText::new("level").small().weak());
                });
            });
        });
        if count == 0 {
            ui.add_sized(
                egui::Vec2::new(ui.available_width(), height),
                egui::Label::new(RichText::new(range.none_text()).weak()),
            );
        } else {
            let (chart, tapped) =
                chart::progress_in(ui, &series, height, window, picked.as_deref());
            chart.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "Progress chart")
            });
            if let Some(f) = tapped {
                app.results.picked = Some(f);
            }
            if types.len() < 2 {
                let items: Vec<_> = series
                    .iter()
                    .map(|s| (chart::kind_color(s.kind()), chart::kind_label(s.kind())))
                    .collect();
                chart::legend(ui, &items);
            }
        }
    });
    ui.add_space(4.0);
    match app
        .results
        .picked
        .clone()
        .and_then(|f| app.view.result(&f).cloned())
    {
        Some(r) => {
            let best = app.view.is_best(&r);
            if results::result_card(ui, &r, best, now) {
                app.open(Page::Result(r.entry.f.clone()));
            }
        }
        None if count > 0 => {
            ui.add_space(4.0);
            ui.label(RichText::new("Tap a dot to see its result.").small().weak());
        }
        None => {}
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
