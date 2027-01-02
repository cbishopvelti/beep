//! Settings' "Heart rate" section, the pop-up that asks whether to take a
//! rate a test saw, and the zone colours (`crate::heart`).
//!
//! - **Age**, **Resting** and **Maximum**, each a box to type the number
//!   into (the phone's number pad, [`crate::ime`]) between "−" and "+"
//!   (hold one to run through the numbers). A number typed is taken as soon
//!   as it's one the box allows, and when the box is left (Done, or a tap
//!   elsewhere) one past its range is brought to the nearest it allows and
//!   an empty box goes back to what it held. Setting the age sets the other
//!   two from it; either can then be changed. What changed is saved when
//!   the finger lifts (or the page is left).
//! - **The rings' colours** on the Test page: the heart rate through the
//!   test is kept as it's heard ([`Trail`], by seconds into the test), and
//!   each part of a ring is drawn in the colour of the heart rate when it
//!   was run ([`arc`]). On the level's ring and the shuttle's that is a
//!   continuous range through the zones' colours ([`ring_color`]), each
//!   zone's own colour at its middle. On the whole test's ring it is one
//!   colour a zone, changing where the zone does ([`zone_ring_color`]).
//! - **The whole test's ring**, the wide one, is as high as the heart rate
//!   too ([`band_share`]): its scale is zones 1 to 5, nothing at zone 1's
//!   bottom (half the maximum) or below it, all of it at the maximum, or at
//!   the highest the test has reached once that's past the maximum
//!   ([`band_top`]), so it reads as the test's heart rate drawn round the
//!   ring. Thin dotted lines across it mark where each zone begins
//!   ([`zone_lines`]), and the maximum once the ring goes past it: the ring
//!   changes colour as its top crosses one.
//! - The pop-up ([`dialog`]): "Update to 192" takes the rate seen, "Keep
//!   185" keeps the saved one and isn't asked again for that rate. It isn't
//!   opened while a test counts down or runs, or over the menu or another
//!   pop-up ([`offer`]).

use super::{App, Dialog, card, dialog, status};
use crate::heart::{self, AGE, GAP, Heart, MAX, MIN};
use crate::platform;
use crate::run::{Phase, Snapshot};
use egui::{Color32, Pos2, RichText, Sense, Vec2};
use std::f32::consts::TAU;
use std::sync::Arc;

/// The age, and the rates, the steppers start from when none is set.
pub const FIRST_AGE: u32 = 30;
const FIRST_MAX: u32 = 190;

/// The section's own state: what the steppers gathered, not yet saved.
#[derive(Debug, Default)]
pub(crate) struct State {
    draft: Option<Heart>,
    /// The box to give focus to on the next frame, by its name (the
    /// desktop's screenshots).
    pub focus: Option<&'static str>,
    /// The heart rate through the test that's running.
    pub trail: Trail,
}

