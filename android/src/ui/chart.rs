//! The two charts, drawn with egui's painter (no plotting crate): the
//! progress chart on Results (each course's results over time, up a level
//! axis: a score of `level.shuttle` at level plus the share of that
//! level's shuttles run, so 7.5 of 10 sits halfway up level 7, or by the
//! heart rate [`Metric`] picks, interval training's too; a dot a
//! result in a colour a course and speed progression, with no lines
//! between them) and the heart rate over a test on a result's
//! page, with its levels marked as bands and a dotted line where each
//! heart rate zone begins.
//!
//! What's worked out is apart from the drawing ([`Scale`], [`nice_range`],
//! [`progress_series`], [`hr_segments`]), so the tests check it without
//! pixels.

use crate::beeplog::{self, LevelRow};
use crate::store::{INTERVALS, Kind, TestResult};
use crate::tables::Prog;
use egui::{Align2, Color32, Pos2, Rect, Sense, Shape, Stroke, TextStyle, Vec2, pos2};

/// The heart rate's line.
pub const HEART: Color32 = Color32::from_rgb(0xe0, 0x4a, 0x5a);
/// The test types' colours: blue, orange, green, magenta, turquoise,
/// purple, red, gold, pink and brown, chosen to be told apart as small
/// dots, the first ones the furthest apart. The server's Graph has the
/// same (`Beep.Results.TestType.colors/1`): a change here goes there too.
pub const PALETTE: [Color32; 10] = [
    Color32::from_rgb(0x2f, 0x6f, 0xed),
    Color32::from_rgb(0xf0, 0x7a, 0x1a),
    Color32::from_rgb(0x1b, 0x7f, 0x2a),
    Color32::from_rgb(0xd2, 0x1f, 0xa4),
    Color32::from_rgb(0x12, 0xc4, 0xb0),
    Color32::from_rgb(0x74, 0x29, 0xb0),
    Color32::from_rgb(0xc4, 0x16, 0x1c),
    Color32::from_rgb(0xdc, 0xb4, 0x00),
    Color32::from_rgb(0xf5, 0x8a, 0xc6),
    Color32::from_rgb(0x6b, 0x4a, 0x1e),
];
/// Interval training's: a lime green that's none of the beep tests' (the
/// server's `TestType` has the same).
pub const INTERVALS_COLOR: Color32 = Color32::from_rgb(0x5c, 0xdb, 0x14);
/// The types the palette's first colours are kept for, while the others
/// last: 20 m, 15 m and the UK police test, between two lines.
const OWN_COLORS: [Kind; 3] = [
    (20, Prog::STANDARD, 0),
    (15, Prog::STANDARD, 0),
    (15, Prog::POLICE, 0),
];

/// The colour of each test type in `results`: 20 m blue, 15 m orange and
/// the police test green, and every other type, in the order they were
/// first run, the first colour no type before it has, so no two are alike
/// until there are more than ten (then the colours go round again). Give
/// it all the results, not only the ones on show: a type then keeps its
/// colour whatever the filter, and a new one doesn't change the others'.
/// Interval training is lime green, and takes none of them.
pub fn kind_colors(results: &[TestResult]) -> Vec<(Kind, Color32)> {
    let mut runs: Vec<(i64, Kind)> = results
        .iter()
        .filter(|r| r.entry.p.intervals().is_none())
        .map(|r| (r.entry.t, r.entry.kind()))
        .collect();
    runs.sort_by_key(|&(t, k)| (t, kind_order(k)));
    let mut used = [0_usize; PALETTE.len()];
    let mut out: Vec<(Kind, Color32)> = Vec::new();
    for (_, kind) in runs {
        if out.iter().any(|&(k, _)| k == kind) {
            continue;
        }
        let own = OWN_COLORS
            .iter()
            .position(|&k| k == kind)
            .filter(|&i| used[i] == 0);
        let i = own.unwrap_or_else(|| {
            // The least used, those nobody owns first.
            (OWN_COLORS.len()..PALETTE.len())
                .chain(0..OWN_COLORS.len())
                .min_by_key(|&i| used[i])
                .unwrap_or(0)
        });
        used[i] += 1;
        out.push((kind, PALETTE[i]));
    }
    if results.iter().any(|r| r.entry.kind() == INTERVALS) {
        out.push((INTERVALS, INTERVALS_COLOR));
    }
    out
}

/// The order test types are listed in: 20 m, then 15 m, then the other
/// courses, shortest first; on each by the speeds ([`Prog`]'s order); then
/// interval training.
fn kind_order((m, p, tm): Kind) -> (u32, u32, Prog, u32) {
    let rank = match m {
        _ if p.intervals().is_some() => 3,
        20 => 0,
        15 => 1,
        _ => 2,
    };
    (rank, m, p, tm)
}

/// What the key calls a test type's line: [`series_label`], and on a
/// treadmill "20 m, Treadmill (braking, air)".
pub fn kind_label((m, p, tm): Kind) -> String {
    if p.intervals().is_some() {
        return "Intervals".into();
    }
    match super::results::treadmill_label(tm) {
        Some(t) => format!("{}, {t}", series_label(m, p)),
        None => series_label(m, p),
    }
}

/// What the key calls a line: "20 m", and on other speeds than the
/// standard ones "20 m, 8.0, 8.5, 9.0... km/h".
pub fn series_label(m: u32, p: Prog) -> String {
    if p == Prog::STANDARD {
        format!("{m} m")
    } else {
        format!("{m} m, {}", crate::tables::speeds_text(p))
    }
}

/// What a chart shows, in its own units, and where that goes on the
/// screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

impl Scale {
    /// Where `(x, y)` goes in `rect`: `x0` at the left, `x1` at the right,
    /// `y0` at the bottom, `y1` at the top. A range with no width puts
    /// everything in its middle.
    pub fn at(&self, rect: Rect, x: f64, y: f64) -> Pos2 {
        let f = |v: f64, a: f64, b: f64| {
            if b > a {
                ((v - a) / (b - a)).clamp(0.0, 1.0) as f32
            } else {
                0.5
            }
        };
        pos2(
            rect.left() + rect.width() * f(x, self.x0, self.x1),
            rect.bottom() - rect.height() * f(y, self.y0, self.y1),
        )
    }
}

/// `lo..hi` widened to whole `step`s, with at least a step between them:
/// a chart's y range, so its lines fall on round numbers.
pub fn nice_range(lo: f64, hi: f64, step: f64) -> (f64, f64) {
    let a = (lo / step).floor() * step;
    let mut b = (hi / step).ceil() * step;
    if b <= a {
        b = a + step;
    }
    (a, b)
}

/// What the progress chart plots of each result, up its side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Metric {
    /// Where its score is in levels (`Entry::level_position`). Interval
    /// training has none.
    #[default]
    Level,
    /// How many levels were completed (`Entry::levels_done`), or intervals.
    Levels,
    /// How long it took, minutes: of a session, its warm-up and recoveries
    /// too.
    Time,
    /// The average heart rate of all of it, the warm-up and recoveries of
    /// interval training with it.
    Average,
    /// The average over interval training's hard parts
    /// ([`beeplog::hard_average`]); a beep test, hard all the way, has its
    /// own average here.
    Hard,
    /// The highest heart rate.
    Max,
}

impl Metric {
    /// The chips, in order.
    pub const CHIPS: [Metric; 6] = [
        Metric::Level,
        Metric::Levels,
        Metric::Time,
        Metric::Average,
        Metric::Hard,
        Metric::Max,
    ];