impl State {
    /// Saves what the steppers gathered, if anything, and tells the server
    /// (its zones go by the maximum).
    pub fn flush(&mut self, app_error: &mut Option<String>, store: &Arc<crate::store::Store>) {
        if let Some(h) = self.draft.take() {
            if let Err(e) = heart::save(store, h) {
                *app_error = Some(format!("Couldn't save your heart rate: {e}"));
            }
            platform::changed();
            crate::server::sync_soon(store);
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

/// Where each zone begins, for a heart rate chart's lines; none without a
/// maximum in Settings.
pub(crate) fn chart_zones(ui: &egui::Ui, heart: &Heart) -> Vec<super::chart::ZoneLine> {
    (1_u8..)
        .zip(heart.zone_starts().into_iter().flatten())
        .map(|(zone, bpm)| super::chart::ZoneLine {
            bpm,
            name: format!("Z{zone}"),
            color: zone_color(ui, zone),
        })
        .collect()
}

/// The rings' colours: "below zone 1", then each zone's own.
const RING_ZONES: [Color32; 6] = [
    Color32::from_rgb(0x8a, 0x8f, 0x98),
    Color32::from_rgb(0x7a, 0x8a, 0xa6),
    super::ACCENT,
    super::GREEN,
    super::AMBER,
    super::RED,
];

/// The percentage each of [`RING_ZONES`] is the colour of on the thin
/// rings: each zone's middle (zone 1's 55%, zone 5's 95%), and 45% for
/// "below zone 1".
fn ring_stop(i: usize) -> f32 {
    45.0 + 10.0 * i as f32
}

/// The colour of a heart rate `percent` on the level's ring and the
/// shuttle's: a continuous range through the zones' colours, each zone's
/// own at its middle.
pub(crate) fn ring_color(percent: f32) -> Color32 {
    let last = RING_ZONES.len() - 1;
    if percent.is_nan() || percent <= ring_stop(0) {
        return RING_ZONES[0];
    }
    for i in 1..=last {
        if percent <= ring_stop(i) {
            let t = (percent - ring_stop(i - 1)) / (ring_stop(i) - ring_stop(i - 1));
            return RING_ZONES[i - 1].lerp_to_gamma(RING_ZONES[i], t);
        }
    }
    RING_ZONES[last]
}

/// The colour of a heart rate `percent` on the whole test's ring: its
/// zone's, the zone being the one the Test page's box names for it (the
/// percentage rounded: 79.5% is zone 4, as "80%" is).
pub(crate) fn zone_ring_color(percent: f32) -> Color32 {
    let rounded = if percent.is_nan() {
        0
    } else {
        percent.round().clamp(0.0, 999.0) as u32
    };
    RING_ZONES[usize::from(heart::zone(rounded))]
}

/// The heart rate at the top of the whole test's ring, as a percentage of
/// the maximum: 100% (zone 5's top), or the highest the test has reached
/// (`peak`) once that's higher, so the ring never cuts it off.
pub(crate) fn band_top(peak: Option<f32>) -> f32 {
    peak.filter(|p| p.is_finite())
        .map_or(100.0, |p| p.max(100.0))
}

/// How much of the whole test's ring a heart rate `percent` fills, from
/// its inner edge, with `top` ([`band_top`]) at its outer edge: nothing at
/// zone 1's bottom and below it (under zone 1 isn't shown), all of it at
/// `top` and above, evenly between (so each zone is as high as the next).
pub(crate) fn band_share(percent: f32, top: f32) -> f32 {
    let from = heart::ZONE_FROM[0] as f32;
    if percent.is_nan() {
        return 0.0;
    }
    ((percent - from) / (top - from).max(1.0)).clamp(0.0, 1.0)
}

/// Where the zones' lines are across the whole test's ring whose top is
/// `top` ([`band_top`]), as shares of its width from its inner edge: where
/// zones 2 to 5 begin, which is where [`zone_ring_color`] changes (half a
/// percent under each zone's first, as the percentage is rounded), and,
/// once the test has gone past the maximum, where zone 5 ends (100%).
/// Zone 1's would be the ring's inner edge.
pub(crate) fn zone_line_shares(top: f32) -> impl Iterator<Item = f32> {
    heart::ZONE_FROM[1..]
        .iter()
        .map(move |&from| band_share(from as f32 - 0.5, top))
        .chain((top >= OVER_LINE_FROM).then(|| band_share(100.0, top)))
}

/// How high the ring's top must be, % of the maximum, for the line at
/// 100% to show: under it, the line would be at the ring's very edge.
const OVER_LINE_FROM: f32 = 102.0;

/// The zones' lines: how far apart their dots are and how large (their
/// radius), points, and how strong, of the text's colour.
const LINE_DOT_EVERY: f32 = 3.0;
const LINE_DOT_R: f32 = 0.5;
const LINE_INK: f32 = 0.45;

/// The zones' lines across the ring of radius `r` around `c`, `width`
/// thick, whose top is `top` ([`zone_line_shares`]): thin, dotted, all the way round, in
/// `text`'s colour, faint.
pub(crate) fn zone_lines(
    painter: &egui::Painter,
    c: Pos2,
    (r, width): (f32, f32),
    top: f32,
    text: Color32,
) {
    let ink = text.gamma_multiply(LINE_INK);
    for share in zone_line_shares(top) {
        let radius = r - width / 2.0 + width * share;
        let n = ((TAU * radius / LINE_DOT_EVERY).round() as usize).max(8);
        for i in 0..n {
            let a = TAU * i as f32 / n as f32;
            painter.circle_filled(c + radius * Vec2::new(a.cos(), a.sin()), LINE_DOT_R, ink);
        }
    }
}

/// How far apart two readings can be and still be joined, and how far from
/// one a time can be and still take it, s.
const JOIN_S: f32 = 8.0;
const NEAR_S: f32 = 4.0;
/// The least time between two readings kept, s.
const EVERY_S: f32 = 0.25;
/// And two kept in a pause, which can be an hour.
const ASIDE_EVERY_S: f32 = 1.0;
/// A start moved by less than this as a pause ends is a Rejoin's: one on
/// the watch is told by its time, which comes a moment late, s.
const REJOIN_S: f64 = 3.0;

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
    /// The heart rate while the test is paused, by where it would be by
    /// then: kept aside, for the rings' and the graph's faded parts, until
    /// Rejoin makes those seconds the test's ([`Trail::go_on`]).
    aside: Vec<(f32, f32)>,
    /// How much pauses had moved the test's start ([`Snapshot::moved`])
    /// when those were heard.
    moved: f64,
}

impl Trail {
    /// Notes the heart rate of the test as `s` shows it.
    pub fn hear(&mut self, s: &Snapshot) {
        let running = s.phase == Phase::Running;
        if running && let Some(p) = &s.paused {
            // (Another test than the one these are of.)
            if self
                .samples
                .last()
                .is_some_and(|l| s.t < f64::from(l.0) - 1.0)
            {
                self.samples.clear();
            }
            // (None past the test's end: there's nowhere to show it.)
            self.hear_paused(p.t, s.moved, s.bpm.filter(|_| p.now.is_some()));
        } else {
            self.go_on(s.t, s.moved);
            self.record(running, s.t, s.bpm);
        }
    }

    /// Keeps aside the heart rate `bpm` of a paused test that would be at
    /// `t` by now, its start moved by `moved` so far.
    fn hear_paused(&mut self, t: f64, moved: f64, bpm: Option<u32>) {
        let t = t as f32;
        // (Another pause, its test gone on from before this.)
        if self.aside.last().is_some_and(|l| t < l.0 - 1.0) {
            self.aside.clear();
        }
        self.moved = moved;
        if let Some(bpm) = bpm
            && self
                .aside
                .last()
                .or(self.samples.last())
                .is_none_or(|l| t - l.0 >= ASIDE_EVERY_S)
        {
            self.aside.push((t, bpm as f32));
        }
    }

    /// The test isn't paused (any more), and is at `t`: what was kept aside
    /// up to there is the test's if it was rejoined, its start where it
    /// was, and nobody's if it went on from the pause.
    fn go_on(&mut self, t: f64, moved: f64) {
        let aside = std::mem::take(&mut self.aside);
        if (moved - self.moved).abs() < REJOIN_S {
            let run = aside.into_iter().filter(|s| f64::from(s.0) <= t);
            self.samples.extend(run);
        }
    }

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
        // (Those kept aside come after the others.)
        let i = self.samples.partition_point(|s| s.0 <= t);
        let j = self.aside.partition_point(|s| s.0 <= t);
        let before = [
            j.checked_sub(1).map(|j| self.aside[j]),
            i.checked_sub(1).map(|i| self.samples[i]),
        ];
        let before = before.into_iter().flatten().next();
        let after = self.samples.get(i).or(self.aside.get(j)).copied();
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

    /// Those of the pause it's in, which aren't the test's (yet), by where
    /// it would be by then.
    pub fn aside(&self) -> Vec<(f64, f64)> {
        self.aside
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

    /// The heart rate `t` s into the test as a percentage of the maximum
    /// in `heart`, which gives the rings their colour ([`Fill::of`]) and
    /// the whole test's its height ([`band_share`]): `None` with no
    /// maximum set or no heart rate heard about then.
    pub fn percent_at(&self, heart: &Heart, t: f64) -> Option<f32> {
        Some(heart.percent_of(f64::from(self.bpm_at(t)?))? as f32)
    }

    /// The highest heart rate heard through the test as a percentage of
    /// the maximum in `heart`, for the whole test's top ([`band_top`]):
    /// `None` with no maximum set or none heard.
    pub fn peak_percent(&self, heart: &Heart) -> Option<f32> {
        let high = self.samples.iter().map(|s| s.1).reduce(f32::max)?;
        Some(heart.percent_of(f64::from(high))? as f32)
    }

    /// Whether any heart rate was heard through the test.
    pub fn heard(&self) -> bool {
        !self.samples.is_empty()
    }
}

impl App {
    /// Fills the running test's heart rate trail with interval training's
    /// (`super::demo::interval_bpm`), `t` s in (the desktop's screenshots
    /// use it: its pretend watch joins a test part-way, with nothing heard
    /// before).
    pub fn demo_interval_trail(&mut self, iv: crate::tables::Intervals, max: u32, t: f64) {
        let bpm = |at: u32| super::demo::interval_bpm(iv, max, f64::from(at)) as f32;
        self.heart.trail.samples = (0..t as u32).map(|at| (at as f32, bpm(at))).collect();
    }

    /// The same with a beep test's: a made-up climb from 95 bpm to `bpm`
    /// now, with a heart's small rise and fall on it.
    pub fn demo_heart_trail(&mut self, t: f64, bpm: u32) {
        let trail = &mut self.heart.trail;
        trail.samples.clear();
        let mut at = 0.0;
        while at < t {
            let share = (at / t).powf(0.7) as f32;
            let ripple = (3.0 * (at / 21.0).sin() + 1.5 * (at / 8.0).sin()) as f32;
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
        app.heart.trail.hear(&s);
    }
}

/// What's painted at a place of a ring: its colour, and how much of the
/// ring's width, from its inner edge (1: all of it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fill {
    pub color: Color32,
    pub share: f32,
}

impl Fill {
    /// The fill at a place of a ring, for the heart rate `percent` heard
    /// there (as [`Fill::of`]); `None`, the ring whole in its own colour,
    /// where none was. On the whole test's ring of a test the heart was
    /// heard through (`heard`), a place none was heard at (before the
    /// watch's first reading, while it was lost) is empty, as under zone 1
    /// (`plain`, its own colour, is never seen): whole, it would read as a
    /// heart at its maximum.
    pub fn at(
        percent: Option<f32>,
        band: Option<f32>,
        heard: bool,
        plain: Color32,
    ) -> Option<Fill> {
        match percent {
            Some(p) => Some(Fill::of(p, band)),
            None if band.is_some() && heard => Some(Fill {
                color: plain,
                share: 0.0,
            }),
            None => None,
        }
    }

    /// The fill for a heart rate `percent`. On the level's ring and the
    /// shuttle's: its colour in the continuous range ([`ring_color`]),
    /// over all of the ring's width. On the whole test's ring (`band`,
    /// the percentage at its top: [`band_top`]): its zone's colour
    /// ([`zone_ring_color`]), as high as the heart rate is ([`band_share`]).
    pub fn of(percent: f32, band: Option<f32>) -> Fill {
        match band {
            Some(top) => Fill {
                color: zone_ring_color(percent),
                share: band_share(percent, top),
            },
            None => Fill {
                color: ring_color(percent),
                share: 1.0,
            },
        }
    }
}

/// An arc of the ring of radius `r` around `c`, from `a0` to `a1` of a turn
/// past twelve o'clock, clockwise, `width` thick: each part as `fill_at`
/// says for its place (the fraction of a turn), or all its width in `plain`
/// where that's `None`. One mesh, in steps a point or so long, each in one
/// colour (the colour at its middle: on the whole test's ring a zone's
/// colour ends where the zone does, with no blend into the next, and the
/// thin rings' continuous range moves too little in a point to show its
/// steps), its top following the shares at its two ends; soft at the
/// ring's edges.
#[allow(clippy::too_many_arguments)]
pub(crate) fn arc(
    painter: &egui::Painter,
    c: Pos2,
    r: f32,
    a0: f32,
    a1: f32,
    width: f32,
    plain: Color32,
    fill_at: impl Fn(f32) -> Option<Fill>,
) {
    let span = a1 - a0;
    if span <= 0.0005 {
        return;
    }
    let feather = 1.0 / painter.ctx().pixels_per_point();
    let mut mesh = egui::Mesh::default();
    for step in steps(r, a0, a1, width, plain, fill_at) {
        // Nothing where it has no height (under zone 1): its soft edges
        // alone would draw a hairline.
        if step.ends.iter().all(|&(_, top)| top <= step.bottom) {
            continue;
        }
        // Across the ring at each end of the step: clear, the colour, the
        // colour, clear.
        let at = mesh.vertices.len() as u32;
        for (turn, top) in step.ends {
            let a = TAU * turn - TAU / 4.0;
            let dir = Vec2::new(a.cos(), a.sin());
            let radii = [top + feather, top, step.bottom, step.bottom - feather];
            for (k, radius) in radii.into_iter().enumerate() {
                let shade = if k == 0 || k == 3 {
                    Color32::TRANSPARENT
                } else {
                    step.color
                };
                mesh.colored_vertex(c + radius * dir, shade);
            }
        }
        for k in 0..3 {
            let (p, q) = (at + k, at + 4 + k);
            mesh.add_triangle(p, q, p + 1);
            mesh.add_triangle(p + 1, q, q + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A step of [`arc`]'s mesh: its colour, the radius of its inner edge, and
/// at each of its two ends the turn and the radius of its top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Step {
    pub color: Color32,
    pub bottom: f32,
    pub ends: [(f32, f32); 2],
}

/// [`arc`]'s steps (its arguments, less the painter and the centre).
pub(crate) fn steps(
    r: f32,
    a0: f32,
    a1: f32,
    width: f32,
    plain: Color32,
    fill_at: impl Fn(f32) -> Option<Fill>,
) -> Vec<Step> {
    let span = a1 - a0;
    let n = ((span * TAU * r).ceil() as usize).clamp(2, 1440);
    let bottom = r - width / 2.0;
    let turn = |i: usize| a0 + span * i as f32 / n as f32;
    (0..n)
        .map(|i| {
            let (from, to) = (turn(i), turn(i + 1));
            // The step is what its middle is: where nothing was heard
            // there, plain and whole, whatever was heard at its ends.
            let Some(mid) = fill_at((from + to) / 2.0) else {
                return Step {
                    color: plain,
                    bottom,
                    ends: [(from, bottom + width), (to, bottom + width)],
                };
            };
            let top = |t: f32| {
                let share = fill_at(t).map_or(mid.share, |f| f.share);
                bottom + width * share.clamp(0.0, 1.0)
            };
            Step {
                color: mid.color,
                bottom,
                ends: [(from, top(from)), (to, top(to))],
            }
        })
        .collect()
}

/// What the age gives, in a line.
pub(crate) fn from_age_words(age: u32) -> String {
    format!(
        "At {age}: resting {}, maximum {} (220 less your age). Change either if you know yours.",
        heart::min_for_age(age),
        heart::max_for_age(age)
    )
}

/// Draws the section (its heading is the page's).
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let h = app.heart.draft.unwrap_or(app.view.heart);
    let mut next = h;
    let focus = app.heart.focus.take();
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        let age = Number {
            name: "Age",
            focus: focus == Some("Age"),
            value: h.age,
            unit: "",
            range: AGE,
            tenths: false,
            pad: false,
            hint: "–",
        };
        match stepper(
            ui,
            "Age",
            age,
            ("Younger", h.age.is_none_or(|a| a > AGE.0)),
            ("Older", h.age.is_none_or(|a| a < AGE.1)),
        ) {
            Some(Change::By(dir)) => {
                next = h.with_age(h.age.map_or(FIRST_AGE, |a| a.saturating_add_signed(dir)));
            }
            Some(Change::To(age)) => next = h.with_age(age),
            None => {}
        }
        // Each rate's own range, short of the other.
        let top = h.max.map_or(MIN.1, |m| m.saturating_sub(GAP).min(MIN.1));
        let resting = Number {
            name: "Resting heart rate, bpm",
            focus: focus == Some("Resting heart rate, bpm"),
            value: h.min,
            unit: "bpm",
            range: MIN,
            tenths: false,
            pad: false,
            hint: "–",
        };
        match stepper(
            ui,
            "Resting heart rate",
            resting,
            ("Lower resting", h.min.is_none_or(|m| m > MIN.0)),
            ("Higher resting", h.min.is_none_or(|m| m < top)),
        ) {
            Some(Change::By(dir)) => {
                let first = heart::min_for_age(h.age.unwrap_or(FIRST_AGE));
                next = h.with_min(h.min.map_or(first, |m| m.saturating_add_signed(dir)));
            }
            Some(Change::To(min)) => next = h.with_min(min),
            None => {}
        }
        let bottom = h.min.map_or(MAX.0, |m| (m + GAP).max(MAX.0));
        let maximum = Number {
            name: "Max heart rate, bpm",
            focus: focus == Some("Max heart rate, bpm"),
            value: h.max,
            unit: "bpm",
            range: MAX,
            tenths: false,
            pad: false,
            hint: "–",
        };
        match stepper(
            ui,
            "Max heart rate",
            maximum,
            ("Lower maximum", h.max.is_none_or(|m| m > bottom)),
            ("Higher maximum", h.max.is_none_or(|m| m < MAX.1)),
        ) {
            Some(Change::By(dir)) => {
                next = h.with_max(h.max.map_or(FIRST_MAX, |m| m.saturating_add_signed(dir)));
            }
            Some(Change::To(max)) => next = h.with_max(max),
            None => {}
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
        if take {
            crate::server::sync_soon(&app.store);
        }
        app.dialog = None;
        app.view.suggest = None;
        platform::changed();
    }
}

/// A number a row's box holds: `name` for TalkBack and the tests (and
/// `focus` to give the box focus), the
/// `value` saved (`None` until set, shown as an empty box with `hint` in
/// it), its `unit` beside the box, and the `range` it allows; with
/// `tenths`, the value is in tenths and the box shows and takes one
/// decimal ("2.5" for 25).
#[derive(Clone, Copy)]
pub(crate) struct Number {
    pub name: &'static str,
    /// Give the box focus, as a tap would.
    pub focus: bool,
    pub value: Option<u32>,
    pub unit: &'static str,
    pub range: (u32, u32),
    pub tenths: bool,
    /// Two digits at least ("05"), for seconds.
    pub pad: bool,
    pub hint: &'static str,
}

impl Number {
    /// A whole number's row, an empty box showing "–".
    pub(crate) fn whole(
        name: &'static str,
        value: Option<u32>,
        unit: &'static str,
        range: (u32, u32),
    ) -> Number {
        Number {
            name,
            focus: false,
            value,
            unit,
            range,
            tenths: false,
            pad: false,
            hint: "–",
        }
    }

    /// How the box shows `v`.
    fn text(&self, v: u32) -> String {
        if self.tenths {
            format!("{}.{}", v / 10, v % 10)
        } else if self.pad {
            format!("{v:02}")
        } else {
            v.to_string()
        }
    }

    /// What's typed as a value: `None` for nothing, or what isn't one.
    fn parse(&self, text: &str) -> Option<u32> {
        if self.tenths {
            text.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite() && *x >= 0.0 && *x < 1e6)
                .map(|x| (x * 10.0).round() as u32)
        } else {
            text.parse::<u32>().ok()
        }
    }
}

/// What a row asks for: a step down or up (-1, 1), or a number typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    By(i32),
    To(u32),
}

/// The most digits a box takes.
const DIGITS: usize = 3;

/// A stepper's row, as the Beep test section's (a copy, with buttons that
/// repeat while held, and the number in a box to type into): `label` on
/// the left, then "−", the box with its unit, and "+" (each button named
/// for TalkBack and the tests, and on only while it can go that way).
/// Under the label when they don't fit beside it.
pub(crate) fn stepper(
    ui: &mut egui::Ui,
    label: &str,
    number: Number,
    (less, can_less): (&str, bool),
    (more, can_more): (&str, bool),
) -> Option<Change> {
    const TALL: f32 = 40.0;
    let width = |t: &str| super::body_width(ui, t);
    // The box fits the longest number ("000") and the unit's room the
    // longest unit, so the boxes line up and the buttons don't move.
    let box_w = width(if number.tenths { "00.0" } else { "000" }).max(width(number.hint)) + 12.0;
    let unit_w = width("bpm");
    let value_w = box_w + 2.0 + unit_w;
    let controls = TALL + value_w + TALL + 2.0 * 6.0;
    let beside = width(label) + ui.spacing().item_spacing.x + controls <= ui.available_width();
    let mut change = None;
    let mut add = |ui: &mut egui::Ui, label: egui::Id| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if round_button(ui, "−", less, can_less) {
            change = Some(Change::By(-1));
        }
        ui.allocate_ui_with_layout(
            Vec2::new(value_w, TALL),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if let Some(n) = number_box(ui, number, box_w, label) {
                    change = Some(Change::To(n));
                }
                ui.add_sized(
                    Vec2::new(unit_w, TALL),
                    egui::Label::new(RichText::new(number.unit).weak()).selectable(false),
                );
            },
        );
        if round_button(ui, "+", more, can_more) {
            change = Some(Change::By(1));
        }
    };
    if beside {
        ui.horizontal(|ui| {
            ui.set_min_height(TALL);
            let label = ui.label(label).id;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right to left: drawn from the "+" back.
                ui.allocate_ui_with_layout(
                    Vec2::new(controls, TALL),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| add(ui, label),
                );
            });
        });
    } else {
        let label = ui.label(label).id;
        ui.horizontal(|ui| {
            ui.set_min_height(TALL);
            add(ui, label);
        });
    }
    change
}