    /// What its chip says.
    pub fn label(self) -> &'static str {
        match self {
            Metric::Level => "Level",
            Metric::Levels => "Levels",
            Metric::Time => "Time",
            Metric::Average => "♥ Average",
            Metric::Hard => "♥ Hard part",
            Metric::Max => "♥ Max",
        }
    }

    /// What the chart's numbers are in.
    pub fn unit(self) -> &'static str {
        match self {
            Metric::Level => "level",
            Metric::Levels => "levels completed",
            Metric::Time => "minutes",
            _ => "bpm",
        }
    }

    /// Whether it's a heart rate.
    pub fn bpm(self) -> bool {
        !matches!(self, Metric::Level | Metric::Levels | Metric::Time)
    }

    /// Where `r` goes up the chart, `None` when it has no such thing: no
    /// level, or no heart rate. `hard` is its hard parts' average, for
    /// interval training.
    pub fn of(self, r: &TestResult, hard: Option<u32>) -> Option<f64> {
        let e = &r.entry;
        let intervals = e.p.intervals().is_some();
        let bpm = match self {
            Metric::Level => return (!intervals).then(|| e.level_position()),
            Metric::Levels => return Some(f64::from(e.levels_done())),
            Metric::Time => return (e.dur > 0).then(|| f64::from(e.dur) / 60.0),
            Metric::Hard if intervals => hard.unwrap_or(0),
            Metric::Average | Metric::Hard => e.avg,
            Metric::Max => e.max,
        };
        (bpm > 0).then_some(f64::from(bpm))
    }
}

/// A course's results on one speed progression over time, oldest first:
/// (when, Unix s; how far up the chart, as its [`Metric`] has it).
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub m: u32,
    pub p: Prog,
    /// Its treadmill setting, as a test type has it (`link::tm_kind`; 0
    /// between two lines).
    pub tm: u32,
    pub points: Vec<(i64, f64)>,
    /// Each point's result, by its log's file name.
    pub files: Vec<String>,
    /// Its dots' colour ([`kind_colors`]).
    pub color: Color32,
}

impl Series {
    /// Its test type.
    pub fn kind(&self) -> Kind {
        (self.m, self.p, self.tm)
    }
}

/// The progress chart's lines: one for each course and speed progression
/// that has results (results compare only with results of the same course
/// and speeds), 20 m first, then 15 m, then the other courses, shortest
/// first; on each the standard speeds first, then the other presets (in
/// the order Settings shows them, by speed: [`Prog`]'s order), then custom
/// speeds; each line oldest first. `results` are all there are, which the
/// colours go by ([`kind_colors`]): leave out lines after, not results.
/// Up by level ([`Metric::Level`]).
pub fn progress_series(results: &[TestResult]) -> Vec<Series> {
    progress_series_by(results, |r| Metric::Level.of(r, None))
}

/// [`progress_series`] with each result as far up as `value` says, and
/// those it has none for left out; interval training's line last.
pub fn progress_series_by(
    results: &[TestResult],
    value: impl Fn(&TestResult) -> Option<f64>,
) -> Vec<Series> {
    let mut keys = kind_colors(results);
    keys.sort_by_key(|&(k, _)| kind_order(k));
    keys.into_iter()
        .filter_map(|((m, p, tm), color)| {
            let mut dots: Vec<((i64, f64), String)> = results
                .iter()
                .filter(|r| r.entry.kind() == (m, p, tm))
                .filter_map(|r| {
                    let at = (r.entry.t.div_euclid(1000), value(r)?);
                    Some((at, r.entry.f.clone()))
                })
                .collect();
            dots.sort_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let (points, files) = dots.into_iter().unzip();
            let s = Series {
                m,
                p,
                tm,
                points,
                files,
                color,
            };
            (!s.points.is_empty()).then_some(s)
        })
        .collect()
}

/// What a time axis over `range` minutes goes up in: single minutes, or fives
/// over more than ten.
fn minutes_step(range: f64) -> f64 {
    if range > 10.0 { 5.0 } else { 1.0 }
}

/// The progress chart's scale: from the first result to the last (a day
/// either side when they're on one day), and the levels widened to whole
/// ones with at least half a level of room above and below (never under
/// 0). Over `range` (Unix s, from and to), when there's one: across from
/// its start to its end, and up the levels of the results in it alone. Up
/// by a heart rate, to tens with at least 5 bpm of room, and down far enough
/// for the start of the zone (of `zones`) its lowest dot is in.
pub fn progress_scale_in(
    series: &[Series],
    range: Option<(i64, i64)>,
    metric: Metric,
    zones: &[ZoneLine],
) -> Scale {
    let shown = |t: i64| range.is_none_or(|(a, b)| a <= t && t <= b);
    let all = || {
        series
            .iter()
            .flat_map(|s| s.points.iter())
            .filter(move |p| shown(p.0))
    };
    let (t0, t1) = match range {
        Some((a, b)) => (a as f64, b as f64),
        None => {
            let t0 = all().map(|p| p.0).min().unwrap_or(0) as f64;
            let t1 = all().map(|p| p.0).max().unwrap_or(0) as f64;
            if t1 - t0 < 86_400.0 {
                (t0 - 86_400.0, t1 + 86_400.0)
            } else {
                (t0, t1)
            }
        }
    };
    let ys = || all().map(|p| p.1).filter(|y| y.is_finite());
    let lo = ys().fold(f64::INFINITY, f64::min);
    let hi = ys().fold(f64::NEG_INFINITY, f64::max);
    let (lo, hi) = if lo <= hi { (lo, hi) } else { (0.0, 0.0) };
    let (y0, y1) = if metric.bpm() {
        let zone = zones.iter().map(|z| z.bpm).filter(|&b| b < lo);
        let zone = zone.fold(f64::NEG_INFINITY, f64::max);
        let under = if zone.is_finite() { zone - 1.0 } else { lo };
        nice_range((lo - 5.0).min(under).max(0.0), hi + 5.0, 10.0)
    } else if metric == Metric::Time {
        nice_range((lo - 0.5).max(0.0), hi + 0.5, minutes_step(hi - lo))
    } else {
        nice_range((lo - 0.5).max(0.0), hi + 0.5, 1.0)
    };
    Scale {
        x0: t0,
        x1: t1,
        y0,
        y1,
    }
}

/// The heart rate as runs of readings to join with a line: a gap of more
/// than `gap_s` seconds (readings left out as low-confidence, or none
/// read) starts a new one.
pub fn hr_segments(hr: &[(f64, f64)], gap_s: f64) -> Vec<Vec<(f64, f64)>> {
    let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
    for &p in hr {
        match out.last_mut() {
            Some(run) if run.last().is_some_and(|q| p.0 - q.0 <= gap_s) => run.push(p),
            _ => out.push(vec![p]),
        }
    }
    out
}

/// The heart rate chart's scale: the whole test across (to `end_s`, or the
/// last reading), and the readings widened to twenties. Whatever it's
/// given, it stays finite and inside what a test can be
/// ([`beeplog::LONGEST_TEST_S`], [`beeplog::HIGHEST_BPM`]), so drawing it
/// is a few lines and labels, never millions.
pub fn hr_scale(hr: &[(f64, f64)], end_s: f64) -> Scale {
    let sane = |t: f64| {
        if t.is_finite() {
            t.clamp(0.0, beeplog::LONGEST_TEST_S)
        } else {
            0.0
        }
    };
    let last = hr.iter().map(|p| sane(p.0)).fold(0.0, f64::max);
    let bpm = || {
        hr.iter()
            .map(|p| p.1)
            .filter(|b| b.is_finite())
            .map(|b| b.clamp(0.0, beeplog::HIGHEST_BPM))
    };
    let lo = bpm().fold(f64::INFINITY, f64::min);
    let hi = bpm().fold(f64::NEG_INFINITY, f64::max);
    let (y0, y1) = if lo.is_finite() {
        nice_range(lo - 5.0, hi + 5.0, 20.0)
    } else {
        (60.0, 200.0)
    };
    Scale {
        x0: 0.0,
        x1: sane(end_s).max(last).max(1.0),
        y0,
        y1,
    }
}

/// Room for the axes' labels (at the phone's text size): left of the plot,
/// under it, and over it.
fn margins() -> (f32, f32, f32) {
    let s = super::text_scale();
    (30.0 * s, 18.0 * s, 16.0 * s)
}

fn grid_color(ui: &egui::Ui) -> Color32 {
    ui.visuals().widgets.noninteractive.bg_stroke.color
}

/// The most lines [`grid_lines`] gives.
pub const MOST_LINES: usize = 10;

/// Where the y axis's lines go: at each `step` from `scale.y0` to
/// `scale.y1`, at most [`MOST_LINES`], and none for a scale or step that
/// isn't a finite number.
pub fn grid_lines(scale: &Scale, step: f64) -> Vec<f64> {
    let (y0, y1) = (scale.y0, scale.y1);
    if !(y0.is_finite() && y1.is_finite() && step.is_finite() && step > 0.0) || y1 < y0 {
        return Vec::new();
    }
    let n = ((y1 - y0) / step + 1e-9)
        .floor()
        .min(MOST_LINES as f64 - 1.0) as usize
        + 1;
    (0..n).map(|i| y0 + i as f64 * step).collect()
}

/// The y axis: a line and a number at each of [`grid_lines`]. With `zones`,
/// whose own lines and numbers are on the chart ([`zone_lines`]), only the
/// numbers, and only those clear of the zones'.
fn y_grid(ui: &egui::Ui, plot: Rect, scale: &Scale, step: f64, zones: &[&ZoneLine]) {
    let painter = ui.painter();
    let font = TextStyle::Small.resolve(ui.style());
    let weak = ui.visuals().weak_text_color();
    let row = ui.text_style_height(&TextStyle::Small);
    for y in grid_lines(scale, step) {
        let p = scale.at(plot, scale.x0, y);
        let over = |z: &&ZoneLine| (scale.at(plot, scale.x0, z.bpm).y - p.y).abs() < row;
        if zones.iter().any(over) {
            continue;
        }
        if zones.is_empty() {
            painter.line_segment(
                [pos2(plot.left(), p.y), pos2(plot.right(), p.y)],
                Stroke::new(1.0_f32, grid_color(ui)),
            );
        }
        painter.text(
            pos2(plot.left() - 6.0, p.y),
            Align2::RIGHT_CENTER,
            format!("{y:.0}"),
            font.clone(),
            weak,
        );
    }
}

/// The y axis's step: about four lines whatever the range (`base` for a
/// range that isn't a finite number).
pub fn y_step(scale: &Scale, base: f64) -> f64 {
    let range = scale.y1 - scale.y0;
    let mut step = base;
    if !(range.is_finite() && base.is_finite() && base > 0.0) {
        return base;
    }
    while range / step > 5.0 {
        step *= 2.0;
    }
    step
}

/// The minutes the heart rate chart labels along its bottom, for a test
/// `end_s` long drawn `px_per_s` points a second, with labels as wide as
/// `width` says ("14:00", Small): every 1, 2, 5, 10, 15, 30 or 60 minutes,
/// the first of those that leaves room between labels (the first, "0:00",
/// sits right of its mark, the rest centred on theirs). At most
/// [`MOST_LINES`] + 1 of them, whatever it's given.
pub fn minute_marks(end_s: f64, px_per_s: f64, width: impl Fn(i64) -> f32) -> Vec<i64> {
    if !(end_s.is_finite() && px_per_s.is_finite() && px_per_s > 0.0) {
        return vec![0];
    }
    let minutes = (end_s.clamp(0.0, beeplog::LONGEST_TEST_S) / 60.0).floor() as i64;
    let widest = (0..=minutes.min(9))
        .chain([minutes])
        .map(&width)
        .fold(0.0_f32, f32::max) as f64;
    let first = width(0) as f64;
    let room = (widest + 8.0).max(first + widest / 2.0 + 8.0);
    let every = [1, 2, 5, 10, 15, 30, 60]
        .into_iter()
        .find(|e| *e as f64 * 60.0 * px_per_s >= room)
        .unwrap_or(60)
        .max((minutes + MOST_LINES as i64 - 1) / MOST_LINES as i64);
    (0..=minutes).step_by(every as usize).collect()
}

/// What the progress chart says under its ends: the first result's date
/// at the left (from `first.1`, `first.2` wide) and the last's at the right
/// (to `last.1`). One date, centred between them, when they say the same;
/// and one line, "27 Nov – 28 Nov", when the two would run into each
/// other. (text, x, how it's aligned on x.)
pub fn date_labels(
    first: (String, f32, f32),
    last: (String, f32, f32),
) -> Vec<(String, f32, Align2)> {
    let (a, xa, wa) = first;
    let (b, xb, wb) = last;
    let mid = (xa + xb) / 2.0;
    if a == b {
        vec![(a, mid, Align2::CENTER_TOP)]
    } else if xa + wa + 8.0 > xb - wb {
        vec![(format!("{a} – {b}"), mid, Align2::CENTER_TOP)]
    } else {
        vec![(a, xa, Align2::LEFT_TOP), (b, xb, Align2::RIGHT_TOP)]
    }
}

/// The progress chart, `height` points high, the page's width; its
/// response, which a tap on it opens it on a page of its own with.
pub fn progress(
    ui: &mut egui::Ui,
    series: &[Series],
    height: f32,
    metric: Metric,
    zones: &[ZoneLine],
) -> egui::Response {
    progress_in(ui, series, height, None, &[], metric, zones).0
}

/// How near a tap must be to a dot to pick it, in points.
pub const PICK_RADIUS: f32 = 24.0;