/// A row with only the box: `label` on the left, the box with its unit
/// right after it at the right edge, in line with the switches. For a
/// number something else steps, such as a slider under it. Returns a
/// number typed, as [`number_box`].
pub(crate) fn number_row(ui: &mut egui::Ui, label: &str, number: Number) -> Option<u32> {
    const TALL: f32 = 40.0;
    let width = |t: &str| super::body_width(ui, t);
    let box_w = width(if number.tenths { "00.0" } else { "000" }).max(width(number.hint)) + 12.0;
    let mut change = None;
    ui.horizontal(|ui| {
        ui.set_min_height(TALL);
        let label = ui.label(label).id;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // Right to left: the unit, then the box before it.
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add(egui::Label::new(RichText::new(number.unit).weak()).selectable(false));
            change = number_box(ui, number, box_w, label);
        });
    });
    change
}

/// The box a row's number is typed into, `width` wide, named by its row's
/// `label` and `number.name`. While it has focus it shows what's typed
/// (digits only, [`DIGITS`] of them), all of it chosen when it's tapped so
/// the first digit replaces it. Returns a number to take: what's typed as
/// soon as it's in the range, and when the box is left, what's typed
/// brought into the range (nothing when it's empty, so it shows the saved
/// value again). `None` too when that's the value already.
pub(crate) fn number_box(
    ui: &mut egui::Ui,
    number: Number,
    width: f32,
    label: egui::Id,
) -> Option<u32> {
    let id = ui.make_persistent_id(number.name);
    let typing = id.with("typing");
    let kept: Option<String> = ui.data(|d| d.get_temp(typing));
    let fresh = kept.is_none();
    let mut text =
        kept.unwrap_or_else(|| number.value.map_or_else(String::new, |v| number.text(v)));
    let out = egui::TextEdit::singleline(&mut text)
        .id(id)
        // `width` with the frame's margin.
        .desired_width(width - 8.0)
        .margin(egui::Margin::symmetric(4, 2))
        .char_limit(if number.tenths { DIGITS + 2 } else { DIGITS })
        .horizontal_align(egui::Align::Center)
        .vertical_align(egui::Align::Center)
        .min_size(Vec2::new(width, 36.0))
        .hint_text(number.hint)
        .show(ui);
    if number.tenths {
        crate::ime::decimal(id);
    } else {
        crate::ime::number(id);
    }
    let response = out.response.labelled_by(label);
    super::outline(ui, &response);
    if number.focus {
        response.request_focus();
        response.scroll_to_me(None);
    }
    response.widget_info(|| egui::WidgetInfo {
        label: Some(number.name.to_owned()),
        ..egui::WidgetInfo::text_edit(ui.is_enabled(), &text, &text, "")
    });
    if number.tenths && text.contains(',') {
        // A keyboard set to a comma for the decimal point (the number pad
        // in much of Europe) types one: it's the point, not nothing.
        text = text.replace(',', ".");
    }
    text.retain(|c| c.is_ascii_digit() || number.tenths && c == '.');
    let typed = number.parse(&text);
    let (low, high) = number.range;
    let mut take = None;
    if response.has_focus() {
        // Just given focus (by a tap, or Done on another box).
        if fresh {
            select_all(ui.ctx(), id, &text);
        }
        if response.changed() {
            take = typed.filter(|n| (low..=high).contains(n));
        }
        ui.data_mut(|d| d.insert_temp(typing, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(typing));
        if response.lost_focus() {
            take = typed.map(|n| n.clamp(low, high));
        }
    }
    take.filter(|&n| Some(n) != number.value)
}

/// Chooses all of the box `id`'s `text`, as when it was tapped.
fn select_all(ctx: &egui::Context, id: egui::Id, text: &str) {
    use egui::text::{CCursor, CCursorRange};
    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) {
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(text.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ctx, id);
    }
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
    fn the_thin_rings_colour_is_each_zones_at_its_middle_and_blends_between() {
        assert_eq!(ring_color(55.0), RING_ZONES[1]);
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
        // The two rings' fills: this colour over all the width, and the
        // whole test's its zone's colour, as high as the heart rate.
        assert_eq!(
            Fill::of(80.0, None),
            Fill {
                color: mid,
                share: 1.0
            }
        );
        assert_eq!(
            Fill::of(80.0, Some(100.0)),
            Fill {
                color: crate::ui::AMBER,
                share: band_share(80.0, 100.0)
            }
        );
    }

    #[test]
    fn the_whole_tests_rings_colour_is_the_zones_own_and_changes_where_the_zone_does() {
        // One colour through a zone.
        for (from, color) in [
            (50, RING_ZONES[1]),
            (60, crate::ui::ACCENT),
            (70, crate::ui::GREEN),
            (80, crate::ui::AMBER),
            (90, crate::ui::RED),
        ] {
            for p in from..from + 10 {
                assert_eq!(zone_ring_color(p as f32), color, "{p}%");
            }
        }
        assert_eq!(zone_ring_color(130.0), crate::ui::RED);
        assert_eq!(zone_ring_color(0.0), RING_ZONES[0]);
        assert_eq!(zone_ring_color(49.0), RING_ZONES[0]);
        assert_eq!(zone_ring_color(f32::NAN), RING_ZONES[0]);
        // The zone the box names: the percentage rounded, so 79.5% is
        // zone 4's as "80%" is, and 79.4% zone 3's.
        for tenth in 0..1300 {
            let p = tenth as f32 / 10.0;
            let zone = heart::zone(p.round() as u32);
            assert_eq!(zone_ring_color(p), RING_ZONES[usize::from(zone)], "{p}%");
        }
        // Every zone its own colour.
        for (i, a) in RING_ZONES.iter().enumerate() {
            assert!(RING_ZONES[i + 1..].iter().all(|b| a != b), "zone {i}");
        }
    }

    #[test]
    fn the_whole_tests_ring_is_as_high_as_the_heart_rate() {
        // Zones 1 to 5: nothing at zone 1's bottom (half the maximum) and
        // below, all of it at the maximum and above, and never lower for a
        // higher rate.
        assert_eq!(band_share(50.0, 100.0), 0.0);
        assert_eq!(band_share(0.0, 100.0), 0.0);
        assert_eq!(band_share(f32::NAN, 100.0), 0.0);
        assert_eq!(band_share(100.0, 100.0), 1.0);
        assert_eq!(band_share(140.0, 100.0), 1.0);
        assert!((band_share(75.0, 100.0) - 0.5).abs() < 1e-6);
        let mut last = 0.0;
        for p in 0..1200 {
            let share = band_share(p as f32 / 10.0, 100.0);
            assert!(share >= last, "{p}");
            last = share;
        }
        // Each zone as high as the next: a fifth.
        let high = |from: f32| band_share(from + 10.0, 100.0) - band_share(from, 100.0);
        for from in [50.0, 60.0, 70.0, 80.0, 90.0] {
            assert!((high(from) - 0.2).abs() < 1e-6, "{from}");
        }
        // The top is the maximum until the test goes past it, then the
        // highest it has reached: the ring is never cut off, and its
        // zones get lower together, each still as high as the next.
        assert_eq!(band_top(None), 100.0);
        assert_eq!(band_top(Some(87.0)), 100.0);
        assert_eq!(band_top(Some(f32::NAN)), 100.0);
        assert_eq!(band_top(Some(110.0)), 110.0);
        assert_eq!(band_share(110.0, 110.0), 1.0);
        assert!((band_share(80.0, 110.0) - 0.5).abs() < 1e-6);
        let high = |from: f32| band_share(from + 10.0, 110.0) - band_share(from, 110.0);
        for from in [50.0, 60.0, 70.0, 80.0, 90.0, 100.0] {
            assert!((high(from) - 1.0 / 6.0).abs() < 1e-6, "{from}");
        }
        // And a trail knows its highest, as a percentage of the maximum.
        let heart = Heart {
            age: None,
            min: Some(60),
            max: Some(180),
        };
        let mut trail = Trail::default();
        assert_eq!(trail.peak_percent(&heart), None);
        for (t, bpm) in [(1.0, 120), (2.0, 189), (3.0, 150)] {
            trail.record(true, t, Some(bpm));
        }
        assert_eq!(trail.peak_percent(&heart), Some(105.0));
        assert_eq!(trail.peak_percent(&Heart::default()), None);
    }

    /// Where no heart rate was heard, the whole test's ring is empty once
    /// the heart was heard at all, so the start of a test, before the
    /// watch's first reading, doesn't read as a heart at its maximum;
    /// whole, as before, with no heart rate in the whole test.
    #[test]
    fn the_whole_tests_ring_is_low_where_no_heart_rate_was_heard() {
        let plain = Color32::from_rgb(1, 2, 3);
        let top = Some(100.0);
        assert_eq!(
            Fill::at(None, top, true, plain),
            Some(Fill {
                color: plain,
                share: 0.0
            })
        );
        assert_eq!(Fill::at(None, top, false, plain), None);
        // The thin rings are whole in their own colour there, as before.
        assert_eq!(Fill::at(None, None, true, plain), None);
        for band in [None, top] {
            assert_eq!(
                Fill::at(Some(75.0), band, true, plain),
                Some(Fill::of(75.0, band))
            );
        }
        // And a trail knows whether it heard any.
        let mut trail = Trail::default();
        trail.record(true, 1.0, None);
        assert!(!trail.heard());
        trail.record(true, 9.0, Some(98));
        assert!(trail.heard());
    }

    #[test]
    fn the_zones_lines_are_where_the_ring_changes_colour() {
        let lines: Vec<f32> = zone_line_shares(100.0).collect();
        // Zones 2 to 5: four lines, in order, inside the ring, clear of
        // its edges and of each other.
        assert_eq!(lines.len(), 4);
        assert!(lines.windows(2).all(|w| w[1] - w[0] > 0.1), "{lines:?}");
        assert!(lines[0] > 0.1 && lines[3] < 0.9, "{lines:?}");
        // A heart rate climbing through the zones: the ring's top is under
        // a zone's line while it's in the colour of the zone below, and at
        // or over it from the percentage that takes the zone's colour.
        for (line, from) in lines.iter().zip([60.0_f32, 70.0, 80.0, 90.0]) {
            let below = zone_ring_color(from - 1.0);
            let above = zone_ring_color(from);
            assert_ne!(below, above);
            for tenth in 0..100 {
                let p = from - 5.0 + tenth as f32 / 10.0;
                let over = band_share(p, 100.0) >= *line - 1e-6;
                let color = zone_ring_color(p);
                assert_eq!(color == above, over, "{p}%: {color:?}");
                assert!(color == above || color == below, "{p}%");
            }
        }
        // Past the maximum, the ring's top is the test's highest: the
        // zones' lines move down with their zones, and a fifth marks the
        // maximum, once it's far enough under the top to be seen.
        assert_eq!(zone_line_shares(101.0).count(), 4);
        let past: Vec<f32> = zone_line_shares(110.0).collect();
        assert_eq!(past.len(), 5);
        assert!(past.windows(2).all(|w| w[1] - w[0] > 0.1), "{past:?}");
        assert!((past[4] - band_share(100.0, 110.0)).abs() < 1e-6);
        for (now, before) in past.iter().zip(&lines) {
            assert!(now < before, "{past:?}");
        }
    }

    #[test]
    fn an_arc_is_drawn_in_steps_each_of_one_colour() {
        let (blue, green, plain) = (crate::ui::ACCENT, crate::ui::GREEN, Color32::GRAY);
        // A ring of radius 100, 30 thick, a quarter of a turn of it: the
        // heart rate climbs from 60% to 80% over it, nothing heard in its
        // last tenth.
        let percent = |turn: f32| (turn < 0.225).then_some(60.0 + 80.0 * turn);
        let steps_of = |band: bool| {
            steps(100.0, 0.0, 0.25, 30.0, plain, |turn| {
                Some(Fill::of(percent(turn)?, band.then_some(100.0)))
            })
        };
        for band in [false, true] {
            let steps = steps_of(band);
            // End to end, each a point or so long, joined.
            assert_eq!(steps[0].ends[0].0, 0.0);
            assert!((steps[steps.len() - 1].ends[1].0 - 0.25).abs() < 1e-6);
            for pair in steps.windows(2) {
                assert_eq!(pair[0].ends[1].0, pair[1].ends[0].0);
            }
            for s in &steps {
                let long = (s.ends[1].0 - s.ends[0].0) * TAU * 100.0;
                assert!(long > 0.0 && long <= 1.01, "{long}");
                assert_eq!(s.bottom, 85.0);
                let mid = (s.ends[0].0 + s.ends[1].0) / 2.0;
                // Its colour is its middle's, plain where nothing was
                // heard. On the whole test's ring that is the zone's:
                // zone 2's blue up to 69.5%, zone 3's green from there,
                // no colour between two zones'. On a thin ring, the
                // continuous range's.
                let want = match percent(mid) {
                    None => plain,
                    Some(p) if !band => ring_color(p),
                    Some(p) if p < 69.5 => blue,
                    Some(p) if p < 79.5 => green,
                    Some(_) => crate::ui::AMBER,
                };
                assert_eq!(s.color, want, "at {mid}");
                for (turn, top) in s.ends {
                    let whole = !band || percent(mid).is_none();
                    let share = if whole {
                        1.0
                    } else {
                        // (An end past the last reading keeps the
                        // middle's height.)
                        band_share(percent(turn).or(percent(mid)).unwrap(), 100.0)
                    };
                    assert!((top - (85.0 + 30.0 * share)).abs() < 1e-3, "at {turn}");
                }
            }
            assert!(steps.iter().any(|s| s.color == plain));
            // The whole test's ring has its zones' colours and no other;
            // a thin ring goes from one to the next a little a step.
            let colors: Vec<Color32> = steps.iter().map(|s| s.color).collect();
            if band {
                assert!(colors.contains(&blue) && colors.contains(&green));
                assert!(
                    colors
                        .iter()
                        .all(|c| [blue, green, crate::ui::AMBER, plain].contains(c))
                );
            } else {
                let heard = colors.iter().filter(|&&c| c != plain).count();
                for pair in colors[..heard].windows(2) {
                    let far = (0..3)
                        .map(|i| {
                            (i32::from(pair[0].to_array()[i]) - i32::from(pair[1].to_array()[i]))
                                .abs()
                        })
                        .max()
                        .unwrap();
                    assert!(far <= 3, "{pair:?}");
                }
                assert!(colors[..heard].iter().any(|c| ![blue, green].contains(c)));
            }
        }
        // The whole test's ring's top is joined from step to step while a
        // heart rate is heard, and climbs with it.
        let steps = steps_of(true);
        let heard: Vec<&Step> = steps.iter().filter(|s| s.color != plain).collect();
        for pair in heard.windows(2) {
            assert_eq!(pair[0].ends[1].1, pair[1].ends[0].1);
            assert!(pair[1].ends[1].1 >= pair[0].ends[1].1);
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

    /// A pause's heart rate is kept aside, and is the test's once it's
    /// rejoined, as if it had never been paused; gone on with from the
    /// pause, it's nobody's.
    #[test]
    fn a_pauses_heart_rate_is_the_tests_when_its_rejoined() {
        let snap = |t: f64, paused: Option<f64>, moved: f64, bpm: u32| {
            let run = crate::run::Run::new();
            let (watch, settings) = (Default::default(), Default::default());
            Snapshot {
                phase: Phase::Running,
                t,
                paused: paused.map(|t| crate::run::Paused {
                    t,
                    now: Some((1, 1)),
                    can_resume: true,
                }),
                moved,
                bpm: Some(bpm),
                ..run.snapshot(0.0, &watch, &settings)
            }
        };
        // 20 s of 150, paused for 30 s at 120, then 130 again.
        let paused = || {
            let mut t = Trail::default();
            for i in 0..=20 {
                t.hear(&snap(f64::from(i), None, 0.0, 150));
            }
            for i in 1..=60 {
                t.hear(&snap(20.0, Some(20.0 + f64::from(i) / 2.0), 0.0, 120));
            }
            t
        };
        let t = paused();
        assert_eq!((t.series().len(), t.aside().len()), (21, 30));
        assert_eq!(t.stats().unwrap().min, 150, "not the test's yet");
        assert_eq!(t.bpm_at(19.0), Some(150.0));
        assert_eq!(t.bpm_at(40.0), Some(120.0), "the faded rings'");

        // (Told by the watch's menu, its time a little behind.)
        for moved in [0.0, 0.4] {
            let mut t = paused();
            t.hear(&snap(50.5 - moved, None, moved, 130));
            assert!(t.aside().is_empty());
            assert_eq!(t.bpm_at(40.0), Some(120.0));
            assert_eq!(t.bpm_at(10.0), Some(150.0));
            assert_eq!(t.stats().unwrap().min, 120);
            let series = t.series();
            assert!(series.windows(2).all(|w| w[1].0 - w[0].0 < 2.0), "no hole");
        }

        let mut t = paused();
        t.hear(&snap(20.5, None, 30.0, 130));
        assert!(t.aside().is_empty());
        assert_eq!(t.series().len(), 22);
        assert_eq!(t.bpm_at(40.0), None);
        // And paused again, later.
        t.hear(&snap(21.0, Some(22.0), 30.0, 110));
        assert_eq!(t.aside(), [(22.0, 110.0)]);
        t.hear(&snap(23.0, None, 30.0, 111));
        assert_eq!(t.bpm_at(22.0), Some(110.0));
        // Finished, and another test starts.
        t.hear(&Snapshot {
            phase: Phase::Countdown,
            ..snap(-3.0, None, 0.0, 90)
        });
        assert!(!t.heard() && t.aside().is_empty());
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
        // Of the maximum: 120 of 180 is 67%, zone 2's colour; none without
        // a maximum.
        let heart = Heart {
            age: None,
            min: Some(60),
            max: Some(180),
        };
        let percent = t.percent_at(&heart, 12.0).unwrap();
        assert!((percent - 66.667).abs() < 0.01, "{percent}");
        assert_eq!(zone_ring_color(percent), crate::ui::ACCENT);
        assert_eq!(t.percent_at(&Heart::default(), 12.0), None);
        assert_eq!(t.percent_at(&heart, 25.0), None);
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
    }

    /// A page with the maximum's row on it, holding `value`, and what the
    /// row asked for on each frame.
    struct Row {
        value: Option<u32>,
        asked: Vec<Change>,
    }

    fn row(value: Option<u32>) -> egui_kittest::Harness<'static, Row> {
        egui_kittest::Harness::builder()
            .with_size([411.0, 200.0])
            .build_ui_state(
                |ui, row: &mut Row| {
                    let number = Number {
                        name: "Max heart rate, bpm",
                        focus: false,
                        value: row.value,
                        unit: "bpm",
                        range: MAX,
                        tenths: false,
                        pad: false,
                        hint: "–",
                    };
                    let asked = stepper(
                        ui,
                        "Max heart rate",
                        number,
                        ("Lower maximum", true),
                        ("Higher maximum", true),
                    );
                    if let Some(c) = asked {
                        row.asked.push(c);
                        row.value = Some(match c {
                            Change::By(d) => row.value.unwrap_or(190).saturating_add_signed(d),
                            Change::To(n) => n,
                        });
                    }
                },
                Row {
                    value,
                    asked: Vec::new(),
                },
            )
    }

    fn type_in(h: &mut egui_kittest::Harness<'static, Row>, text: &str) {
        use egui_kittest::kittest::Queryable as _;
        h.get_by_label("Max heart rate, bpm").click();
        h.run();
        for c in text.chars() {
            h.get_by_label("Max heart rate, bpm")
                .type_text(&c.to_string());
            h.run();
        }
    }

    #[test]
    fn a_number_typed_is_taken_once_its_in_range() {
        use egui_kittest::kittest::Queryable as _;
        let mut h = row(Some(185));
        h.run();
        assert_eq!(
            h.get_by_label("Max heart rate, bpm").value().as_deref(),
            Some("185")
        );
        // Tapped, it's all chosen: the first digit replaces it. "1" and
        // "19" are short of 100, "192" is taken as it's typed.
        type_in(&mut h, "192");
        assert_eq!(h.state().asked, vec![Change::To(192)]);
        // Done leaves the box, with nothing more to take.
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state().asked, vec![Change::To(192)]);
        assert_eq!(h.state().value, Some(192));
        // Letters aren't kept.
        type_in(&mut h, "2x0");
        assert_eq!(
            h.get_by_label("Max heart rate, bpm").value().as_deref(),
            Some("20")
        );
    }

    #[test]
    fn leaving_the_box_brings_what_was_typed_into_range() {
        let mut h = row(Some(185));
        h.run();
        // 99 is under the maximum's 100: taken as 100 when the box is left.
        type_in(&mut h, "99");
        assert!(h.state().asked.is_empty());
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state().asked, vec![Change::To(100)]);
        // An empty box goes back to what it held.
        type_in(&mut h, "");
        h.key_press(egui::Key::Backspace);
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state().asked, vec![Change::To(100)]);
        assert_eq!(h.state().value, Some(100));
        // And the buttons still step it.
        use egui_kittest::kittest::Queryable as _;
        h.get_by_label("Higher maximum").click();
        h.run();
        assert_eq!(h.state().value, Some(101));
    }
}