/// The dot nearest `at`, of those at `dots`, when it's within `radius`.
pub fn nearest(dots: &[Pos2], at: Pos2, radius: f32) -> Option<usize> {
    dots.iter()
        .enumerate()
        .map(|(i, d)| (i, d.distance(at)))
        .filter(|&(_, d)| d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// A dot of the progress chart: one result, or several that would lie over
/// one another.
#[derive(Debug, Clone, PartialEq)]
pub struct Dot {
    /// Its middle.
    pub at: Pos2,
    /// Its results: which of the chart's lines each is on, and which of
    /// that line's points it is.
    pub results: Vec<(usize, usize)>,
}

impl Dot {
    /// Its radius: bigger the more results are in it, up to a point.
    pub fn radius(&self) -> f32 {
        match self.results.len() {
            0 | 1 => 4.0,
            2 => 6.0,
            3 => 7.0,
            _ => 8.0,
        }
    }

    /// Whether the middle of one is under the other.
    fn over(&self, other: &Dot) -> bool {
        self.at.distance(other.at) <= self.radius().max(other.radius())
    }

    /// Where its slice `i` starts, on its edge: from the bottom round
    /// clockwise, so of two slices the first is the left half.
    fn edge(&self, i: usize) -> Pos2 {
        self.on_edge(i as f32 / self.results.len() as f32)
    }

    fn on_edge(&self, turn: f32) -> Pos2 {
        let a = std::f32::consts::TAU * (0.25 + turn);
        self.at + self.radius() * Vec2::new(a.cos(), a.sin())
    }

    /// The slices whose start needs a line drawn: those of the same test
    /// type as the slice before, whose colour alone wouldn't tell them
    /// apart.
    pub fn splits(&self) -> Vec<usize> {
        let n = self.results.len();
        (0..n)
            .filter(|&i| n > 1 && self.results[i].0 == self.results[(i + n - 1) % n].0)
            .collect()
    }

    /// Draws it: a circle, or a slice in its colour for each result.
    fn paint(&self, painter: &egui::Painter, series: &[Series]) {
        let n = self.results.len();
        // A white edge: the darkest colours show in the dark theme, and dots
        // side by side keep apart.
        painter.circle_filled(self.at, self.radius() + 1.0, Color32::WHITE);
        painter.circle_filled(self.at, self.radius(), series[self.results[0].0].color);
        if n < 2 {
            return;
        }
        for (i, &(line, _)) in self.results.iter().enumerate() {
            const STEPS: usize = 12;
            let mut points = vec![self.at];
            points.extend(
                (0..=STEPS).map(|k| self.on_edge((i as f32 + k as f32 / STEPS as f32) / n as f32)),
            );
            painter.add(Shape::convex_polygon(
                points,
                series[line].color,
                Stroke::NONE,
            ));
        }
        for i in self.splits() {
            painter.line_segment(
                [self.at, self.edge(i)],
                Stroke::new(1.5_f32, Color32::WHITE),
            );
        }
    }
}

/// `dots` with those that lie over one another made one, in the middle of
/// its results, over and over until none do (one made of two is bigger,
/// and may reach a third); each one's results by line, oldest first. The
/// server's Graph does the same (`BeepWeb.Graph`).
pub fn together(mut dots: Vec<Dot>) -> Vec<Dot> {
    loop {
        let before = dots.len();
        let mut done: Vec<Dot> = Vec::with_capacity(before);
        for dot in dots {
            match done.iter_mut().find(|d| d.over(&dot)) {
                Some(d) => {
                    let share =
                        dot.results.len() as f32 / (dot.results.len() + d.results.len()) as f32;
                    d.at = d.at.lerp(dot.at, share);
                    d.results.extend(dot.results);
                }
                None => done.push(dot),
            }
        }
        dots = done;
        if dots.len() == before {
            break;
        }
    }
    for d in &mut dots {
        d.results.sort_unstable();
    }
    dots
}

/// The progress chart over `range` (Unix s, from and to; `None` for from
/// the first result to the last), `height` points high, the page's width,
/// with the dots of the results `picked` (their logs' file names) ringed.
/// By a heart rate, `zones` are where the heart rate zones begin, drawn as on
/// [`heart_rate`]'s.
/// Its response, and the results whose dot was tapped: one, or each of
/// those that share it.
pub fn progress_in(
    ui: &mut egui::Ui,
    series: &[Series],
    height: f32,
    range: Option<(i64, i64)>,
    picked: &[String],
    metric: Metric,
    zones: &[ZoneLine],
) -> (egui::Response, Option<Vec<String>>) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let zones = if metric.bpm() { zones } else { &[] };
    let scale = progress_scale_in(series, range, metric, zones);
    let zones = zones_shown(zones, &scale);
    let plot = Rect::from_min_max(
        rect.min + Vec2::new(margins().0, 8.0),
        rect.max - Vec2::new(zones_room(&zones), margins().1),
    );
    let shown = |t: i64| range.is_none_or(|(a, b)| a <= t && t <= b);
    // A line at each level (every 2, 4... when there are many), or each
    // 10 bpm.
    let step = match metric {
        Metric::Level | Metric::Levels => 1.0,
        Metric::Time => minutes_step(scale.y1 - scale.y0),
        _ => 10.0,
    };
    y_grid(ui, plot, &scale, y_step(&scale, step), &zones);
    zone_lines(ui, plot, &scale, &zones);
    let painter = ui.painter();
    let font = TextStyle::Small.resolve(ui.style());
    let weak = ui.visuals().weak_text_color();
    // The dates under its ends: the first and last results', or the
    // range's.
    let date = |t: f64| {
        crate::health::local(t as i64).map_or_else(String::new, |l| {
            format!(
                "{} {}",
                l.day,
                crate::health::MONTHS[(l.month as usize).clamp(1, 12) - 1]
            )
        })
    };
    let all: Vec<i64> = series
        .iter()
        .flat_map(|s| s.points.iter().map(|p| p.0))
        .filter(|&t| shown(t))
        .collect();
    let ends = match range {
        Some((a, b)) => Some((a, b)),
        None => all
            .iter()
            .min()
            .zip(all.iter().max())
            .map(|(&a, &b)| (a, b)),
    };
    if let Some((first, last)) = ends {
        let y = plot.bottom() + 3.0;
        let at = |t: i64| scale.at(plot, t as f64, scale.y0).x;
        let width = |text: &str| {
            painter
                .layout_no_wrap(text.to_owned(), font.clone(), weak)
                .size()
                .x
        };
        let (a, b) = (date(first as f64), date(last as f64));
        let (wa, wb) = (width(&a), width(&b));
        let labels = if first == last {
            vec![(a, at(first), Align2::CENTER_TOP)]
        } else {
            date_labels((a, at(first), wa), (b, at(last), wb))
        };
        for (text, x, align) in labels {
            painter.text(pos2(x, y), align, text, font.clone(), weak);
        }
    }
    // Dots alone: a line between them would say the score went up or down
    // in between, which no test says.
    let dots = together(
        series
            .iter()
            .enumerate()
            .flat_map(|(line, s)| s.points.iter().enumerate().map(move |(i, p)| (line, i, p)))
            .filter(|(_, _, p)| shown(p.0))
            .map(|(line, i, &(t, y))| Dot {
                at: scale.at(plot, t as f64, y),
                results: vec![(line, i)],
            })
            .collect(),
    );
    let file = |&(line, i): &(usize, usize)| &series[line].files[i];
    for d in &dots {
        d.paint(painter, series);
    }
    for d in &dots {
        if d.results.iter().any(|r| picked.contains(file(r))) {
            let ink = ui.visuals().text_color();
            painter.circle_stroke(d.at, d.radius() + 3.5, Stroke::new(1.5_f32, ink));
        }
    }
    let tapped = response
        .clicked()
        .then(|| response.interact_pointer_pos())
        .flatten()
        .and_then(|at| {
            let at_dots: Vec<Pos2> = dots.iter().map(|d| d.at).collect();
            nearest(&at_dots, at, PICK_RADIUS)
        })
        .map(|i| dots[i].results.iter().map(|r| file(r).clone()).collect());
    (response, tapped)
}

/// Heart rates: seconds into the test, and bpm.
pub type Readings<'a> = &'a [(f64, f64)];

/// The heart rate chart, `height` points high, the page's width: the
/// levels as bands with their numbers over them, and the readings as a
/// line, broken where there are none for a while. `zones` are where the
/// heart rate zones begin ([`ZoneLine`]; none without a maximum).
pub fn heart_rate(
    ui: &mut egui::Ui,
    hr: &[(f64, f64)],
    rows: &[LevelRow],
    end_s: f64,
    height: f32,
    zones: &[ZoneLine],
) {
    heart_rate_in(ui, (hr, &[]), rows, end_s, height, &|_| HEART, zones);
}

/// Where a heart rate zone begins: a dotted line across the heart rate
/// chart in the zone's colour, with its name at the right and its heart
/// rate at the left.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneLine {
    pub bpm: f64,
    /// "Z4".
    pub name: String,
    pub color: Color32,
}

impl ZoneLine {
    /// The first whole heart rate in the zone: what its line says.
    pub fn first_bpm(&self) -> u32 {
        self.bpm.ceil().max(0.0) as u32
    }
}

/// The dots of the zones' lines: how far apart, and their radius, points.
const ZONE_DOT_EVERY: f32 = 4.0;
const ZONE_DOT_R: f32 = 0.8;

/// Those of `zones` that are on the chart, which shows the heart rates the
/// test had and no others.
pub fn zones_shown<'a>(zones: &'a [ZoneLine], scale: &Scale) -> Vec<&'a ZoneLine> {
    zones
        .iter()
        .filter(|z| scale.y0 < z.bpm && z.bpm < scale.y1)
        .collect()
}

/// The room right of a chart: for the zones' names, when there are any.
fn zones_room(zones: &[&ZoneLine]) -> f32 {
    if zones.is_empty() {
        8.0
    } else {
        20.0 * super::text_scale() + 5.0
    }
}

/// The zones' lines across `plot`, each one's name right of it and the
/// heart rate it begins at left of it (both left out where they would run
/// into those under them).
fn zone_lines(ui: &egui::Ui, plot: Rect, scale: &Scale, zones: &[&ZoneLine]) {
    let font = TextStyle::Small.resolve(ui.style());
    let mut under = f32::INFINITY;
    for z in zones {
        let y = scale.at(plot, scale.x0, z.bpm).y;
        let n = (plot.width() / ZONE_DOT_EVERY) as usize;
        for i in 0..=n {
            let x = plot.left() + i as f32 * ZONE_DOT_EVERY;
            ui.painter().circle_filled(pos2(x, y), ZONE_DOT_R, z.color);
        }
        let name = ui
            .painter()
            .layout_no_wrap(z.name.clone(), font.clone(), z.color);
        let at = Align2::LEFT_CENTER.anchor_size(pos2(plot.right() + 5.0, y), name.size());
        if at.bottom() <= under {
            under = at.top();
            ui.painter().galley(at.min, name, z.color);
            ui.painter().text(
                pos2(plot.left() - 6.0, y),
                Align2::RIGHT_CENTER,
                z.first_bpm().to_string(),
                font.clone(),
                z.color,
            );
        }
    }
}

/// [`heart_rate`] with its line in `color`'s colour for the heart rate at
/// each part of it (the Test page's: the zones' colours, and no `zones`),
/// and after it, faded, `aside`: the heart rate while the test is paused.
pub fn heart_rate_in(
    ui: &mut egui::Ui,
    (hr, aside): (Readings<'_>, Readings<'_>),
    rows: &[LevelRow],
    end_s: f64,
    height: f32,
    color: &dyn Fn(f64) -> Color32,
    zones: &[ZoneLine],
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let scale = hr_scale(&[hr, aside].concat(), end_s);
    let zones = zones_shown(zones, &scale);
    let plot = Rect::from_min_max(
        rect.min + Vec2::new(margins().0, margins().2),
        rect.max - Vec2::new(zones_room(&zones), margins().1),
    );
    let font = TextStyle::Small.resolve(ui.style());
    let weak = ui.visuals().weak_text_color();
    // Every other level shaded, its number over it where there's room.
    let band = ui.visuals().text_color().gamma_multiply(0.06);
    let mut last_label = f32::NEG_INFINITY;
    for (i, row) in rows.iter().enumerate() {
        let a = scale.at(plot, row.start_s, scale.y1);
        let b = scale.at(plot, row.end_s, scale.y0);
        // (In interval training, the easy parts.)
        let shaded = row
            .recovery
            .map_or(i % 2 == 1, |easy| easy || row.is_warm_up());
        if shaded {
            ui.painter()
                .rect_filled(Rect::from_min_max(a, b), 0.0, band);
        }
        let mid = (a.x + b.x) / 2.0;
        // In interval training, over its hard part alone.
        let recovery = row.recovery == Some(true);
        let text = if recovery {
            String::new()
        } else if row.is_warm_up() {
            "Warm-up".to_string()
        } else {
            row.level.to_string()
        };
        let w = 7.0 * super::text_scale() * text.len() as f32;
        // (Words only where the band has room for them.)
        let fits = !row.is_warm_up() || w <= b.x - a.x;
        if !recovery && fits && mid - w / 2.0 >= last_label + 4.0 && mid + w / 2.0 <= rect.right() {
            ui.painter().text(
                pos2(mid, plot.top() - 2.0),
                Align2::CENTER_BOTTOM,
                text,
                font.clone(),
                weak,
            );
            last_label = mid + w / 2.0;
        }
    }
    // The zones' lines are the only ones across it, where there are any.
    y_grid(ui, plot, &scale, y_step(&scale, 20.0), &zones);
    zone_lines(ui, plot, &scale, &zones);
    // Minutes along the bottom, as many as fit.
    let width = |m: i64| {
        ui.painter()
            .layout_no_wrap(format!("{m}:00"), font.clone(), weak)
            .size()
            .x
    };
    let px_per_s = f64::from(plot.width()) / (scale.x1 - scale.x0);
    let mut last_right = f32::NEG_INFINITY;
    for m in minute_marks(scale.x1, px_per_s, width) {
        let x = scale.at(plot, m as f64 * 60.0, scale.y0).x;
        let w = width(m);
        let (align, left) = if m == 0 {
            (Align2::LEFT_TOP, x)
        } else {
            (Align2::CENTER_TOP, x - w / 2.0)
        };
        if left >= last_right + 4.0 && left + w <= rect.right() {
            ui.painter().text(
                pos2(x, plot.bottom() + 3.0),
                align,
                format!("{m}:00"),
                font.clone(),
                weak,
            );
            last_right = left + w;
        }
    }
    hr_line(ui.painter(), plot, &scale, hr, color);
    // (From the last reading before the pause, where that's close.)
    let rest: Vec<(f64, f64)> = hr.last().into_iter().chain(aside).copied().collect();
    if !aside.is_empty() {
        hr_line(ui.painter(), plot, &scale, &rest, &|bpm| {
            color(bpm).gamma_multiply(ASIDE_INK)
        });
    }
}

/// How strong the line of a pause is, of its colour.
const ASIDE_INK: f32 = 0.45;

/// The heart rate `hr` as a line in `color`'s colours, broken where there
/// are no readings for a while.
fn hr_line(
    painter: &egui::Painter,
    plot: Rect,
    scale: &Scale,
    hr: &[(f64, f64)],
    color: &dyn Fn(f64) -> Color32,
) {
    for run in hr_segments(hr, 5.0) {
        let points: Vec<Pos2> = run.iter().map(|&(t, bpm)| scale.at(plot, t, bpm)).collect();
        if points.len() == 1 {
            painter.circle_filled(points[0], 1.5, color(run[0].1));
            continue;
        }
        // One line for each stretch in one colour (all of it, when the
        // colour is the same throughout), joined at the reading between
        // them.
        let mut from = 0;
        let mut ink = color((run[0].1 + run[1].1) / 2.0);
        for i in 1..run.len() {
            let next = (i + 1 < run.len()).then(|| color((run[i].1 + run[i + 1].1) / 2.0));
            if next != Some(ink) {
                painter.add(Shape::line(
                    points[from..=i].to_vec(),
                    Stroke::new(2.0_f32, ink),
                ));
                from = i;
                ink = next.unwrap_or(ink);
            }
        }
    }
}

/// A key under a chart: a dot in each colour (as the chart's results)
/// and what it is.
pub fn legend(ui: &mut egui::Ui, items: &[(Color32, String)]) {
    ui.scope(|ui| legend_lines(ui, items));
}

/// The key for a progress chart: each series' colour and test type.
pub fn series_legend(ui: &mut egui::Ui, series: &[Series]) {
    let items: Vec<_> = series
        .iter()
        .map(|s| (s.color, kind_label(s.kind())))
        .collect();
    legend(ui, &items);
}

fn legend_lines(ui: &mut egui::Ui, items: &[(Color32, String)]) {
    const SWATCH: f32 = 10.0;
    const GAP: f32 = 6.0;
    // Its lines a line apart (a row is a touch's height at the least).
    ui.spacing_mut().interact_size.y = 0.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(14.0, 4.0);
        let row = ui.max_rect().width();
        for (color, text) in items {
            // Each item is one widget, its colour and its words, so a
            // line that runs out moves the whole of it to the next one
            // (cut short only if it's wider than a line by itself).
            let galley = egui::WidgetText::from(egui::RichText::new(text).small()).into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                (row - SWATCH - GAP).max(0.0),
                TextStyle::Small,
            );
            let size = Vec2::new(SWATCH + GAP + galley.size().x, galley.size().y.max(14.0));
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text.as_str())
            });
            let y = rect.center().y;
            ui.painter()
                .circle_filled(pos2(rect.left() + SWATCH / 2.0, y), 4.0, *color);
            let at = pos2(rect.left() + SWATCH + GAP, y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, ui.visuals().text_color());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Entry, LogState};

    fn result(t_s: i64, m: u32, l: u32, s: u32) -> TestResult {
        on(t_s, m, 0, l, s)
    }

    /// A result on speed progression `p`.
    fn on(t_s: i64, m: u32, p: u32, l: u32, s: u32) -> TestResult {
        TestResult {
            entry: Entry {
                f: format!("beeptest.{t_s}.csv"),
                t: t_s * 1000,
                m,
                p: Prog::Preset(p),
                l,
                s,
                d: 0,
                dur: 0,
                max: 0,
                avg: 0,
                late: None,
                tm: 0,
            },
            log: LogState::Complete,
            edited: None,
            note: String::new(),
        }
    }

    #[test]
    fn the_scale_puts_the_range_on_the_rect_bottom_up() {
        let rect = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 220.0));
        let s = Scale {
            x0: 0.0,
            x1: 10.0,
            y0: 100.0,
            y1: 200.0,
        };
        assert_eq!(s.at(rect, 0.0, 100.0), pos2(10.0, 220.0));
        assert_eq!(s.at(rect, 10.0, 200.0), pos2(110.0, 20.0));
        assert_eq!(s.at(rect, 5.0, 150.0), pos2(60.0, 120.0));
        // Outside the range stays on the chart.
        assert_eq!(s.at(rect, -5.0, 900.0), pos2(10.0, 20.0));
        // A range with no width: the middle.
        let flat = Scale { x1: 0.0, ..s };
        assert_eq!(flat.at(rect, 3.0, 100.0).x, 60.0);
    }

    #[test]
    fn ranges_widen_to_round_numbers() {
        assert_eq!(nice_range(37.0, 81.0, 10.0), (30.0, 90.0));
        assert_eq!(nice_range(40.0, 40.0, 10.0), (40.0, 50.0));
        assert_eq!(nice_range(92.0, 187.0, 20.0), (80.0, 200.0));
    }

    #[test]
    fn progress_is_a_line_a_course_oldest_first() {
        let results = vec![
            result(3_000_000, 20, 9, 4),
            result(2_000_000, 15, 6, 2),
            result(1_000_000, 20, 8, 1),
        ];
        let series = progress_series(&results);
        assert_eq!(series.len(), 2);
        assert_eq!(series[0].m, 20);
        // Up the level axis: 8.1 and 9.4, each level 11 shuttles on 20 m.
        assert_eq!(
            series[0].points,
            vec![(1_000_000, 8.0 + 1.0 / 11.0), (3_000_000, 9.0 + 4.0 / 11.0)]
        );
        assert_eq!(series[1].m, 15);
        assert_eq!(series[1].points.len(), 1);
        assert!(progress_series(&results[1..2]).iter().all(|s| s.m == 15));

        let scale = progress_scale_in(&series, None, Metric::Level, &[]);
        assert_eq!((scale.x0, scale.x1), (1_000_000.0, 3_000_000.0));
        // Every point is on the chart, on round lines.
        for s in &series {
            for &(_, y) in &s.points {
                assert!(scale.y0 < y && y < scale.y1);
            }
        }
        // Whole levels, from 15 m's 6.2 to 20 m's 9.4.
        assert_eq!((scale.y0, scale.y1), (5.0, 10.0));
    }

    #[test]
    fn progress_is_a_line_a_course_and_speed_progression() {
        let results = vec![
            on(6_000_000, 20, 2, 9, 4),
            on(5_000_000, 15, 1, 7, 1),
            on(4_000_000, 20, 0, 9, 4),
            on(3_000_000, 20, 2, 8, 1),
            on(2_000_000, 15, 0, 6, 2),
        ];
        let series = progress_series(&results);
        let lines: Vec<(u32, Prog, usize)> =
            series.iter().map(|s| (s.m, s.p, s.points.len())).collect();
        let pr = Prog::Preset;
        assert_eq!(
            lines,
            vec![
                (20, pr(0), 1),
                (20, pr(2), 2),
                (15, pr(0), 1),
                (15, pr(1), 1)
            ]
        );
        // Each on its own tables: 9.4 is 4 of level 9's 11 shuttles on the
        // standard speeds and on 8.5, 9.5, 10.0... (node, lib.js); 7.1 on
        // 15 m's 8.0, 8.5, 9.0... one of 13.
        assert_eq!(series[0].points, vec![(4_000_000, 9.0 + 4.0 / 11.0)]);
        assert_eq!(series[1].points[1], (6_000_000, 9.0 + 4.0 / 11.0));
        assert_eq!(series[3].points, vec![(5_000_000, 7.0 + 1.0 / 13.0)]);
        // Each line its own colour, and its own words in the key.
        let colors: Vec<Color32> = series.iter().map(|s| s.color).collect();
        for (i, c) in colors.iter().enumerate() {
            assert!(!colors[..i].contains(c), "{colors:?}");
        }
        assert_eq!(series_label(20, Prog::STANDARD), "20 m");
        assert_eq!(series_label(15, pr(2)), "15 m, 8.5, 9.5, 10.0... kmh");
        // Any other course and custom speeds: lines of their own, after.
        let custom = Prog::custom(8.5, 0.25).unwrap();
        let mut more = results.clone();
        for (t, m, p) in [
            (7_000_000, 18, custom),
            (8_000_000, 18, pr(0)),
            (9_000_000, 20, custom),
        ] {
            let mut r = on(t, m, 0, 5, 1);
            r.entry.p = p;
            more.push(r);
        }
        let keys: Vec<(u32, Prog)> = progress_series(&more).iter().map(|s| (s.m, s.p)).collect();
        assert_eq!(
            keys,
            vec![
                (20, pr(0)),
                (20, pr(2)),
                (20, custom),
                (15, pr(0)),
                (15, pr(1)),
                (18, pr(0)),
                (18, custom)
            ]
        );
        assert_eq!(series_label(18, custom), "18 m, 8.5, 8.75, 9.0... kmh");
        // The police test: a line of its own, after the 15 m presets.
        let mut r = on(10_000_000, 15, 0, 5, 4);
        r.entry.p = Prog::POLICE;
        more.push(r);
        let series = progress_series(&more);
        let police = series.iter().position(|s| s.p.is_police()).unwrap();
        assert_eq!((series[police].m, series[police].points.len()), (15, 1));
        assert_eq!(series[police - 1].p, pr(1), "after 15 m on the presets");
        // 5.4: four of the police test's level 5's shuttles.
        let n5 = crate::tables::POLICE_TABLE[4].0;
        assert_eq!(
            series[police].points,
            vec![(10_000_000, 5.0 + 4.0 / f64::from(n5))]
        );
        assert_eq!(series_label(15, Prog::POLICE), "15 m, UK police test");
        // 8.5, 9.0, 9.5... (4): its own line and colour, shown before 8.5,
        // 9.5, 10.0... (2), as Settings has them, and counted on its own
        // tables (9.4 is 4 of level 9's 11 shuttles on 20 m).
        let mut r = on(11_000_000, 20, 0, 9, 4);
        r.entry.p = pr(4);
        more.push(r);
        let series = progress_series(&more);
        let keys: Vec<(u32, Prog)> = series.iter().map(|s| (s.m, s.p)).collect();
        assert_eq!(
            &keys[..4],
            [(20, pr(0)), (20, pr(4)), (20, pr(2)), (20, custom)]
        );
        assert_eq!(series[1].points, vec![(11_000_000, 9.0 + 4.0 / 11.0)]);
        assert_eq!(series_label(20, pr(4)), "20 m, 8.5, 9.0, 9.5... kmh");
    }

    // The same types and colours as the server's (`test_type_test.exs`,
    // "each type has its own colour").
    #[test]
    fn each_type_has_its_own_colour() {
        let of = |t: i64, (m, p, tm): Kind| {
            let mut r = on(t, m, 0, 5, 1);
            r.entry.p = p;
            r.entry.tm = tm;
            r
        };
        let std = Prog::STANDARD;
        let alternating = std.with_alt(Some(crate::tables::Alt::default()));
        let kinds: [Kind; 7] = [
            (20, std, 7),
            (15, Prog::POLICE, 0),
            (20, std, 0),
            (15, Prog::Preset(5), 0),
            (20, std, 7),
            (20, alternating, 0),
            (15, std, 0),
        ];
        let mut results: Vec<TestResult> = (1..).zip(kinds).map(|(t, k)| of(t, k)).collect();
        // However they're listed, they go by when they were run.
        results.reverse();
        let colors = kind_colors(&results);
        assert_eq!(
            colors,
            [
                ((20, std, 7), PALETTE[3]),
                ((15, Prog::POLICE, 0), PALETTE[2]),
                ((20, std, 0), PALETTE[0]),
                ((15, Prog::Preset(5), 0), PALETTE[4]),
                ((20, alternating, 0), PALETTE[5]),
                ((15, std, 0), PALETTE[1]),
            ]
        );
        // A type run later leaves the others as they were.
        results.push(of(100, (25, std, 0)));
        assert_eq!(kind_colors(&results)[..6], colors);
        assert_eq!(kind_colors(&results)[6].1, PALETTE[6]);
        // Ten types, ten colours, none the heart rate's; then they go round
        // again, the first three last.
        let many: Vec<TestResult> = (0..12).map(|i| of(i, (30 + i as u32, std, 0))).collect();
        let colors: Vec<Color32> = kind_colors(&many).iter().map(|k| k.1).collect();
        for (i, c) in colors[..10].iter().enumerate() {
            assert!(!colors[..i].contains(c) && *c != HEART, "{colors:?}");
        }
        assert_eq!(colors[10], PALETTE[3]);
    }

    #[test]
    fn dots_over_one_another_are_one_with_a_slice_each() {
        let dot = |x: f32, line: usize, i: usize| Dot {
            at: pos2(x, 10.0),
            results: vec![(line, i)],
        };
        // Apart, or only touching: each its own.
        let apart = vec![dot(10.0, 0, 0), dot(17.0, 0, 1)];
        assert_eq!(together(apart.clone()), apart);
        assert!(apart[0].splits().is_empty());
        // The same type: one bigger dot, with a line from edge to edge.
        let two = together(vec![dot(10.0, 0, 0), dot(12.0, 0, 1)]);
        assert_eq!(two.len(), 1);
        assert_eq!((two[0].at, two[0].results.len()), (pos2(11.0, 10.0), 2));
        assert!(two[0].radius() > apart[0].radius());
        assert_eq!(two[0].splits(), [0, 1]);
        assert!(two[0].edge(0).distance(pos2(11.0, 16.0)) < 0.01);
        assert!(two[0].edge(1).distance(pos2(11.0, 4.0)) < 0.01);
        // Two types: no line. Two of one and one of another: a line between
        // the two, whichever way they came.
        assert!(
            together(vec![dot(10.0, 1, 0), dot(12.0, 0, 0)])[0]
                .splits()
                .is_empty()
        );
        let three = together(vec![dot(10.0, 0, 0), dot(11.0, 1, 0), dot(12.0, 0, 1)]);
        assert_eq!(three[0].results, [(0, 0), (0, 1), (1, 0)]);
        assert_eq!(three[0].splits(), [1]);
        // One that a bigger dot reaches joins it: 4.5 from the two's middle.
        let reached = together(vec![dot(10.0, 0, 0), dot(12.0, 0, 1), dot(15.5, 0, 2)]);
        assert_eq!(reached.len(), 1);
        assert_eq!(reached[0].splits(), [0, 1, 2]);
    }

    #[test]
    fn a_tap_picks_the_nearest_dot_near_enough() {
        let dots = [pos2(10.0, 10.0), pos2(40.0, 10.0), pos2(100.0, 100.0)];
        assert_eq!(nearest(&dots, pos2(22.0, 10.0), PICK_RADIUS), Some(0));
        assert_eq!(nearest(&dots, pos2(28.0, 12.0), PICK_RADIUS), Some(1));
        assert_eq!(nearest(&dots, pos2(70.0, 60.0), PICK_RADIUS), None);
        assert_eq!(nearest(&[], pos2(0.0, 0.0), PICK_RADIUS), None);
    }

    #[test]
    fn a_range_spans_the_chart_and_its_results_set_the_levels() {
        let results = vec![
            result(1_000_000, 20, 4, 1),
            result(5_000_000, 20, 8, 1),
            result(6_000_000, 20, 9, 4),
        ];
        let series = progress_series(&results);
        assert_eq!(
            series[0].files,
            [
                "beeptest.1000000.csv",
                "beeptest.5000000.csv",
                "beeptest.6000000.csv"
            ]
        );
        // From the range's start to its end, up the levels of the two in
        // it (8.1 and 9.4), not the 4.1 before it.
        let s = progress_scale_in(&series, Some((4_000_000, 7_000_000)), Metric::Level, &[]);
        assert_eq!((s.x0, s.x1), (4_000_000.0, 7_000_000.0));
        assert_eq!((s.y0, s.y1), (7.0, 10.0));
        let all = progress_scale_in(&series, None, Metric::Level, &[]);
        assert_eq!((all.y0, all.y1), (3.0, 10.0));
    }

    #[test]
    fn heart_rates_are_plotted_for_every_type_that_has_them() {
        let with = |mut r: TestResult, avg: u32, max: u32| {
            (r.entry.avg, r.entry.max) = (avg, max);
            r
        };
        let mut session = with(result(3_000_000, 20, 4, 1), 151, 184);
        session.entry.p = Prog::parse_text("i4x240x180x600").unwrap();
        let results = vec![
            session,
            with(result(2_000_000, 15, 6, 2), 168, 190),
            // None read: run on the phone alone.
            result(1_000_000, 20, 8, 1),
        ];
        let by = |m: Metric, hard| {
            progress_series_by(&results, |r| m.of(r, hard))
                .iter()
                .map(|s| (s.kind(), s.points[0].1))
                .collect::<Vec<_>>()
        };
        let m15 = (15, Prog::STANDARD, 0);
        assert_eq!(
            by(Metric::Average, None),
            [(m15, 168.0), (INTERVALS, 151.0)]
        );
        assert_eq!(by(Metric::Max, None), [(m15, 190.0), (INTERVALS, 184.0)]);
        // The hard parts' own average, and a beep test's all of it; a
        // session whose log isn't here yet has none.
        assert_eq!(
            by(Metric::Hard, Some(171)),
            [(m15, 168.0), (INTERVALS, 171.0)]
        );
        assert_eq!(by(Metric::Hard, None), [(m15, 168.0)]);
        // By levels completed, everything: 4.1 of intervals is four, 6.2 five
        // levels and 8.1 seven.
        assert_eq!(
            by(Metric::Levels, None),
            [((20, Prog::STANDARD, 0), 7.0), (m15, 5.0), (INTERVALS, 4.0)]
        );
        // By time, in minutes, in fives when they're far apart.
        let mut timed = results.clone();
        (timed[0].entry.dur, timed[1].entry.dur, timed[2].entry.dur) = (2280, 450, 0);
        let series = progress_series_by(&timed, |r| Metric::Time.of(r, None));
        let at: Vec<f64> = series.iter().map(|s| s.points[0].1).collect();
        assert_eq!(at, [7.5, 38.0]);
        let scale = progress_scale_in(&series, None, Metric::Time, &[]);
        assert_eq!((scale.y0, scale.y1), (5.0, 40.0));
        let scale = progress_scale_in(&series[..1], None, Metric::Time, &[]);
        assert_eq!((scale.y0, scale.y1), (7.0, 8.0));
        // By level, no interval training.
        let levels = by(Metric::Level, Some(171));
        assert_eq!(levels.len(), 2);
        assert!(levels.iter().all(|l| l.0 != INTERVALS));
        // Its own colour, and last.
        assert_eq!(
            kind_colors(&results).last(),
            Some(&(INTERVALS, INTERVALS_COLOR))
        );
        assert!(!PALETTE.contains(&INTERVALS_COLOR));

        // Up in tens, with room.
        let series = progress_series_by(&results, |r| Metric::Average.of(r, None));
        let scale = progress_scale_in(&series, None, Metric::Average, &[]);
        assert_eq!((scale.y0, scale.y1), (140.0, 180.0));
        // With the zones, down to where the lowest's begins (Z3, 133).
        let zones: Vec<ZoneLine> = [(2, 113.0), (3, 132.1), (4, 151.1), (5, 170.1)]
            .map(|(z, bpm)| ZoneLine {
                bpm,
                name: format!("Z{z}"),
                color: HEART,
            })
            .into();
        let scale = progress_scale_in(&series, None, Metric::Average, &zones);
        assert_eq!((scale.y0, scale.y1), (130.0, 180.0));
        let on: Vec<&str> = zones_shown(&zones, &scale)
            .iter()
            .map(|z| z.name.as_str())
            .collect();
        assert_eq!(on, ["Z3", "Z4", "Z5"]);
    }

    #[test]
    fn one_day_of_results_still_spreads_across() {
        let series = progress_series(&[result(5_000_000, 20, 5, 1)]);
        let scale = progress_scale_in(&series, None, Metric::Level, &[]);
        assert_eq!(scale.x1 - scale.x0, 2.0 * 86_400.0);
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0));
        assert_eq!(scale.at(rect, 5_000_000.0, scale.y0).x, 50.0);
    }

    #[test]
    fn the_zones_lines_are_those_the_test_reached() {
        let zones: Vec<ZoneLine> = [100.0, 120.0, 140.0, 160.0, 180.0]
            .into_iter()
            .enumerate()
            .map(|(i, bpm)| ZoneLine {
                bpm,
                name: format!("Z{}", i + 1),
                color: HEART,
            })
            .collect();
        let shown = |lo: f64, hi: f64| {
            let scale = hr_scale(&[(0.0, lo), (1.0, hi)], 60.0);
            zones_shown(&zones, &scale)
                .iter()
                .map(|z| z.name.clone())
                .collect::<Vec<_>>()
        };
        // 80 to 200: all five. 120 to 160: not the two along its edges.
        assert_eq!(shown(90.0, 185.0), ["Z1", "Z2", "Z3", "Z4", "Z5"]);
        assert_eq!(shown(126.0, 150.0), ["Z3"]);
        assert!(shown(60.0, 70.0).is_empty());
        // A line says the first whole rate in its zone.
        let first = |bpm: f64| {
            ZoneLine {
                bpm,
                ..zones[0].clone()
            }
            .first_bpm()
        };
        assert_eq!((first(94.05), first(99.0)), (95, 99));
    }

    #[test]
    fn heart_rate_breaks_where_readings_stop() {
        let hr = [
            (0.0, 90.0),
            (1.0, 92.0),
            (2.0, 95.0),
            (12.0, 120.0),
            (13.0, 121.0),
        ];
        let runs = hr_segments(&hr, 5.0);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].len(), 3);
        assert_eq!(runs[1], vec![(12.0, 120.0), (13.0, 121.0)]);
        assert!(hr_segments(&[], 5.0).is_empty());

        let s = hr_scale(&hr, 200.0);
        assert_eq!((s.x0, s.x1), (0.0, 200.0));
        assert_eq!((s.y0, s.y1), (80.0, 140.0));
        // No end: as far as the readings go. No readings: a resting range.
        assert_eq!(hr_scale(&hr, 0.0).x1, 13.0);
        let none = hr_scale(&[], 0.0);
        assert_eq!((none.y0, none.y1, none.x1), (60.0, 200.0, 1.0));
    }

    #[test]
    fn a_log_with_numbers_no_test_has_still_draws_a_few_lines() {
        // A reading at 1e12 s and one at Infinity bpm (a forged broadcast,
        // or a corrupt log): the axes stay what a test can be.
        let s = hr_scale(&[(2.0, 90.0), (1e12, f64::INFINITY)], f64::INFINITY);
        assert!(s.x1.is_finite() && s.x1 <= beeplog::LONGEST_TEST_S, "{s:?}");
        assert!(
            s.y1.is_finite() && s.y1 <= beeplog::HIGHEST_BPM + 20.0,
            "{s:?}"
        );
        assert_eq!(hr_scale(&[(f64::NAN, f64::NAN)], f64::NAN).x1, 1.0);
        // However wide the scale, the grid is a few lines, and none for
        // one that isn't finite.
        let wide = Scale {
            x0: 0.0,
            x1: 1.0,
            y0: 0.0,
            y1: 1e300,
        };
        assert!(grid_lines(&wide, y_step(&wide, 20.0)).len() <= MOST_LINES);
        assert!(grid_lines(&wide, 1.0).len() <= MOST_LINES);
        let inf = Scale {
            y1: f64::INFINITY,
            ..wide
        };
        assert_eq!(y_step(&inf, 20.0), 20.0);
        assert!(grid_lines(&inf, 20.0).is_empty());
        assert!(grid_lines(&wide, f64::INFINITY).is_empty());
        assert!(grid_lines(&wide, 0.0).is_empty());
        assert_eq!(
            grid_lines(
                &Scale {
                    y0: 80.0,
                    y1: 200.0,
                    ..wide
                },
                40.0
            ),
            vec![80.0, 120.0, 160.0, 200.0]
        );
        // The minutes along the bottom: a few, for any length.
        let w = |m: i64| if m >= 10 { 35.0 } else { 27.0 };
        for end in [1e12, f64::INFINITY, beeplog::LONGEST_TEST_S] {
            assert!(minute_marks(end, 218.0 / 600.0, w).len() <= MOST_LINES + 1);
        }
        assert_eq!(minute_marks(f64::NAN, 1.0, w), vec![0]);
        assert_eq!(minute_marks(100.0, 0.0, w), vec![0]);
    }

    #[test]
    fn minute_labels_leave_room_between_them() {
        // "10:00" is about 35 pt in Small, "0:00" about 27.
        let w = |m: i64| if m >= 10 { 35.0 } else { 27.0 };
        // A 14-minute test at 320 dp (a plot 218 pt wide, 870 s across):
        // every 2 minutes would be 30 pt apart, so every 5.
        let marks = minute_marks(870.0, 218.0 / 870.0, w);
        assert_eq!(marks, vec![0, 5, 10]);
        // Each label clear of the next: the first sits right of its mark,
        // the rest centred.
        let px = 218.0 / 870.0 * 60.0;
        for pair in marks.windows(2) {
            let right = if pair[0] == 0 {
                w(0)
            } else {
                pair[0] as f32 * px + w(pair[0]) / 2.0
            };
            let left = pair[1] as f32 * px - w(pair[1]) / 2.0;
            assert!(left - right >= 8.0, "{pair:?}");
        }
        // A short test on a wide screen: every minute.
        assert_eq!(minute_marks(300.0, 1.0, w), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn the_progress_charts_dates_never_run_together() {
        // All on one day: the same date at both ends, once, centred.
        assert_eq!(
            date_labels(
                ("27 Nov".into(), 150.0, 40.0),
                ("27 Nov".into(), 152.0, 40.0)
            ),
            vec![("27 Nov".to_string(), 151.0, Align2::CENTER_TOP)]
        );
        // Two days less than a day apart, near the middle: one line.
        assert_eq!(
            date_labels(
                ("27 Nov".into(), 140.0, 40.0),
                ("28 Nov".into(), 160.0, 40.0)
            ),
            vec![("27 Nov – 28 Nov".to_string(), 150.0, Align2::CENTER_TOP)]
        );
        // Far apart: each under its end.
        assert_eq!(
            date_labels(("1 Oct".into(), 30.0, 30.0), ("27 Nov".into(), 300.0, 40.0)),
            vec![
                ("1 Oct".to_string(), 30.0, Align2::LEFT_TOP),
                ("27 Nov".to_string(), 300.0, Align2::RIGHT_TOP)
            ]
        );
    }
}
