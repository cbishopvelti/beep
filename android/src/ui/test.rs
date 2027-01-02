//! The Test page: a beep test on the phone, in step with the watch when it
//! can be (`crate::run`; what it draws is [`crate::run::Snapshot`], from
//! [`platform::test_snapshot`]). Four states:
//!
//! - **Ready**: a large ring that is the Start button, the test that will
//!   run (course and speeds, with a link to Settings, where they're set,
//!   and the Levels button, which opens its every level: `ui/levels.rs`),
//!   and a line on the watch: in step with it, not connected (the phone
//!   runs alone, with no heart rate), or its app needs updating (with the
//!   Watch page's update button). A test the watch is running shows here
//!   instead (the engine follows it).
//! - **Countdown**: the ring drains over the countdown, the seconds in the
//!   middle, "Get ready", and Cancel.
//! - **Running**: three rings, close together, two thin ones and inside
//!   them a wide one. The outer one is the level: a segment a shuttle of
//!   it, filled as they're run. The middle one is the shuttle being run:
//!   it fills over one shuttle and drains over the next, turn about,
//!   reaching full or empty at each beep. Each level's first shuttle fills
//!   it (so after a level with an odd count of shuttles it starts again
//!   from empty). The innermost, the wide one, is the whole test, a
//!   segment a level
//!   ([`level_segments`]): the levels run filled, the one being run filling
//!   as its shuttles are run. With the runner's heart heard and a maximum
//!   set ([`Pulse`]), each part of a ring is in the colour of the heart
//!   rate when it was run (the two thin rings in a continuous range
//!   through the zones' colours, the whole test's in one colour a zone),
//!   and the whole test's ring is as high as the heart rate was, with the zones' boundaries dotted across
//!   it (`ui/heart.rs`) and its levels' numbers along its inner edge,
//!   under all that. It shows Settings' "Test ring levels"
//!   (10, or My best: [`ring_levels`]) and grows a segment for each level
//!   past them, up to the test's own count. With alternating levels each
//!   step back has its own segment between the two levels it's run between,
//!   as much shorter as it is, filled as it's run ([`test_ring`]). Nothing is written in the
//!   middle: the box under the rings has the level and the shuttle as one
//!   ("2.8", the level's shuttles small after it, "/10", and the seconds to
//!   the beep under it) with the distance and the time beside it, the level's
//!   speed and the next level's in two places that take turns, a coloured
//!   ground under the one being run ([`level_speeds`]; on a treadmill each
//!   has its incline, and the watch's GPS speed is under the one being run
//!   when it records it and has a fix), the heart rate (from the watch, "--" without one) with
//!   the test's average heart rate beside it, the
//!   test's lowest and highest heart rate, the distance and the time.
//!   The page's buttons, in every state but Ready, are in the corners round
//!   the rings (`ui/ring_buttons.rs`, [`buttons`]; Chris, 29 Dec). Its one
//!   button is Pause. Paused, the page stays as it was then, but its rings
//!   go on, faded, to where the test would be by now ([`Faded`]), with
//!   Resume (from there), Rejoin (where the test would be by now), Finish
//!   and Delete, which is held, instead.
//! - **Done**: nothing in the middle (the roles' spokes have it all), and
//!   in the box the score, large ("7.10", "level 7, shuttle 10" under it),
//!   the distance and time, "See the result" (once the
//!   result is on the phone: at once for a test the phone ran alone, after
//!   the sync for the watch's) and "New test". A test that ended on the
//!   watch while the phone wasn't hearing it has no score until the
//!   watch's result comes (`Finished::unheard`); one cancelled on the
//!   watch is back to Ready, which says so. Leaving the page is done with
//!   the test: it's Ready on coming back.
//!
//! Ready and counting down, the whole test's ring is its levels, empty;
//! done, it is the levels reached.
//!
//! In every state, the runner's personal best on the test type set (its
//! course, speeds and treadmill setting: [`personal_best`], Results' Best)
//! is marked on the whole test's ring where the fill is when the test
//! reaches it, in purple: a tick across the ring, and "PB 9.4"
//! inside it as a spoke, as a role's standard is, among theirs when they're on
//! (`ring_text::pb_mark`). It turns green once the test reaches it (done,
//! by the score). A best past the levels the ring shows appears when the
//! ring grows to its level. So are the best of today, "Today 8.8", and the
//! best of the last day before today with a test of this type, "Last 9.1"
//! ([`bests`]; Chris, 30 Dec); a test just done counts in today's.
//!
//! With Settings' "Police role levels on the rings" on (with any test; it
//! goes on by itself when the UK police test is chosen), the police roles'
//! standards are marked on the rings in every state
//! (`ui/ring_text.rs`). On the outer ring, those of the level it shows: a
//! tick at each and its name in the ring's band, the gaps between segments
//! closed under the text. On the innermost, those of the levels it shows:
//! a tick at each, and its name inside the circle as a spoke
//! (`ring_text::spokes`, `ring_text::paint_spokes`) that keeps clear of
//! what's written in the middle ([`avoid`]), none of that ring's gaps
//! closed, in orange, which the levels' numbers are written over. A tick
//! at a gap is drawn just past it, so the gap always shows
//! (`ring_text::Segments::line_at`). A standard the test has achieved (`ring_text::achieved`) is
//! green on both. With it off, the rings are drawn as they always were.
//!
//! The rings are drawn with the painter (thick polylines, straight ends), as
//! large as the page is wide (up to [`RING_MAX`]; their widths and radii
//! are [`geometry`]'s, and the text in the middle is sized for the room
//! inside the third, [`MIDDLE`]), and redrawn every frame while a test counts
//! down or runs (`App::show` asks for it). The app tells the engine when
//! this page shows and when it goes (`run::Input::Page`, which drives
//! `beeptest-live`), and the engine keeps the screen on while a test counts
//! down or runs. A tap does one thing: the Start ring takes a
//! tap only while the page is ready and has been for [`SETTLE_S`], and so do
//! the buttons of each state, so a double tap on Start (or on Finish) can't
//! start a second test (or open what comes after).

use super::chart;
use super::heart::Fill;
use super::ring_buttons::{self, Button, Corner, Look};
use super::ring_text::{self, Segments};
use super::status::{self, Dot};
use super::{AMBER, App, BOLD, GREEN, Page, RED, card, medium, text_scale};
use crate::beeplog;
use crate::platform;
use crate::run::{self, Finished, Phase, Snapshot, WatchLine};
use crate::store::{Entry, RingLevels};
use crate::sync::Input;
use crate::tables::{self, Intervals, Point, Prog, Score};
use egui::{Color32, FontFamily, FontId, Pos2, RichText, Sense, Shape, Stroke, Vec2};
use std::cmp::Ordering;
use std::f32::consts::TAU;

/// The rings' widest, points.
pub const RING_MAX: f32 = 340.0;
/// How thick the level's ring and the shuttle's are, how thick the whole
/// test's is (wide: its height is the heart rate, `ui/heart.rs`), and how
/// far apart they are, as fractions of the rings' size.
const RING_W: f32 = 0.045;
const TEST_RING_W: f32 = 0.11;
const RING_GAP: f32 = 0.01;
/// How much smaller the middle's text is, and nearer the centre, for the
/// room the wide ring leaves it: the longest of it (a "21.21", a countdown
/// from 10) still fits inside.
const MIDDLE: f32 = 0.86;
/// Paused, with a watch whose Beep Test can't be.
const NO_WATCH_PAUSE: &str = "The watch's Beep Test is too old to pause, so its test goes on: \
     Rejoin, or Finish. Update it to resume from where you paused.";
/// What the box calls the level in a step back of alternating levels.
pub(crate) const STEP_BACK: &str = "Step back";
/// The gap between two segments of a ring (a level's shuttles, the test's
/// levels), points: just enough to tell them apart.
const SEGMENT_GAP: f32 = 2.0;
/// How strong the segments' numbers are written, of the labels' ink.
const NUMBER_INK: f32 = 0.7;
/// How strong the paused rings' going on is ([`faded`]): of its colour, over
/// the ring's track.
const FADED: f32 = 0.4;
/// The least of the whole test's ring's width that going on takes: a heart
/// resting in a pause is soon under zone 1, which has no height, and the
/// ring would seem to have stopped.
const FADED_LEAST: f32 = 0.1;
/// How much of the text's colour is over what was run where the faded ring
/// has gone round again.
const TWICE: f32 = 0.15;
/// How long a state has to have shown before its buttons take a tap, s
/// (the page's own time).
pub const SETTLE_S: f64 = 0.4;

/// The page's own state.
#[derive(Debug, Default)]
pub(crate) struct State {
    /// The phase last drawn (and whether it was paused), and when it began
    /// (egui's time).
    phase: Option<((Phase, bool), f64)>,
    /// When the button being held was pressed.
    held: Option<f64>,
    /// The rings' buttons were scrolled off the screen in the last frame.
    away: bool,
}

impl State {
    /// Notes what's drawn at `now`: whether it has shown long enough for a
    /// tap to count.
    fn see(&mut self, s: &Snapshot, now: f64) -> bool {
        let phase = (s.phase, s.paused.is_some());
        if self.phase.is_none_or(|(p, _)| p != phase) {
            self.phase = Some((phase, now));
        }
        self.settled(now)
    }

    /// Whether the phase has shown long enough for a tap to count.
    fn settled(&self, now: f64) -> bool {
        self.phase.is_some_and(|(_, at)| now - at >= SETTLE_S)
    }
}

/// The ring's size for a page `width` wide: a little less than all of it,
/// for the buttons in the corners.
pub(crate) fn ring_size(width: f32) -> f32 {
    (width * 0.92).clamp(120.0, RING_MAX)
}

/// The test's course and speeds: "20 m · 8.0, 9.0, 9.5... km/h", and
/// " · Treadmill" on one.
pub(crate) fn test_words(m: u32, p: Prog, gps: bool, tm: bool) -> String {
    let gps = if gps { " · GPS speed" } else { "" };
    if let Some(iv) = p.intervals() {
        return format!("Intervals · {}{gps}", iv.words());
    }
    let tm = if tm { " · Treadmill" } else { "" };
    format!("{m} m · {}{gps}{tm}", tables::speeds_text(p))
}

/// Treadmill mode: level `level`'s speed and incline, what to set the
/// treadmill to: "8.0 kmh · 1.3%".
pub(crate) fn treadmill_words(s: &Snapshot, level: u32) -> String {
    format!(
        "{} kmh · {}",
        tables::speed_text_for(tables::speed(level, s.p), s.p),
        tables::incline_text(tables::incline(s.m, level, s.p, s.tm))
    )
}

/// While a level runs (not the test's last): the level after it, whose
/// speed (and on a treadmill incline) to set at its beeps. Alternating
/// levels go back as well as on.
pub(crate) fn next_level(s: &Snapshot) -> Option<u32> {
    s.next.filter(|_| s.phase == Phase::Running)
}

/// A level's incline under its speed, as large as the heart rate's
/// percentage.
fn incline_line(ui: &mut egui::Ui, s: &Snapshot, level: u32) {
    ui.vertical_centered(|ui| {
        let mut job = egui::text::LayoutJob::default();
        let color = ui.visuals().strong_text_color();
        job.append(
            &tables::incline_text(tables::incline(s.m, level, s.p, s.tm)),
            0.0,
            egui::TextFormat::simple(medium(22.0), color),
        );
        job.append(
            "  incline",
            0.0,
            egui::TextFormat::simple(FontId::proportional(13.0 * text_scale()), color),
        );
        job.halign = egui::Align::Center;
        ui.add(egui::Label::new(job).wrap());
    });
}

/// What the line about the watch says, and its dot.
pub(crate) fn watch_words(line: WatchLine, active: bool) -> (Dot, &'static str) {
    match line {
        WatchLine::InStep if active => (Dot::Green, "In step with the watch"),
        WatchLine::InStep => (
            Dot::Green,
            "In step with the watch: a test started here starts on the watch too, with its \
             heart rate.",
        ),
        WatchLine::Joining => (Dot::Amber, "Waiting for the watch to join..."),
        WatchLine::Lost => (
            Dot::Amber,
            "Lost the watch: carrying on by the phone's clock, without heart rate.",
        ),
        WatchLine::Alone => (
            Dot::Off,
            "On the phone alone: the watch didn't join this test, so no heart rate.",
        ),
        WatchLine::NotConnected if active => (Dot::Off, "On the phone alone, with no heart rate."),
        WatchLine::NotConnected => (
            Dot::Off,
            "The watch isn't connected, so the phone runs the test alone, with no heart rate.",
        ),
        WatchLine::NeedsUpdate => (
            Dot::Amber,
            "The watch's Beep Test is too old to run tests with the phone: update it. Until \
             then the phone runs them alone, with no heart rate.",
        ),
    }
}

/// What the ring says, for TalkBack and the tests (the ring's own text is
/// painted), `levels` being how many the whole test's ring shows
/// ([`level_segments`]).
pub(crate) fn ring_label(s: &Snapshot, levels: u32) -> String {
    match s.phase {
        Phase::Ready => "Start".into(),
        Phase::Countdown => format!("Get ready: {}", countdown_number(s.left)),
        Phase::Running if s.p.intervals().is_some() && s.level == 0 => {
            format!("Warm-up, {} left", time_left(s.left))
        }
        Phase::Running if let Some(iv) = s.p.intervals() => format!(
            "Interval {} of {levels}, {}, {} left",
            iv.of_part(s.level, s.shuttle),
            part_name(s.shuttle).to_lowercase(),
            time_left(s.left)
        ),
        Phase::Running => format!(
            "{} {} of {levels}, shuttle {}, {} left",
            if s.back_from.is_some() {
                "Back to level"
            } else {
                "Level"
            },
            s.level,
            shuttle_words(s),
            seconds_left(s.left)
        ),
        Phase::Done => match &s.result {
            Some(r) if r.unheard => "Done: ended on the watch".into(),
            Some(r) => format!("Done: {}", r.score_text()),
            None => "Done".into(),
        },
    }
}

/// The countdown's number: the whole seconds still to go, 1 at the least.
pub(crate) fn countdown_number(left: f64) -> u32 {
    (left.max(0.0).ceil() as u32).max(1)
}

/// The shuttle being run, of the level's: "3/9".
pub(crate) fn shuttle_words(s: &Snapshot) -> String {
    format!("{}/{}", (s.shuttle + 1).min(s.shuttles), s.shuttles)
}

/// The level and the shuttle being run as one, and the level's shuttles
/// after it: "2.8" and "/10".
pub(crate) fn level_words(s: &Snapshot) -> (String, String) {
    (
        format!("{}.{}", s.level, (s.shuttle + 1).min(s.shuttles)),
        format!("/{}", s.shuttles),
    )
}

/// An interval's two parts, its shuttles: its hard one and its recovery.
pub(crate) fn part_name(shuttle: u32) -> &'static str {
    if shuttle == 0 { "Hard" } else { "Recover" }
}

/// Where interval training is, for Resume and Rejoin: "hard 2", "easy 2",
/// "warm-up".
fn part_at(iv: Intervals, level: u32, shuttle: u32) -> String {
    if level == 0 {
        return "warm-up".into();
    }
    format!(
        "{} {}",
        if shuttle == 0 { "hard" } else { "easy" },
        iv.of_part(level, shuttle)
    )
}

/// The time left in an interval's part, counting down whole seconds: "2:31".
pub(crate) fn time_left(left: f64) -> String {
    super::duration(left.max(0.0).ceil())
}

/// The seconds left in the shuttle: "4.2 s".
pub(crate) fn seconds_left(left: f64) -> String {
    format!("{:.1} s", left.max(0.0))
}

/// The same under the shuttle, in the box under the rings: "4.2 s to the
/// beep".
pub(crate) fn beep_words(left: f64) -> String {
    format!("{} to the beep", seconds_left(left))
}

/// The part of the shuttle's ring (the middle one) that is drawn, as (from,
/// to) fractions of
/// the circle clockwise from twelve o'clock. The countdown drains it: what
/// is left of it runs up to twelve. Then the shuttles take turns, so the
/// ring doesn't jump back to full at a beep: the first shuttle of a level
/// fills it from twelve o'clock round, the next drains it the same way
/// round, and so on through the level (by the shuttles run in it: an even
/// count fills, an odd one drains). So every level's first shuttle fills;
/// after a level with an odd count of shuttles, which ends full, that
/// means starting again from empty. Full when ready or done.
pub(crate) fn shuttle_arc(s: &Snapshot) -> (f32, f32) {
    let into = if s.dur > 0.0 {
        (1.0 - s.left / s.dur).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    match s.phase {
        Phase::Ready | Phase::Done => (0.0, 1.0),
        Phase::Countdown => (into, 1.0),
        Phase::Running if s.shuttle.is_multiple_of(2) => (0.0, into),
        Phase::Running => (into, 1.0),
    }
}

/// Whether it's interval training's warm-up that's being run, or about to
/// be. The interval's ring isn't the interval's then: it goes round once
/// with the shuttle's ring inside it (Chris, 2 Jan).
fn warming(s: &Snapshot) -> bool {
    let first = matches!(s.phase, Phase::Ready | Phase::Countdown) || s.level == 0;
    first && s.p.intervals().is_some_and(|iv| iv.warm > 0)
}

/// What the outer ring goes round for in interval training: when it began,
/// s into the session, its parts (how long each is, s) and how many of them
/// are run.
#[derive(Debug, Clone, PartialEq)]
struct Lap {
    from: f64,
    parts: Vec<u16>,
    run: u32,
}

impl Lap {
    /// The one `s` is in: the warm-up ([`warming`]); an interval, its hard
    /// part and its recovery; the last one planned, its hard part alone; an
    /// extra one, the recovery before it and its hard part (Chris, 2 Jan).
    fn of(s: &Snapshot, iv: Intervals) -> Lap {
        if warming(s) {
            return Lap {
                from: 0.0,
                parts: vec![iv.warm],
                run: 0,
            };
        }
        let started = matches!(s.phase, Phase::Running | Phase::Done);
        let (level, shuttle) = if started {
            (s.level.max(1), s.shuttle.min(1))
        } else {
            (1, 0)
        };
        // (Done, a recovery that was going on isn't the start of another.)
        let n = match s.phase {
            Phase::Running => iv.of_part(level, shuttle),
            _ => level,
        };
        let sets = u32::from(iv.sets);
        let start = tables::level_start(s.m, n, s.p);
        let (from, parts, run) = match n.cmp(&sets) {
            Ordering::Less => (start, vec![iv.work, iv.rest], shuttle),
            Ordering::Equal => (start, vec![iv.work], shuttle),
            Ordering::Greater => (
                start - f64::from(iv.rest),
                vec![iv.rest, iv.work],
                u32::from(n == level) + if n == level { shuttle } else { 0 },
            ),
        };
        Lap { from, parts, run }
    }

    /// How long its first `k` parts are, s.
    fn first(&self, k: u32) -> f64 {
        let parts = self.parts.iter().take(k as usize);
        parts.map(|&s| f64::from(s)).sum()
    }

    fn long(&self) -> f64 {
        self.first(self.parts.len() as u32)
    }

    fn seg(&self, r: f32) -> Segments {
        match *self.parts {
            [a, b] => Segments::parts(0, a, b, 2, r, SEGMENT_GAP),
            _ => Segments::new(1, r, SEGMENT_GAP),
        }
    }
}

/// The level's ring's (the outer one's) segments: how many (the level's
/// shuttles), how many
/// are run, and how far into the next it is (0 to 1).
///
/// In interval training they're the parts it goes round for ([`Lap`]).
pub(crate) fn segments(s: &Snapshot) -> (u32, u32, f32) {
    let (n, run) = match s.p.intervals() {
        Some(iv) => {
            let lap = Lap::of(s, iv);
            (lap.parts.len() as u32, lap.run)
        }
        None if s.level == 0 => (s.shuttles.max(1), 0),
        None => (s.shuttles.max(1), s.shuttle),
    };
    match s.phase {
        Phase::Running => {
            let into = if s.dur > 0.0 {
                (1.0 - s.left / s.dur).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            (n, run.min(n), into)
        }
        Phase::Done => (n, run.min(n), 0.0),
        Phase::Ready | Phase::Countdown => (n, 0, 0.0),
    }
}

/// How many levels the whole test's ring shows before the test passes them
/// (Settings' "Test ring levels"): the number set, or for My best
/// the highest level reached so far ([`my_best`] on `results`, for a test
/// on an `m` metre course at speeds `p`), 10 with no results.
pub(crate) fn ring_levels<'a>(
    set: RingLevels,
    results: impl IntoIterator<Item = &'a Entry>,
    m: u32,
    p: Prog,
) -> u32 {
    match set {
        RingLevels::Levels(n) => n,
        RingLevels::Best => my_best(results, m, p).unwrap_or(RingLevels::DEFAULT),
    }
}

/// The highest level reached in `results` on an `m` metre course at speeds
/// `p`; with none on that test, on any; `None` with no results at all.
pub(crate) fn my_best<'a>(
    results: impl IntoIterator<Item = &'a Entry>,
    m: u32,
    p: Prog,
) -> Option<u32> {
    let (mut same, mut any) = (None, None);
    // (Interval training has no levels.)
    for e in results.into_iter().filter(|e| e.p.intervals().is_none()) {
        any = any.max(Some(e.l));
        if (e.m, e.p) == (m, p) {
            same = same.max(Some(e.l));
        }
    }
    same.or(any).map(|l| l.max(1))
}

/// The whole test's ring: how many levels it shows, how many are run, and
/// how far into the next it is (0 to 1). It shows `n` levels
/// ([`ring_levels`]), but never fewer than the level being run (or
/// reached, done), so it grows a segment a level past them, and never
/// more than the test has (21, the police test's 13). The level being run
/// fills by its shuttles: those run and the part of the one being run. In a
/// step back of alternating levels, the levels reached stay full.
/// Ready and counting down: none run; done: what was reached. Paused, it
/// grows to the level the test would be in by now, as it would have.
pub(crate) fn level_segments(s: &Snapshot, n: u32) -> (u32, u32, f32) {
    let reached = |s: &Snapshot| match s.phase {
        // (An interval stopped as it began isn't one.)
        Phase::Done if s.p.intervals().is_some() && s.shuttle == 0 => s.level.saturating_sub(1),
        // (A recovery past the last one planned is on the way to another.)
        Phase::Running if let Some(iv) = s.p.intervals() => iv.of_part(s.level, s.shuttle),
        Phase::Running | Phase::Done => s.back_from.unwrap_or(s.level),
        Phase::Ready | Phase::Countdown => 0,
    };
    let by_now = s.by_now().as_ref().map_or(0, reached);
    let reached = reached(s);
    let shown = n
        .max(reached)
        .max(by_now)
        .clamp(1, tables::levels(s.p).max(1));
    let of_level = |shuttles: f32| (shuttles / s.shuttles.max(1) as f32).clamp(0.0, 1.0);
    // (An interval fills by its time: its two parts aren't as long.)
    if let Some(iv) = s.p.intervals() {
        let before = if s.shuttle > 0 {
            f32::from(iv.work)
        } else {
            0.0
        };
        let (into, run) = match s.phase {
            Phase::Running => (before + (s.dur - s.left) as f32, s.level),
            Phase::Done => (before, s.level),
            _ => return (shown, 0, 0.0),
        };
        // (Nothing of them yet in the warm-up, level 0.)
        let into = if run == 0 { 0.0 } else { into };
        let run = run.saturating_sub(1).min(shown);
        return (shown, run, (into / iv.each() as f32).clamp(0.0, 1.0));
    }
    match s.phase {
        Phase::Running if s.back_from.is_some() => (shown, reached.min(shown), 0.0),
        Phase::Running => {
            let run = s.level.saturating_sub(1).min(shown);
            (shown, run, of_level(s.shuttle as f32 + shuttle_part(s)))
        }
        // (A result still to come from the watch has no level yet.)
        Phase::Done if s.level > 0 => {
            let run = (s.level - 1).min(shown);
            (shown, run, of_level(s.shuttle as f32))
        }
        _ => (shown, 0, 0.0),
    }
}

/// Paused: where the test would be by now ([`Snapshot::by_now`]), which the
/// rings go on to, faded (Chris, 30 Dec), under what was run. The level's
/// ring keeps the paused level's segments, so once it would be in another
/// level it shows how much of that is run.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Faded {
    /// The shuttle's ring, as [`shuttle_arc`]; whole once the test is over.
    pub shuttle: (f32, f32),
    /// The level's ring, as [`segments`]: how many of the paused level's
    /// segments, and how far into the next.
    pub level: (u32, f32),
    /// The whole test's: how many of its segments ([`test_ring`]), and how
    /// far into the next.
    pub test: (u32, f32),
}

/// How far a ring of segments is filled ([`Segments::filled`]), and goes on
/// faded.
type Filled = ((u32, f32, bool), Option<(u32, f32)>);

/// When segment `i` of a ring began, seconds into the test, and how long it
/// takes.
type Span<'a> = &'a dyn Fn(u32) -> (f64, f64);

/// The paused test `s`'s, its whole test's ring showing `n` levels or more.
pub(crate) fn faded(s: &Snapshot, n: u32) -> Option<Faded> {
    let now = s.by_now()?;
    let of = segments(s).0;
    let (shuttles, run, into) = segments(&now);
    let share = match s.p.intervals() {
        Some(iv) => {
            let (was, now) = (Lap::of(s, iv), Lap::of(&now, iv));
            let part = now.first(run + 1) - now.first(run);
            let share = (now.first(run) + f64::from(into) * part) / now.long();
            // (By how much of it is over, should its parts be others.)
            let at = share * was.long();
            let i = (1..of).take_while(|&i| was.first(i) <= at + 1e-3).count() as u32;
            let part = was.first(i + 1) - was.first(i);
            i as f32 + ((at - was.first(i)) / part) as f32
        }
        _ => (run as f32 + into) / shuttles as f32 * of as f32,
    };
    let whole = (share + 1e-3).floor().min(of as f32);
    let (_, (levels, into, _)) = test_ring(&now, n, 1.0);
    Some(Faded {
        shuttle: if s.paused.as_ref().is_some_and(|p| p.now.is_none()) {
            (0.0, 1.0)
        } else {
            shuttle_arc(&now)
        },
        level: (whole as u32, (share - whole).max(0.0)),
        test: (levels, into),
    })
}

/// The whole test's ring (radius `r`), `n` levels of it or more
/// ([`level_segments`]), and its fill: how many of its segments are run,
/// how far into the next it is, and whether that's shown. A segment a level;
/// with alternating levels one a step back too, in the order they're run,
/// filled as it's run (the step back being run is there, whether or not the
/// ring goes on to the level after it).
fn test_ring(s: &Snapshot, n: u32, r: f32) -> (Segments, (u32, f32, bool)) {
    let by_now = s.by_now();
    let (shown, run, into) = level_segments(s, n);
    let part = matches!(s.phase, Phase::Running | Phase::Done);
    if let Some(iv) = s.p.intervals() {
        let seg = Segments::session(iv, shown, r, SEGMENT_GAP);
        // The parts run, and how far into the next: done, by how long it ran
        // (the score is only the last part run to its end).
        let (run, into) = match (s.phase, &s.result) {
            (Phase::Running, _) => (s.total, shuttle_part(s)),
            (Phase::Done, Some(r)) => {
                let at = tables::position(s.m, r.dur, s.p);
                let long = at.next_at - at.shuttle_start;
                let into = if long > 0.0 {
                    (r.dur - at.shuttle_start) / long
                } else {
                    0.0
                };
                (at.total, into.clamp(0.0, 1.0) as f32)
            }
            _ => (0, 0.0),
        };
        let fill = if run < seg.n {
            (run, into)
        } else {
            (seg.n, 0.0)
        };
        return (seg, (fill.0, fill.1, part));
    }
    let Some(alt) = s.p.alt() else {
        return (Segments::new(shown, r, SEGMENT_GAP), (run, into, part));
    };
    let back = s.back_from.filter(|_| s.phase == Phase::Running);
    let past = [Some(s), by_now.as_ref()]
        .into_iter()
        .flatten()
        .any(|s| s.phase == Phase::Running && s.back_from == Some(shown));
    let seg = Segments::alternating(shown, past, alt, r, SEGMENT_GAP);
    let fill = match back {
        Some(from) => {
            let done = s.shuttle as f32 + shuttle_part(s);
            let into = (done / s.shuttles.max(1) as f32).clamp(0.0, 1.0);
            (seg.of_level(from) + 1, into)
        }
        // (A level's 0 scores the level before run to its end; what was run
        // of the step back after it, the distance says.)
        None if s.phase == Phase::Done && run > 0 && into == 0.0 => {
            let back = s.result.as_ref().map_or(0, |r| r.point().back);
            let score = Score {
                level: s.level,
                shuttle: 0,
            };
            let of = tables::step_back(s.m, s.p, score).unwrap_or(1);
            (seg.of_level(run) + 1, back as f32 / of as f32)
        }
        None => (if run > 0 { seg.of_level(run + 1) } else { 0 }, into),
    };
    (seg, (fill.0, fill.1, part))
}

/// When the shuttle's ring began to fill, s into the test, and how long it
/// took: as the shuttle being run began, or as the one before did, and it's
/// draining now.
fn shuttle_filled(s: &Snapshot) -> (f64, f64) {
    let began = s.t - (s.dur - s.left);
    if s.shuttle.is_multiple_of(2) {
        (began, s.dur)
    } else {
        // (A recovery drains the hard part, which isn't as long.)
        let dur = s.p.intervals().map_or(s.dur, |iv| f64::from(iv.work));
        (began - dur, dur)
    }
}

/// How much of the shuttle being run is, 0 to 1.
fn shuttle_part(s: &Snapshot) -> f32 {
    if s.dur > 0.0 {
        (1.0 - s.left / s.dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// The runner's personal best on the test `s` shows: how far the best
/// result (`View::bests`, an edited score's) got, of its type, its course,
/// speeds and treadmill setting (`Entry::kind`), as Results' Best is.
pub(crate) fn personal_best(view: &super::View, s: &Snapshot) -> Option<Point> {
    let f = view.bests.get(&(s.m, s.p, crate::link::tm_kind(s.tm)))?;
    Some(view.result(f)?.entry.point())
}

/// The runner's own bests on the test `s` shows ([`personal_best`]'s
/// type), on the day `today` ([`crate::health::local_day`]): of all time,
/// of that day, and of the last day before it with a test of this type.
pub(crate) fn bests(
    view: &super::View,
    s: &Snapshot,
    today: Option<crate::health::Day>,
) -> ring_text::Bests {
    let kind = (s.m, s.p, crate::link::tm_kind(s.tm));
    let days = today.zip(view.days.get(&kind));
    ring_text::Bests {
        pb: personal_best(view, s),
        today: days.and_then(|(today, days)| days.get(&today).copied()),
        last: days.and_then(|(today, days)| Some(*days.range(..today).next_back()?.1)),
    }
}

/// Draws the page.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let s = platform::test_snapshot(&app.view.watch, &app.view.settings);
    let now = ui.input(|i| i.time);
    let settled = app.test.see(&s, now);
    if !settled {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    ui.add_space(4.0);
    let n = match s.p.intervals() {
        // The intervals planned, and one more for each past them.
        Some(iv) => iv.sets.into(),
        None => ring_levels(
            app.view.settings.ring,
            app.view.results.iter().map(|r| &r.entry),
            s.m,
            s.p,
        ),
    };
    let here = (s.result.as_ref())
        .and_then(|r| r.f.as_deref())
        .is_some_and(|f| app.view.result(f).is_some());
    let buttons = buttons(&s, here);
    let mut held = app.test.held;
    let (start, tapped, away) = {
        // The rings' colours: the heart rate through the test, as a
        // percentage of the runner's own (`ui/heart.rs`).
        let (trail, heart) = (&app.heart.trail, &app.view.heart);
        // (Interval training has no levels to reach.)
        let labels = match s.p.intervals() {
            Some(_) => Vec::new(),
            None => app.view.settings.labels(),
        };
        let pulse = Pulse {
            percent: &|t| trail.percent_at(heart, t),
            zones: heart.max.is_some(),
            heard: trail.heard() && heart.max.is_some(),
            top: super::heart::band_top(trail.peak_percent(heart)),
        };
        let today = crate::health::local_day(crate::health::now_s());
        let bests = bests(&app.view, &s, today);
        rings(
            ui,
            &s,
            n,
            app.menu_button,
            (&buttons, app.view.settings.round),
            (settled, &mut held),
            (&labels, bests),
            &pulse,
        )
    };
    app.test.held = held;
    app.test.away = away && s.phase == Phase::Running;
    if let Some(a) = tapped {
        act(app, a, &s);
    }
    ui.add_space(8.0);
    match s.phase {
        Phase::Ready => {
            if start {
                platform::dispatch(Input::Test(run::Input::Start));
            }
            ready(app, ui, &s);
        }
        Phase::Countdown => {
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                test_line(ui, &s);
                status::line(ui);
                watch_line(ui, &s);
            });
        }
        Phase::Running => {
            let stats = app.heart.trail.stats();
            readings(ui, &s, &app.view.heart, stats);
            let trail = &app.heart.trail;
            graph(ui, &s, &app.view.heart, (&trail.series(), &trail.aside()));
            watch_line(ui, &s);
            if s.paused.as_ref().is_some_and(|p| !p.can_resume) {
                ui.add(
                    egui::Label::new(
                        RichText::new(NO_WATCH_PAUSE)
                            .small()
                            .color(status::amber_text(ui)),
                    )
                    .wrap(),
                );
            }
        }
        Phase::Done => done(app, ui, &s, here),
    }
}

/// What a button round the rings does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Act {
    Settings,
    Cancel,
    Pause,
    Delete,
    Finish,
    Resume,
    Rejoin,
    New,
    See,
}

/// The buttons in the corners round the rings (`ui/ring_buttons.rs`): only
/// Settings when ready (the rings are Start), at the top right, where it is
/// when done too (Chris, 1 Jan), Cancel in the countdown. Running, only Pause; paused, one a corner: Resume at the bottom left, on from where the
/// test was paused, Rejoin in Pause's place, on from where it would be by now, each
/// with the level and shuttle that is, and above them Finish, and Delete,
/// which is held, not tapped (Chris, 29 Dec). Done, See the result (`here`:
/// it's on the phone) at the bottom left and New test at the bottom right,
/// where it is without a result too (Chris, 1 Jan).
pub(crate) fn buttons(s: &Snapshot, here: bool) -> Vec<(Act, Button)> {
    use Corner::*;
    let enabled = |b: Button, enabled| Button { enabled, ..b };
    let settings = || {
        (
            Act::Settings,
            Button::new(TopRight, "Settings", Look::Plain),
        )
    };
    match (s.phase, &s.paused) {
        (Phase::Ready, _) => vec![settings()],
        (Phase::Countdown, _) => {
            vec![(Act::Cancel, Button::new(BottomLeft, "Cancel", Look::Plain))]
        }
        (Phase::Running, None) => {
            vec![(Act::Pause, Button::new(BottomRight, "Pause", Look::Plain))]
        }
        (Phase::Running, Some(p)) => {
            let rejoin = match p.now {
                // (`shuttle`: counted from 1, as the box's.)
                Some((level, shuttle)) => match s.p.intervals() {
                    Some(iv) => {
                        format!("Rejoin {}", part_at(iv, level, shuttle.saturating_sub(1)))
                    }
                    None => format!("Rejoin at {level}.{shuttle}"),
                },
                None => "Rejoin over".into(),
            };
            vec![
                (
                    Act::Delete,
                    Button {
                        hold: true,
                        ..Button::new(TopLeft, "Delete hold", Look::Delete)
                    },
                ),
                (Act::Finish, Button::new(TopRight, "Finish", Look::Finish)),
                (
                    Act::Resume,
                    enabled(
                        Button::new(BottomLeft, resume_words(s), Look::Plain),
                        p.can_resume,
                    ),
                ),
                (
                    Act::Rejoin,
                    enabled(
                        Button::new(BottomRight, rejoin, Look::Plain),
                        p.now.is_some(),
                    ),
                ),
            ]
        }
        (Phase::Done, _) if s.result.is_none() => {
            vec![
                settings(),
                (Act::New, Button::new(BottomRight, "New test", Look::Main)),
            ]
        }
        (Phase::Done, _) => vec![
            settings(),
            (
                Act::See,
                enabled(Button::new(BottomLeft, "See the result", Look::Main), here),
            ),
            (Act::New, Button::new(BottomRight, "New test", Look::Plain)),
        ],
    }
}

/// Resume's words: "Resume at 2.8", "Resume hard 2".
fn resume_words(s: &Snapshot) -> String {
    match s.p.intervals() {
        Some(iv) => format!("Resume {}", part_at(iv, s.level, s.shuttle)),
        None => format!("Resume at {}", level_words(s).0),
    }
}

/// Does what a button says.
fn act(app: &mut App, act: Act, s: &Snapshot) {
    let input = match act {
        Act::Cancel | Act::Delete => run::Input::Stop { cancel: true },
        Act::Finish => run::Input::Stop { cancel: false },
        Act::Pause => run::Input::Pause,
        Act::Resume => run::Input::Resume { rejoin: false },
        Act::Rejoin => run::Input::Resume { rejoin: true },
        Act::New => run::Input::New,
        Act::Settings => {
            app.open(Page::Settings);
            return;
        }
        Act::See => {
            if let Some(f) = s.result.as_ref().and_then(|r| r.f.clone()) {
                app.open(Page::Result(f));
            }
            return;
        }
    };
    platform::dispatch(Input::Test(input));
}

/// While a test runs and the page is scrolled so far that the rings'
/// buttons are off the screen, Pause at its foot (paused: Finish and
/// Resume), as pausing can't wait for a scroll back up. `bottom` is the
/// navigation bar's height. Shown before the page (a panel of `ctx`).
pub(super) fn foot_buttons(app: &mut App, ctx: &egui::Context, bottom: f32) {
    if !app.test.away {
        return;
    }
    let s = platform::test_snapshot(&app.view.watch, &app.view.settings);
    if s.phase != Phase::Running {
        return;
    }
    let settled = app.test.see(&s, ctx.input(|i| i.time));
    let fill = ctx.style().visuals.panel_fill;
    egui::TopBottomPanel::bottom("test_buttons")
        .frame(egui::Frame::new().fill(fill).inner_margin(egui::Margin {
            left: super::MARGIN as i8,
            right: super::MARGIN as i8,
            top: 8,
            bottom: (8.0 + bottom).min(f32::from(i8::MAX)) as i8,
        }))
        .show_separator_line(false)
        .show(ctx, |ui| {
            let Some(p) = &s.paused else {
                if super::primary(ui, "Pause") && settled {
                    act(app, Act::Pause, &s);
                    // To the buttons there are now.
                    app.to_top = true;
                }
                return;
            };
            ui.columns(2, |cols| {
                if super::secondary(&mut cols[0], "Finish", None) && settled {
                    act(app, Act::Finish, &s);
                }
                cols[1].add_enabled_ui(p.can_resume, |ui| {
                    if super::primary(ui, &resume_words(&s)) && settled {
                        act(app, Act::Resume, &s);
                    }
                });
            });
        });
}

/// Ready: what will run, and the watch.
fn ready(app: &mut App, ui: &mut egui::Ui, s: &Snapshot) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if s.cancelled_on_watch {
            ui.add(
                egui::Label::new(
                    RichText::new("The last test was cancelled on the watch: nothing was saved.")
                        .small()
                        .color(status::amber_text(ui)),
                )
                .wrap(),
            );
        }
        let change = ui
            .horizontal(|ui| {
                ui.label(RichText::new("The next test").small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.link("Change").clicked()
                })
                .inner
            })
            .inner;
        if change {
            app.open(Page::Settings);
        }
        if s.p.intervals().is_some() {
            test_line(ui, s);
        } else if super::levels::line_with_button(
            ui,
            RichText::new(test_words(s.m, s.p, s.gps, s.treadmill())),
        ) {
            app.show_levels(s.m, s.p);
        }
        status::line(ui);
        watch_line(ui, s);
        if s.watch == WatchLine::NeedsUpdate {
            super::watch::update_offer(ui, &app.view.watch, false);
        }
    });
}

/// The test's course and speeds.
fn test_line(ui: &mut egui::Ui, s: &Snapshot) {
    ui.add(egui::Label::new(test_words(s.m, s.p, s.gps, s.treadmill())).wrap());
}

/// The line about the watch: a dot and a few words.
fn watch_line(ui: &mut egui::Ui, s: &Snapshot) {
    let (dot, words) = watch_words(s.watch, s.active());
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), Sense::hover());
        ui.painter().circle_filled(
            Pos2::new(rect.center().x, rect.min.y + 10.0),
            5.0,
            dot.color(),
        );
        let text = RichText::new(words).small();
        let text = match dot {
            Dot::Amber => text.color(status::amber_text(ui)),
            Dot::Green => text,
            _ => text.weak(),
        };
        ui.add(egui::Label::new(text).wrap());
    });
}

/// A zone beside the percentage: "Zone 4" ("Below zone 1" under it).
pub(crate) fn zone_words(zone: u8) -> String {
    if zone == 0 {
        "Below zone 1".into()
    } else {
        format!("Zone {zone}")
    }
}

/// The level and the shuttle as one ("2.8", with the level's shuttles
/// small and grey after it, "/10", and the seconds to the beep under it),
/// which the rings draw but don't say, and beside it the distance with the
/// time under it; then the level's speed and the next level's
/// ([`level_speeds`]); then the heart rate (with its
/// percentage and zone, once Settings has a maximum) and the test's
/// average heart rate so far, its lowest and highest under it (`stats`)
/// (Chris, 17 Dec).
fn readings(
    ui: &mut egui::Ui,
    s: &Snapshot,
    heart: &crate::heart::Heart,
    stats: Option<super::heart::Stats>,
) {
    // A rate of the test so far and the colour of the zone it's in, as the
    // heart rate's percentage is (plain with no maximum set).
    let rate = |ui: &egui::Ui, bpm: Option<u32>| {
        let color = bpm
            .and_then(|b| heart.percent(b))
            .map(|p| super::heart::zone_color(ui, crate::heart::zone(p)));
        (
            bpm.map_or_else(|| "--".to_string(), |b| b.to_string()),
            color,
        )
    };
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let iv = s.p.intervals();
        // (Past those planned, each is an extra one.)
        let n = iv.map_or(0, |iv| iv.of_part(s.level, s.shuttle));
        ui.columns(2, |cols| {
            let (at, of) = match iv {
                Some(iv) if n > u32::from(iv.sets) => (n.to_string(), String::new()),
                Some(iv) => (n.to_string(), format!("/{}", iv.sets)),
                None => level_words(s),
            };
            reading(
                &mut cols[0],
                Reading {
                    name: if let Some(iv) = iv {
                        match (s.paused.is_some(), n > u32::from(iv.sets)) {
                            (true, _) => "Paused in interval",
                            (_, true) => "Extra interval",
                            _ => "Interval",
                        }
                    } else if s.paused.is_some() {
                        "Paused at"
                    } else if s.back_from.is_some() {
                        STEP_BACK
                    } else {
                        "Level"
                    },
                    value: &at,
                    unit: &of,
                    ..Default::default()
                },
            );
            // (An interval has no distance, and its time left is in its
            // part's place.)
            if iv.is_some() {
                let time = super::duration(s.t);
                let time = Reading {
                    name: "Time",
                    value: &time,
                    ..Default::default()
                };
                return reading(&mut cols[1], time);
            }
            cols[0].vertical_centered(|ui| {
                ui.label(RichText::new(beep_words(s.left)).small().weak());
            });
            // Top right: how far and for how long, the distance large and
            // the time under it.
            reading(
                &mut cols[1],
                Reading {
                    name: "Distance · Time",
                    value: &s.dist.to_string(),
                    unit: " m",
                    ..Default::default()
                },
            );
            cols[1].vertical_centered(|ui| {
                ui.label(RichText::new(super::duration(s.t)).font(medium(22.0)));
            });
        });
        ui.add_space(6.0);
        two_places(ui, now_place(s), |ui, place, now| match iv {
            Some(iv) => interval_part(ui, s, iv, place as u32, heart),
            None => level_speed(ui, s, if now { Some(s.level) } else { next_level(s) }, now),
        });
        if let Some((words, faster)) = coach_words(s, heart) {
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                let color = if faster { RED } else { status::amber_text(ui) };
                let text = RichText::new(words).font(medium(22.0)).color(color);
                ui.add(egui::Label::new(text).wrap());
            });
        }
        ui.add_space(6.0);
        ui.columns(2, |cols| {
            let bpm = s.bpm.map_or_else(|| "--".to_string(), |b| b.to_string());
            // With a maximum in Settings: how hard that is, in its
            // zone's colour.
            let percent = s.bpm.and_then(|b| heart.percent(b));
            let zone = percent.map(crate::heart::zone);
            let color = zone.map(|z| super::heart::zone_color(&cols[0], z));
            reading(
                &mut cols[0],
                Reading {
                    name: "Heart rate",
                    mark: "♥",
                    value: &bpm,
                    unit: " bpm",
                    mark_color: Some(color.unwrap_or(RED)),
                    ..Default::default()
                },
            );
            if let (Some(percent), Some(zone), Some(color)) = (percent, zone, color) {
                cols[0].vertical_centered(|ui| {
                    let mut job = egui::text::LayoutJob::default();
                    job.append(
                        &format!("{percent}%"),
                        0.0,
                        egui::TextFormat::simple(medium(22.0), color),
                    );
                    job.append(
                        &format!("  {}", zone_words(zone)),
                        0.0,
                        egui::TextFormat::simple(FontId::proportional(13.0 * text_scale()), color),
                    );
                    job.halign = egui::Align::Center;
                    ui.add(egui::Label::new(job).wrap());
                });
            }
            let (value, color) = rate(&cols[1], stats.map(|s| s.avg));
            reading(
                &mut cols[1],
                Reading {
                    name: "Avg bpm",
                    value: &value,
                    color,
                    ..Default::default()
                },
            );
            // Its min under it in blue and its max in red.
            cols[1].vertical_centered(|ui| {
                let mut job = egui::text::LayoutJob::default();
                let small = FontId::proportional(13.0 * text_scale());
                for (i, (name, bpm, color)) in [
                    ("min", stats.map(|s| s.min), MIN_BLUE),
                    ("max", stats.map(|s| s.max), RED),
                ]
                .into_iter()
                .enumerate()
                {
                    let (value, _) = rate(ui, bpm);
                    let format = egui::TextFormat::simple(small.clone(), color);
                    job.append(if i == 0 { "" } else { "  ·  " }, 0.0, format.clone());
                    job.append(&format!("{name} {value}"), 0.0, format);
                }
                job.halign = egui::Align::Center;
                ui.add(egui::Label::new(job).wrap());
            });
        });
        let words = if s.off_you {
            Some(("Phone isn't on you: Auto stop is off".to_string(), false))
        } else {
            late_words(s.late)
        };
        if let Some(words) = words {
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                let text = RichText::new(words.0);
                ui.add(
                    egui::Label::new(if words.1 {
                        text.color(RED).strong()
                    } else {
                        text.small().weak()
                    })
                    .wrap(),
                );
            });
        }
    });
}

/// The speeds of the level being run and of the one after it, side by side,
/// on a treadmill each with its incline under it ([`level_speed`]). Each
/// level keeps its place: the one being run (`now`) has a coloured ground,
/// which goes to the other place at the next level, and the place it leaves
/// takes the level after that (Chris, 31 Dec). In interval training, the
/// hard part and the recovery ([`interval_part`]). `show` draws a place,
/// told which it is and whether it's the one being run.
fn two_places(ui: &mut egui::Ui, now: usize, show: impl Fn(&mut egui::Ui, usize, bool)) {
    /// The ground's edge over and under what's on it.
    const PAD: f32 = 4.0;
    let ground = ui.painter().add(egui::Shape::Noop);
    ui.add_space(PAD);
    let places = ui.columns(2, |cols| {
        for (place, ui) in cols.iter_mut().enumerate() {
            show(ui, place, place == now);
        }
        [0, 1].map(|i: usize| (cols[i].max_rect().x_range(), cols[i].min_rect()))
    });
    ui.add_space(PAD);
    // As tall as the taller of the two, so it doesn't change size as it
    // goes from one to the other.
    let top = places[0].1.top().min(places[1].1.top()) - PAD;
    let bottom = places[0].1.bottom().max(places[1].1.bottom()) + PAD;
    ui.painter().set(
        ground,
        egui::Shape::rect_filled(
            egui::Rect::from_x_y_ranges(places[now].0, top..=bottom),
            12.0,
            now_ground(ui.visuals()),
        ),
    );
}

/// The place of the level being run in [`two_places`], 0 the left: they
/// take turns, the first level on the left. (With alternating levels the
/// new levels from 2 on are so on the right, and the steps back on the
/// left.) In interval training the hard part is on the left, the recovery
/// on the right.
pub(crate) fn now_place(s: &Snapshot) -> usize {
    if s.p.intervals().is_some() {
        s.shuttle.min(1) as usize
    } else {
        s.stage % 2
    }
}

/// One of an interval's two parts (`part`: 0 the hard one, 1 the recovery)
/// in [`two_places`]: the time left of the one being run, how long the
/// other is, and under it the heart rate it's for, once Settings has a
/// maximum. Before the first, the warm-up is on the left and the hard part
/// on the right.
fn interval_part(
    ui: &mut egui::Ui,
    s: &Snapshot,
    iv: Intervals,
    part: u32,
    heart: &crate::heart::Heart,
) {
    let now = now_place(s) as u32 == part;
    // (The warm-up, and after it the first hard part.)
    let (part, warm) = match s.level {
        0 if now => (1, true),
        0 => (0, false),
        _ => (part, false),
    };
    if !now && part == 1 && s.level >= u32::from(iv.sets) {
        // (No recovery after the last, unless it's left to go on.)
        let done = Reading {
            name: "Next",
            value: "Done",
            ..Default::default()
        };
        reading(ui, done);
        ui.vertical_centered(|ui| {
            let text = RichText::new("Press Pause, or it goes on").small();
            ui.add(egui::Label::new(text).wrap());
        });
        return;
    }
    let when = if now { "Now" } else { "Next" };
    let name = format!(
        "{when} · {}",
        if warm { "Warm-up" } else { part_name(part) }
    );
    let time = if now {
        time_left(s.left)
    } else {
        super::duration(f64::from(iv.part(part)))
    };
    reading(
        ui,
        Reading {
            name: &name,
            value: &time,
            unit: if now { " left" } else { "" },
            strong: now,
            ..Default::default()
        },
    );
    if let Some(target) = target_words(part, heart) {
        ui.vertical_centered(|ui| {
            let text = RichText::new(target).small();
            ui.add(egui::Label::new(if now { text.strong() } else { text }).wrap());
        });
    }
}

/// The heart rate an interval's part is for: "♥ 167 to 175 bpm", or for the
/// recovery "♥ about 130 bpm".
pub(crate) fn target_words(part: u32, heart: &crate::heart::Heart) -> Option<String> {
    Some(if part == 0 {
        let (lo, hi) = heart.hard()?;
        format!("♥ {lo} to {hi} bpm")
    } else {
        format!("♥ about {} bpm", heart.recovery()?)
    })
}

/// While the heart rate is out of a hard part's range, what to do about it,
/// and whether that's to go faster.
pub(crate) fn coach_words(s: &Snapshot, heart: &crate::heart::Heart) -> Option<(String, bool)> {
    let (lo, hi) = heart.hard()?;
    match s.coach? {
        run::Coach::Faster => Some((format!("Go faster: under {lo} bpm"), true)),
        run::Coach::Ease => Some((format!("Ease off: over {hi} bpm"), false)),
        _ => None,
    }
}

/// The ground under the level being run: green (Chris, 1 Jan), light
/// enough for the page's text.
fn now_ground(v: &egui::Visuals) -> Color32 {
    GREEN.gamma_multiply(if v.dark_mode { 0.45 } else { 0.28 })
}

/// One of the two places of [`two_places`]: `level`, being run (`now`) or
/// the next ("--" with none after the last).
fn level_speed(ui: &mut egui::Ui, s: &Snapshot, level: Option<u32>, now: bool) {
    let when = if now { "Now" } else { "Next" };
    let name = level.map_or_else(|| when.to_string(), |l| format!("{when} · Level {l}"));
    let speed = level.map_or_else(
        || "--".to_string(),
        |l| tables::speed_text_for(tables::speed(l, s.p), s.p),
    );
    reading(
        ui,
        Reading {
            name: &name,
            value: &speed,
            unit: " kmh",
            strong: now,
            ..Default::default()
        },
    );
    if s.treadmill() {
        match level {
            Some(l) => incline_line(ui, s, l),
            // Its room kept on the last level.
            None => {
                ui.label(RichText::new(" ").font(medium(22.0)));
            }
        }
    }
    if let Some(g) = s.gps_speed.filter(|_| now) {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(format!("GPS {g:.1} kmh")).small());
        });
    }
}

/// Turn detection on the Test page (the watch's, or the phone's on a test
/// it runs alone): late for beeps (and so marked: in a row, or in the
/// whole test), or turning in time, with the number that stops the test
/// or "warnings only"; nothing while it can't tell the runner's turns, or
/// with it off.
pub(crate) fn late_words(late: Option<run::Late>) -> Option<(String, bool)> {
    let run::Late { x, of, mt, mw } = late?;
    Some(match (x > 0, mw, mt) {
        (true, true, true) => (
            format!("Late for the beep: {x} in the test · warning only"),
            true,
        ),
        (true, true, false) => (
            format!("Late for the beep: {x} in a row · warning only"),
            true,
        ),
        (false, true, _) => ("Turning in time · warnings only".to_string(), false),
        (true, false, true) => (format!("Late turns: {x} of {of} in the test"), true),
        (false, false, true) => (
            format!("Turning in time · stops after {of} late in the test"),
            false,
        ),
        (true, false, false) => (format!("Late for the beep: {x} of {of}"), true),
        (false, false, false) => (format!("Turning in time · stops after {of} late"), false),
    })
}

/// How high the running test's heart rate graph is, points.
const GRAPH_H: f32 = 130.0;
/// The least time the graph is across, s: a test's first seconds aren't
/// stretched over the whole of it.
const GRAPH_MIN_S: f64 = 60.0;

/// The levels of the test `s` so far, for the graph's bands: each from its
/// start by the test's table to its end, the one being run to now, in the
/// order they're run (alternating levels' steps back too).
pub(crate) fn graph_levels(s: &Snapshot) -> Vec<beeplog::LevelRow> {
    let starts: Vec<tables::Boundary> = tables::boundaries(s.m, s.p)
        .into_iter()
        .filter(|b| b.first || b.level == 0 || s.p.intervals().is_some())
        .collect();
    starts
        .windows(2)
        .take_while(|w| w[0].t <= s.t)
        .map(|w| beeplog::LevelRow {
            level: w[0].level,
            start_s: w[0].t,
            end_s: w[1].t.min(s.t),
            avg_hr: None,
            max_hr: None,
            min_hr: None,
            recovery: s.p.intervals().map(|_| !w[0].first),
            gps_kmh: None,
        })
        .collect()
}

/// Under the box, once the watch's heart rate has been heard: the heart
/// rate through the test so far (`hr`: seconds in, bpm), as the result's
/// chart draws it, the levels as bands, its line in the colour of the zone
/// each part is in (with a maximum in Settings; the chart's red without).
/// Paused, it goes on, faded, to where the test would be by now (`aside`),
/// as the rings do.
fn graph(
    ui: &mut egui::Ui,
    s: &Snapshot,
    heart: &crate::heart::Heart,
    (hr, aside): (chart::Readings<'_>, chart::Readings<'_>),
) {
    if hr.is_empty() && aside.is_empty() {
        return;
    }
    let by_now = s.by_now();
    let s = by_now.as_ref().unwrap_or(s);
    ui.add_space(8.0);
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new("Heart rate so far, bpm").small().weak());
        let zones: Vec<Color32> = (0..=5).map(|z| super::heart::zone_color(ui, z)).collect();
        let color = |bpm: f64| {
            heart
                .percent(bpm.round().max(0.0) as u32)
                .map_or(chart::HEART, |p| zones[usize::from(crate::heart::zone(p))])
        };
        chart::heart_rate_in(
            ui,
            (hr, aside),
            &graph_levels(s),
            s.t.max(GRAPH_MIN_S),
            GRAPH_H,
            &color,
            &[],
        );
    });
}

/// One of the box's large readings.
#[derive(Default)]
struct Reading<'a> {
    /// What it is, small over the value.
    name: &'a str,
    /// A mark before the value (the heart), in `mark_color`.
    mark: &'a str,
    value: &'a str,
    /// After the value, small and grey, as written: " bpm", "/10".
    unit: &'a str,
    mark_color: Option<Color32>,
    /// The value's colour (the page's strong text without).
    color: Option<Color32>,
    /// Its name and unit in the page's text colour, not grey: on a coloured
    /// ground.
    strong: bool,
}

/// One reading, centred in its column: what it is, then its value large
/// with its mark before it and its unit after.
fn reading(ui: &mut egui::Ui, r: Reading<'_>) {
    ui.vertical_centered(|ui| {
        let strong = ui.visuals().strong_text_color();
        let weak = if r.strong {
            strong
        } else {
            ui.visuals().weak_text_color()
        };
        ui.label(RichText::new(r.name).small().color(weak));
        let mut job = egui::text::LayoutJob::default();
        let big = medium(40.0);
        if !r.mark.is_empty() {
            job.append(
                &format!("{} ", r.mark),
                0.0,
                egui::TextFormat::simple(
                    FontId::proportional(26.0 * text_scale()),
                    r.mark_color.unwrap_or(strong),
                ),
            );
        }
        job.append(
            r.value,
            0.0,
            egui::TextFormat::simple(big, r.color.unwrap_or(strong)),
        );
        if !r.unit.is_empty() {
            job.append(
                r.unit,
                0.0,
                egui::TextFormat::simple(FontId::proportional(15.0 * text_scale()), weak),
            );
        }
        job.halign = egui::Align::Center;
        ui.add(egui::Label::new(job).wrap());
    });
}

/// Done: the result, and where it is.
fn done(app: &mut App, ui: &mut egui::Ui, s: &Snapshot, here: bool) {
    let Some(r) = s.result.clone() else {
        return;
    };
    // Auto stop ended it: the phone's, or the watch's (with its result).
    let late = r.late.or_else(|| {
        r.f.as_deref()
            .and_then(|f| app.view.result(f))
            .and_then(|res| res.entry.late)
    });
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.spacing_mut().interact_size.y = 22.0;
        // The score, large, as the level is while it runs: the rings'
        // middle is left to the police roles' names.
        let (score, under) = done_score(&r);
        reading(
            ui,
            Reading {
                name: "Done",
                value: &score,
                ..Default::default()
            },
        );
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(under).small().weak());
        });
        ui.add_space(6.0);
        // (How far it got isn't known until the watch's result comes.)
        let iv = r.p.intervals();
        if !r.unheard {
            if iv.is_none() {
                status::fact(ui, "Distance", &format!("{} m", r.dist));
            }
            status::fact(ui, "Time", &super::duration(r.dur));
        }
        if iv.is_none() {
            status::fact(ui, "Course", &format!("{} m", r.m));
        }
        if let Some(iv) = iv {
            status::fact(ui, "Planned", &iv.words());
        } else if r.p.is_police() {
            status::fact(ui, "Test", &tables::speeds_text(r.p));
        } else if r.p != Prog::STANDARD {
            status::fact(ui, "Speeds", &tables::speeds_text(r.p));
        }
        if !r.unheard && iv.is_none() {
            status::fact(
                ui,
                "Last level's speed",
                &format!("{} kmh", tables::speed_text_for(s.speed, s.p)),
            );
        }
        if let Some(late) = late {
            status::fact(ui, "Stopped", &super::result::late_words(late));
        }
    });
    let (words, warn) = done_words(&r, here);
    ui.add(
        egui::Label::new(if warn {
            RichText::new(words).small().color(RED)
        } else {
            RichText::new(words).small().weak()
        })
        .wrap(),
    );
}

/// What the Done state says about the result (`here`: it's on the phone
/// now), and whether that's a warning.
pub(crate) fn done_words(r: &Finished, here: bool) -> (String, bool) {
    let all = if r.completed && r.p.intervals().is_some() {
        "Three hours: the longest it goes on. "
    } else if r.completed {
        "Every level run: the end of the test. "
    } else {
        ""
    };
    let (rest, warn) = match (&r.f, r.on_phone, here) {
        (None, true, _) => ("Run on the phone alone, but it couldn't be saved.", true),
        (Some(_), true, _) => (
            "Run on the phone alone, and saved here, with no heart rate.",
            false,
        ),
        (_, false, true) => ("Saved on the watch, and here with its heart rate.", false),
        (_, false, false) if r.unheard => (
            "Ended on the watch while the phone wasn't hearing it: the result comes over with \
             the next sync, if it was saved.",
            false,
        ),
        (_, false, false) => (
            "Saved on the watch: the result and its heart rate come over with the next sync.",
            false,
        ),
    };
    (format!("{all}{rest}"), warn)
}

/// The whole test's ring while a test runs with no heart rate to colour it.
/// The lowest heart rate's colour under the average.
const MIN_BLUE: Color32 = Color32::from_rgb(0x3b, 0x82, 0xf6);

const VIOLET: Color32 = Color32::from_rgb(0x9b, 0x6c, 0xf2);

/// The rings' own colours, outside in (the level's, the shuttle's, the
/// whole test's): what each is drawn in where no heart rate colours it
/// (none heard, or no maximum in Settings). While a test runs each has its
/// own, the shuttle's green and the level's blue as the watch's bars are;
/// ready, counting down and done they're all one.
pub(crate) fn plain_colors(phase: Phase) -> [Color32; 3] {
    match phase {
        Phase::Ready => [super::ACCENT; 3],
        Phase::Countdown => [AMBER; 3],
        Phase::Running => [super::ACCENT, GREEN, VIOLET],
        Phase::Done => [GREEN; 3],
    }
}

/// The runner's heart through the running test, for the rings.
pub(crate) struct Pulse<'a> {
    /// The heart rate at a time into the test (seconds), as a percentage
    /// of the runner's maximum: `None` where none was heard, or with no
    /// maximum set.
    pub percent: &'a dyn Fn(f64) -> Option<f32>,
    /// Whether the runner has a maximum, so the zones mean something: the
    /// whole test's ring has their lines across it while a test runs.
    pub zones: bool,
    /// Whether any heart rate was heard through the test: then the whole
    /// test's ring is low where none was ([`Fill::at`]), and it keeps the
    /// heart rate once the test is done.
    pub heard: bool,
    /// The heart rate at the whole test's ring's top, as a percentage of
    /// the maximum: 100%, or the test's highest once it's past that
    /// ([`super::heart::band_top`]).
    pub top: f32,
}

/// The rings, as wide as the page allows, centred, the whole test's showing
/// `n` levels or more ([`level_segments`]), with the targets `labels` on
/// them (the police roles' standards with Settings' "Police role levels on
/// the rings", and the runner's own: `crate::targets`), with any test, the
/// runner's own `bests` on the whole test's ring
/// ([`bests`]), and the runner's heart (`pulse`) in their
/// colours and the whole test's height while it runs: true when the ring
/// was tapped while `tappable` (ready: the ring is Start). The `menu`'s
/// button is in their top left corner, which the button there goes round
/// (Delete, paused).
#[allow(clippy::too_many_arguments)]
fn rings(
    ui: &mut egui::Ui,
    s: &Snapshot,
    n: u32,
    menu: Option<egui::Rect>,
    (buttons, round): (&[(Act, Button)], bool),
    (settled, held): (bool, &mut Option<f64>),
    (labels, bests): (&[crate::targets::Label], ring_text::Bests),
    pulse: &Pulse<'_>,
) -> (bool, Option<Act>, bool) {
    let width = ui.available_width();
    let d = ring_size(width);
    // The rings, in a space with room in its corners for the buttons.
    let half = ring_buttons::corners(width, d);
    let at = menu.map(|m| m.center() - ui.cursor().min - Vec2::new(width / 2.0, 0.0));
    let (up, top) = ring_buttons::above(half, at);
    let (space, _) = ui.allocate_exact_size(Vec2::new(width, up + half.y), Sense::hover());
    let middle = Pos2::new(space.center().x, space.top() + up);
    let sense = if s.phase == Phase::Ready {
        Sense::click()
    } else {
        Sense::hover()
    };
    let rect = egui::Rect::from_center_size(middle, Vec2::splat(d));
    // (What they say, but for Start, is said of the part between the
    // buttons, so that TalkBack finds each.)
    let mut said = rect;
    if s.phase != Phase::Ready {
        let between = half.x - ring_buttons::width((half, top, d), round) - 1.0;
        said = egui::Rect::from_center_size(rect.center(), Vec2::new(2.0 * between, d));
    }
    let response = ui.interact(said, ui.id().with("rings"), sense);
    // (Start is the rings alone, not the corners beside them, where the
    // buttons are in the other states.)
    let on = |p: egui::Pos2| p.distance(rect.center()) <= d / 2.0;
    let levels = level_segments(s, n);
    let label = ring_label(s, levels.0);
    let typ = if s.phase == Phase::Ready {
        egui::WidgetType::Button
    } else {
        egui::WidgetType::Label
    };
    response.widget_info(|| egui::WidgetInfo::labeled(typ, ui.is_enabled(), &label));
    let c = rect.center();
    let visuals = ui.visuals();
    // Opaque, so nothing shows through where two strokes meet.
    let track = visuals.panel_fill.lerp_to_gamma(visuals.text_color(), 0.12);
    let text = visuals.strong_text_color();
    let weak = visuals.weak_text_color();
    let g = geometry(d);
    let painter = ui.painter_at(rect.expand(2.0));
    let [level_color, shuttle_color, test_color] = plain_colors(s.phase);
    // The track, then the countdown draining, or the shuttle filling the
    // ring or draining it in turn (see `shuttle_arc`).
    if s.phase == Phase::Ready {
        let over = response.hover_pos().is_some_and(on);
        let fill = if over { 0.2 } else { 0.1 };
        painter.circle_filled(
            c,
            g.r_level,
            visuals.panel_fill.lerp_to_gamma(super::ACCENT, fill),
        );
    }
    arc(&painter, c, g.r_shuttle, 0.0, 1.0, g.w, track, false);
    // While it runs, each part of a ring is in the colour of the heart
    // rate when it was run (`pulse`, by seconds into the test), where one
    // was heard: `at` is when the part at a fraction of a turn was. The
    // whole test's ring (`band`) is in one colour a zone, where the other
    // two blend from zone to zone, and as high as the heart rate.
    // Once it's done, the whole test's ring keeps the heart rate it was
    // run at (the other two show only the last shuttle and level).
    let running = s.phase == Phase::Running;
    let traced = |band: bool| running || (band && s.phase == Phase::Done && pulse.heard);
    // (`plain`: the ring's own colour, where no heart rate gives one.)
    let fill_of = |at: f64, band: bool, plain: Color32| {
        Fill::at(
            (pulse.percent)(at),
            band.then_some(pulse.top),
            pulse.heard,
            plain,
        )
    };
    let progress =
        |ring: (f32, f32, bool), a0: f32, a1: f32, plain: Color32, at: &dyn Fn(f32) -> f64| {
            let (r, w, band) = ring;
            if traced(band) {
                let fill_at = |turn: f32| fill_of(at(turn), band, plain);
                super::heart::arc(&painter, c, r, a0, a1, w, plain, fill_at);
            } else {
                arc(&painter, c, r, a0, a1, w, plain, false);
            }
        };
    // When the shuttle being run began.
    let began = s.t - (s.dur - s.left);
    let (filled_from, filled_for) = shuttle_filled(s);
    // Paused, the rings go on, faded, under what was run: in the colour of
    // (and as high as) the heart rate heard meanwhile (`at`: when, by where
    // the test would be), or where none was, as of the pause.
    let faded = faded(s, n);
    let by_now = s.by_now();
    let by_now = by_now.as_ref().unwrap_or(s);
    let faded_fill = |at: f64, band: bool, plain: Color32| {
        let fill = (pulse.percent)(at).or_else(|| (pulse.percent)(s.t)).map_or(
            Fill {
                color: plain,
                share: 1.0,
            },
            |p| Fill::of(p, band.then_some(pulse.top)),
        );
        Fill {
            color: track.lerp_to_gamma(fill.color, FADED),
            share: fill.share.max(FADED_LEAST),
        }
    };
    let fade =
        |ring: (f32, f32, bool), a0: f32, a1: f32, plain: Color32, at: &dyn Fn(f32) -> f64| {
            let (r, w, band) = ring;
            super::heart::arc(&painter, c, r, a0, a1, w, plain, |turn| {
                Some(faded_fill(at(turn), band, plain))
            });
        };
    if let Some(f) = &faded {
        let (from, to) = f.shuttle;
        let (filled_from, filled_for) = shuttle_filled(by_now);
        let at = |turn: f32| filled_from + f64::from(turn) * filled_for;
        fade((g.r_shuttle, g.w, false), from, to, shuttle_color, &at);
    }
    let (from, to) = shuttle_arc(s);
    progress(
        (g.r_shuttle, g.w, false),
        from,
        to,
        shuttle_color,
        &|turn| filled_from + f64::from(turn) * filled_for,
    );
    // Where it has gone round again over what was run, that's a shade
    // stronger: both are there.
    let twice = |r: f32, a0: f32, a1: f32| {
        arc(
            &painter,
            c,
            r,
            a0,
            a1,
            g.w,
            text.gamma_multiply(TWICE),
            false,
        );
    };
    if let Some(f) = &faded {
        twice(g.r_shuttle, f.shuttle.0.max(from), f.shuttle.1.min(to));
    }
    // Around it the level's shuttles, a segment each; inside it the test's
    // levels. On them, with the setting on, the roles' standards
    // (`ring_text`), the gaps under their text closed (`closed`: the
    // segments either side meet).
    let outer = ring_text::Ring {
        r: g.r_level,
        w: g.w,
        seg: match s.p.intervals() {
            Some(iv) => Lap::of(s, iv).seg(g.r_level),
            None => Segments::new(segments(s).0, g.r_level, SEGMENT_GAP),
        },
    };
    let (test_seg, test_fill) = test_ring(s, n, g.r_test);
    let test_fill = (test_fill, faded.map(|f| f.test));
    let inner = ring_text::Ring {
        r: g.r_test,
        w: g.w_test,
        seg: test_seg,
    };
    // What's written in the middle, laid out first: the innermost ring's
    // labels, inside it, keep clear of it.
    let lines = centre(s);
    let middle: Vec<(Pos2, std::sync::Arc<egui::Galley>)> = lines
        .iter()
        .map(|line| {
            let color = if line.weak { weak } else { text };
            (
                Pos2::new(c.x, c.y + d * line.dy),
                painter.layout_no_wrap(line.text.clone(), line.font(d), color),
            )
        })
        .collect();
    let size = ring_text::font_size(g.w);
    let ring_font = FontId::proportional(size.unwrap_or(ring_text::FONT_MIN));
    let ring_height = painter.fonts_mut(|f| f.row_height(&ring_font));
    let ring_edges = |t: &str| painter.fonts_mut(|f| ring_text::edges(f, t, ring_font.clone()));
    let measure = ring_text::Measure {
        size,
        height: ring_height,
        edges: &ring_edges,
    };
    let avoid = avoid(d, &lines, &mut |t, font| {
        painter.layout_no_wrap(t, font, text)
    });
    // The labels, as large as they can be without more of them being cut
    // than at the smallest.
    let labels = ring_text::largest(g.w, g.room, |size, spoke_size| {
        let font = FontId::proportional(size.unwrap_or(ring_text::FONT_MIN));
        let spoke_font = FontId::proportional(spoke_size.unwrap_or(ring_text::FONT_MIN));
        let (height, spoke_height) =
            painter.fonts_mut(|f| (f.row_height(&font), f.row_height(&spoke_font)));
        let edges = |t: &str| painter.fonts_mut(|f| ring_text::edges(f, t, font.clone()));
        let spoke_edges =
            |t: &str| painter.fonts_mut(|f| ring_text::edges(f, t, spoke_font.clone()));
        let font = ring_text::Measure {
            size,
            height,
            edges: &edges,
        };
        let middle = ring_text::Middle {
            room: g.room,
            font: &ring_text::Measure {
                size: spoke_size,
                height: spoke_height,
                edges: &spoke_edges,
            },
            avoid: &avoid,
        };
        ring_text::place(labels, s, bests, outer, inner, &font, &middle)
    });
    // Each segment's number: the shuttles' on the outer ring, where no
    // label or label's tick is, the levels' on the innermost.
    // (An interval's two parts have none.)
    let shuttle_numbers = if s.p.intervals().is_some() {
        Vec::new()
    } else {
        ring_text::numbers(
            outer,
            &measure,
            &ring_text::label_spans(&labels.outer, outer.r),
        )
    };
    // (Larger than the shuttles', along the wide ring's inner edge: under
    // the heart rate's height, whatever it is, and most of its lines.)
    let level_fonts: Vec<(f32, FontId)> = ring_text::level_sizes(g.w, g.w_test)
        .into_iter()
        .map(|size| (size, FontId::proportional(size)))
        .collect();
    let fonts = &painter;
    let level_edges: Vec<_> = level_fonts
        .iter()
        .map(|(_, font)| move |t: &str| fonts.fonts_mut(|f| ring_text::edges(f, t, font.clone())))
        .collect();
    let level_measures: Vec<ring_text::Measure<'_>> = level_fonts
        .iter()
        .zip(&level_edges)
        .map(|((size, font), edges)| ring_text::Measure {
            size: Some(*size),
            height: painter.fonts_mut(|f| f.row_height(font)),
            edges,
        })
        .collect();
    let level_numbers = ring_text::level_numbers(inner.seg, g.room, &level_measures);
    // What is being run fills its segment in the same colour as what was
    // run: no paler shade for it.
    // (`span`: when segment `i` began, seconds into the test, and how long
    // it took.)
    // (`on`: the same of the segments it goes on to, paused.)
    // (`band`: the whole test's ring, as high as the heart rate.)
    let paint = |ring: ring_text::Ring,
                 band: bool,
                 plain: Color32,
                 (fill, faded): Filled,
                 (span, on): (Span<'_>, Span<'_>),
                 closed: &[u32]| {
        let (r, w, seg) = (ring.r, ring.w, ring.seg);
        for i in 0..seg.n {
            let (a0, a1) = seg.bounds(i);
            let (e0, e1) = seg.ends(i, closed);
            arc(&painter, c, r, e0, e1, w, track, false);
            let filled = seg.filled(i, fill, closed);
            if let Some((run, into)) = faded {
                let to = seg.filled(i, (run, into, true), closed);
                let (from, long) = on(i);
                fade((r, w, band), filled.max(e0), to, plain, &|turn| {
                    from + f64::from((turn - a0) / (a1 - a0)) * long
                });
            }
            if filled > e0 {
                let (from, long) = span(i);
                progress((r, w, band), e0, filled, plain, &|turn| {
                    from + f64::from((turn - a0) / (a1 - a0)) * long
                });
            }
            // (The whole test's never goes round again.)
            if let Some((run, into)) = faded.filter(|_| !band) {
                let to = seg.filled(i, (run, into, true), closed);
                twice(r, e0, to.min(filled));
            }
        }
    };
    // The colour painted at `turn` of a ring: what a label written there
    // is read on. (`reach`: how much of the ring's width, from its inner
    // edge, what's written there takes. Where the whole test's ring isn't
    // filled that high, it's over the fill and the track both, and the
    // colour is whichever of the two decides the ink that reads on both.)
    let under = |ring: ring_text::Ring,
                 band: bool,
                 plain: Color32,
                 (fill, faded): Filled,
                 (span, on): (Span<'_>, Span<'_>),
                 closed: &[u32],
                 reach: f32,
                 turn: f32| {
        let seg = ring.seg;
        let Some(i) = seg.at(turn, closed) else {
            return visuals.panel_fill;
        };
        let to = |fill| {
            let filled = seg.filled(i, fill, closed);
            filled > seg.ends(i, closed).0 && turn <= filled
        };
        let again = faded.is_some_and(|(run, into)| to((run, into, true)));
        let shade = |color: Color32| {
            if again && !band {
                color.lerp_to_gamma(text, TWICE)
            } else {
                color
            }
        };
        let at = |span: Span<'_>| {
            let (a0, a1) = seg.bounds(i);
            let (from, long) = span(i);
            from + f64::from((turn - a0) / (a1 - a0)) * long
        };
        let fill = if to(fill) {
            if !traced(band) {
                return shade(plain);
            }
            let at = at(span);
            let Some(fill) = fill_of(at, band, plain) else {
                return shade(plain);
            };
            Fill {
                color: shade(fill.color),
                ..fill
            }
        } else if again {
            faded_fill(at(on), band, plain)
        } else {
            return track;
        };
        if fill.share <= 1e-3 {
            track
        } else if fill.share + 1e-3 >= reach {
            fill.color
        } else {
            let both = ring_text::PLAIN_INK.on(&[fill.color, track]);
            if ring_text::PLAIN_INK.on(&[track]) == both {
                track
            } else {
                fill.color
            }
        }
    };
    // Shuttle `i` of the level began that many shuttles before the one
    // being run, each as long.
    // (Interval training's parts each as long as they are; gone on to
    // another, as much of that as there's of this one under it.)
    let laps =
        s.p.intervals()
            .map(|iv| (Lap::of(s, iv), Lap::of(by_now, iv)));
    let level_span = |i: u32| match &laps {
        Some((lap, _)) => (lap.from + lap.first(i), lap.first(i + 1) - lap.first(i)),
        None => (began - (f64::from(s.shuttle) - f64::from(i)) * s.dur, s.dur),
    };
    // Each level (and step back), from the test's table; in interval
    // training each part.
    let stages = if s.p.intervals().is_some() {
        tables::boundaries(s.m, s.p)
            .windows(2)
            .map(|w| (w[0].t, w[1].t - w[0].t))
            .collect()
    } else {
        tables::stage_spans(s.m, s.p)
    };
    let test_span = |i: u32| stages.get(i as usize).copied().unwrap_or_default();
    // Going on, the level's ring is the level it would be in by now, over
    // the paused one's segments.
    let level_on = |i: u32| {
        if let Some((was, now)) = &laps {
            let of = |i| was.first(i) / was.long() * now.long();
            return (now.from + of(i), of(i + 1) - of(i));
        }
        let (from, long) = test_span(by_now.stage as u32);
        let long = long / f64::from(outer.seg.n.max(1));
        (from + f64::from(i) * long, long)
    };
    let level_span: (Span<'_>, Span<'_>) = (&level_span, &level_on);
    let test_span: (Span<'_>, Span<'_>) = (&test_span, &test_span);
    let (_, run, into) = segments(s);
    let level_fill = (
        (run, into, s.phase == Phase::Running),
        faded.map(|f| f.level),
    );
    let closed = ring_text::closed_gaps(outer.seg, &labels.outer);
    paint(outer, false, level_color, level_fill, level_span, &closed);
    // What's under the lettering on the level's ring.
    let under_level = |t| {
        under(
            outer,
            false,
            level_color,
            level_fill,
            level_span,
            &closed,
            1.0,
            t,
        )
    };
    ring_text::paint(
        &painter,
        c,
        (outer.r, outer.w),
        &labels.outer,
        labels.size,
        &under_level,
    );
    ring_text::paint_glyphs(
        &painter,
        c,
        outer.r,
        shuttle_numbers.iter().flat_map(|n| &n.glyphs),
        size,
        &under_level,
        ring_text::PLAIN_INK,
        NUMBER_INK,
    );
    // The whole test's ring has no label written on it: its labels are
    // inside it, so none of its gaps is closed.
    paint(inner, true, test_color, test_fill, test_span, &[]);
    // Where the zones begin, across it, while the heart rate draws it.
    if traced(true) && pulse.zones {
        super::heart::zone_lines(&painter, c, (inner.r, inner.w), pulse.top, text);
    }
    ring_text::paint_spokes(
        &painter,
        c,
        (inner.r, inner.w),
        &labels.inner,
        labels.spoke_size,
        &|t| under(inner, true, test_color, test_fill, test_span, &[], 1.0, t),
        (
            ring_text::TARGET_TEXT.on(&[visuals.panel_fill]),
            ring_text::PURPLE_TEXT.on(&[visuals.panel_fill]),
            status::green_text(ui),
        ),
    );
    // (Over the labels' ticks, and as strong as they can be for that.)
    let numbers_reach = level_numbers.height / g.w_test;
    ring_text::paint_glyphs(
        &painter,
        c,
        level_numbers.r,
        level_numbers.numbers.iter().flat_map(|n| &n.glyphs),
        level_numbers.size,
        &|t| {
            under(
                inner,
                true,
                test_color,
                test_fill,
                test_span,
                &[],
                numbers_reach,
                t,
            )
        },
        ring_text::PLAIN_INK,
        1.0,
    );
    // In the middle.
    for (at, galley) in middle {
        let min = at - galley.size() / 2.0;
        painter.galley(min, galley, text);
    }
    // The buttons, in the corners.
    let looks: Vec<Button> = buttons.iter().map(|(_, b)| b.clone()).collect();
    let (pressed, missed) = ring_buttons::show(
        ui,
        c,
        (half, top, d),
        (&looks, round),
        menu.map(|m| m.center()),
        settled,
        held,
    );
    // Whether the lowest are off the screen, or more than half off.
    let lowest = space.bottom() - 0.14 * d;
    let away = !ui.clip_rect().y_range().contains(lowest);
    (
        settled
            && s.phase == Phase::Ready
            && (response.clicked() && response.interact_pointer_pos().is_none_or(on)
                || missed.is_some_and(on)),
        pressed.and_then(|i| buttons.get(i)).map(|b| b.0),
        away,
    )
}

/// A line of what the ring says in its middle: sizes and places as
/// fractions of the ring's size, from its centre.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Centre {
    pub text: String,
    pub dy: f32,
    pub size: f32,
    pub bold: bool,
    pub weak: bool,
    /// The other texts the line shows in turn (the countdown's numbers):
    /// the spokes keep clear of them all ([`avoid`]), so they don't change
    /// as it counts.
    pub reserve: Vec<String>,
}

impl Centre {
    /// Its font on a ring `d` across.
    pub fn font(&self, d: f32) -> FontId {
        if self.bold {
            FontId::new(d * self.size, FontFamily::Name(BOLD.into()))
        } else {
            FontId::proportional(d * self.size)
        }
    }
}

/// What the innermost ring's spokes keep clear of, around the ring's
/// centre: the ink of each of the middle's `lines` (a line's box is taller
/// than its text) on a ring `d` across, laid out by `layout`; for a line
/// with others it shows in turn (`reserve`), the ink of them all.
pub(crate) fn avoid(
    d: f32,
    lines: &[Centre],
    layout: &mut dyn FnMut(String, FontId) -> std::sync::Arc<egui::Galley>,
) -> Vec<egui::Rect> {
    lines
        .iter()
        .map(|line| {
            std::iter::once(&line.text)
                .chain(&line.reserve)
                .map(|t| {
                    let galley = layout(t.clone(), line.font(d));
                    let min = Vec2::new(0.0, d * line.dy) - galley.size() / 2.0;
                    galley.mesh_bounds.translate(min)
                })
                .reduce(|a, b| a.union(b))
                .unwrap_or(egui::Rect::NOTHING)
        })
        .collect()
}

/// What the ring says in its middle (nothing while a test runs). (Its
/// lines' places and sizes are for a middle with three thin rings round
/// it, [`MIDDLE`] of them with the whole test's ring as wide as it is.)
pub(crate) fn centre(s: &Snapshot) -> Vec<Centre> {
    let line = |text: String, dy: f32, size: f32, bold: bool, weak: bool| Centre {
        text,
        dy: dy * MIDDLE,
        size: size * MIDDLE,
        bold,
        weak,
        reserve: Vec::new(),
    };
    let iv = s.p.intervals();
    match s.phase {
        Phase::Ready if let Some(iv) = iv => {
            let t = |secs: u16| super::duration(f64::from(secs));
            vec![
                line("Start".into(), -0.05, 0.13, true, false),
                line(
                    format!("{} × {}", iv.sets, t(iv.work)),
                    0.075,
                    0.055,
                    false,
                    true,
                ),
                line(
                    format!("{} recovery", t(iv.rest)),
                    0.145,
                    0.055,
                    false,
                    true,
                ),
            ]
            .into_iter()
            .chain((iv.warm > 0).then(|| {
                let words = format!("{} warm-up", t(iv.warm));
                line(words, 0.215, 0.055, false, true)
            }))
            .collect()
        }
        Phase::Ready => vec![
            // (Narrow, for the labels beside it: the runner's bests are
            // often at nine o'clock.)
            line("Start".into(), -0.05, 0.13, true, false),
            line("level 1".into(), 0.075, 0.055, false, true),
            line(
                if s.treadmill() {
                    treadmill_words(s, 1)
                } else {
                    format!("{} kmh", tables::speed_text_for(s.speed, s.p))
                },
                0.145,
                0.055,
                false,
                true,
            ),
        ],
        Phase::Countdown => vec![
            line("Get ready".into(), -0.2, 0.07, false, true),
            Centre {
                reserve: (1..=countdown_number(s.countdown))
                    .map(|n| n.to_string())
                    .collect(),
                ..line(
                    countdown_number(s.left).to_string(),
                    0.02,
                    0.34,
                    true,
                    false,
                )
            },
        ]
        .into_iter()
        // On a treadmill, what to set it to for level 1.
        .chain(
            s.treadmill()
                .then(|| line(treadmill_words(s, 1), 0.24, 0.055, false, true)),
        )
        .collect(),
        // Nothing while it runs: the rings are the picture, and the level,
        // the shuttle and the seconds are in the box under them
        // (`readings`).
        Phase::Running => Vec::new(),
        // Nothing done either: the score is in the box under the rings
        // (`done`), so the police roles' spokes have the whole middle, as
        // while it ran (Chris, 14 Dec: the score cut their names short).
        Phase::Done => Vec::new(),
    }
}

/// The score Done shows at the top of its box, and the words under it:
/// "7.10" and "level 7, shuttle 10" (stopped in a step back, "7.10+3" and
/// "level 7, then 3 of the step back"), or "--" and "on the watch" for a test
/// that ended there while the phone wasn't hearing it.
pub(crate) fn done_score(r: &Finished) -> (String, String) {
    if r.unheard {
        ("--".into(), "on the watch".into())
    } else if let Some(n) = r.intervals_done() {
        let word = if n == 1 { "interval" } else { "intervals" };
        (n.to_string(), format!("{word} run"))
    } else {
        // (The words say the score's own parts: "5.9+3", "5.9" or "6.0".)
        let text = r.score_text();
        let (score, back) = match text.split_once('+') {
            Some((score, back)) => (score, Some(back)),
            None => (text.as_str(), None),
        };
        let (level, shuttle) = score.split_once('.').unwrap_or((score, "0"));
        let words = match back {
            Some(back) => format!("level {level}, then {back} of the step back"),
            None => format!("level {level}, shuttle {shuttle}"),
        };
        (text, words)
    }
}

/// The three rings' widths and radii (to the middle of each line) for a
/// ring `d` across, and the room inside the innermost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Geometry {
    /// How thick the level's ring and the shuttle's are: the same.
    pub w: f32,
    /// How thick the whole test's ring is: a good deal thicker, as its
    /// height is the heart rate.
    pub w_test: f32,
    /// How far apart they are.
    pub gap: f32,
    /// The outer ring: the level, a segment a shuttle.
    pub r_level: f32,
    /// The middle ring: the shuttle being run.
    pub r_shuttle: f32,
    /// The innermost ring: the whole test, a segment a level.
    pub r_test: f32,
    /// The innermost ring's radius less half its width: the middle's text
    /// keeps within it.
    pub room: f32,
}

/// The rings for a ring `d` across: the level's and the shuttle's of one
/// width (3 points at the least), the whole test's wide (never thinner
/// than them), with a narrow gap between them (2 points at the least), and
/// room enough inside that the text in the middle (Start, the countdown)
/// keeps its size.
pub(crate) fn geometry(d: f32) -> Geometry {
    let w = (d * RING_W).round().max(3.0);
    let w_test = (d * TEST_RING_W).round().max(w);
    let gap = (d * RING_GAP).round().max(2.0);
    let r_level = d / 2.0 - 1.0 - w / 2.0;
    let r_shuttle = r_level - w - gap;
    let r_test = r_shuttle - w / 2.0 - gap - w_test / 2.0;
    let room = r_test - w_test / 2.0;
    Geometry {
        w,
        w_test,
        gap,
        r_level,
        r_shuttle,
        r_test,
        room,
    }
}

/// An arc of the ring of radius `r` around `c`, from `a0` to `a1` of a turn
/// past twelve o'clock, clockwise, `width` thick (centred on the radius),
/// with round ends when `round`.
#[allow(clippy::too_many_arguments)]
fn arc(
    painter: &egui::Painter,
    c: Pos2,
    r: f32,
    a0: f32,
    a1: f32,
    width: f32,
    color: Color32,
    round: bool,
) {
    let span = a1 - a0;
    if span <= 0.0005 {
        return;
    }
    let stroke = Stroke::new(width, color);
    if span >= 0.9995 {
        let mut points = arc_points(c, r, 0.0, 1.0);
        points.pop();
        painter.add(Shape::closed_line(points, stroke));
        return;
    }
    let points = arc_points(c, r, a0, a1);
    if round {
        painter.circle_filled(points[0], width / 2.0, color);
        painter.circle_filled(points[points.len() - 1], width / 2.0, color);
    }
    painter.add(Shape::line(points, stroke));
}

/// Points along that arc, a couple of points apart: smooth at any size.
pub(crate) fn arc_points(c: Pos2, r: f32, a0: f32, a1: f32) -> Vec<Pos2> {
    let span = a1 - a0;
    let n = ((span * TAU * r / 2.0).ceil() as usize).clamp(2, 720);
    (0..=n)
        .map(|i| {
            let a = TAU * (a0 + span * i as f32 / n as f32) - TAU / 4.0;
            c + r * Vec2::new(a.cos(), a.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::Score;

    fn snap(phase: Phase) -> Snapshot {
        Snapshot {
            paused: None,
            moved: 0.0,
            off_you: false,
            coach: None,
            phase,
            watch: WatchLine::InStep,
            m: 20,
            p: Prog::STANDARD,
            gps: false,
            anchored: true,
            from_phone: true,
            t: 70.0,
            countdown: 3.0,
            level: 2,
            shuttle: 2,
            shuttles: 8,
            back_from: None,
            next: Some(3),
            stage: 1,
            left: 2.0,
            dur: 8.0,
            speed: 9.0,
            dist: 180,
            total: 9,
            bpm: Some(150),
            gps_speed: None,
            late: None,
            result: None,
            cancelled_on_watch: false,
            tm: 0,
        }
    }

    /// Interval training's rings: an interval's two parts as long as they
    /// take, the session's intervals filled by time, and one more for each
    /// past those planned.
    #[test]
    fn the_rings_of_interval_training() {
        let iv = Intervals::new(4, 240, 180).unwrap();
        let of = |iv: Intervals, t: f64| {
            let p = Prog::Intervals(iv);
            let pos = tables::position(20, t, p);
            Snapshot {
                p,
                t,
                level: pos.level,
                shuttle: pos.shuttle,
                shuttles: pos.of,
                left: pos.next_at - t,
                dur: pos.next_at - pos.shuttle_start,
                stage: pos.stage,
                next: pos.next,
                total: pos.total,
                ..snap(Phase::Running)
            }
        };
        let at = |t| of(iv, t);
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        // The outer ring: 4 of the 7 minutes are the hard part.
        let seg = Lap::of(&at(540.0), iv).seg(100.0);
        assert!(near(seg.edge(0), 0.0) && near(seg.edge(1), 4.0 / 7.0) && near(seg.edge(2), 1.0));
        // The whole session's: half way through the second hard part.
        let (shown, run, into) = level_segments(&at(540.0), 4);
        assert_eq!((shown, run), (4, 1));
        assert!(near(into, 2.0 / 7.0), "{into}");
        // In a recovery, and in the first extra one.
        let (_, run, into) = level_segments(&at(300.0), 4);
        assert!(run == 0 && near(into, 5.0 / 7.0), "{into}");
        assert_eq!(level_segments(&at(1700.0), 4).0, 5);
        // The shuttle's ring fills over the hard part and drains over the
        // recovery, which drains what the hard part filled.
        assert_eq!(shuttle_arc(&at(120.0)), (0.0, 0.5));
        assert_eq!(shuttle_arc(&at(330.0)), (0.5, 1.0));
        assert_eq!(shuttle_filled(&at(330.0)), (0.0, 240.0));
        assert_eq!((now_place(&at(500.0)), now_place(&at(700.0))), (0, 1));
        assert_eq!(
            ring_label(&at(540.0), 4),
            "Interval 2 of 4, hard, 2:00 left"
        );
        // The whole session's ring has each recovery divided off, and only
        // the hard parts numbered.
        let (seg, fill) = test_ring(&at(540.0), 4, 100.0);
        assert_eq!((seg.n, fill), (7, (2, 0.5, true)));
        assert_eq!([0, 1, 2, 6].map(|i| seg.number(i)), [1, 0, 2, 4]);
        assert!(near(seg.edge(2), 7.0 / 25.0) && near(seg.edge(3), 11.0 / 25.0));
        // None after the last, whose hard part the outer ring goes round
        // for alone, with the shuttle's. Left to go on, it's an extra one:
        // its recovery, then its hard part, on both.
        let last = at(1380.0);
        assert_eq!(segments(&last), (1, 0, 0.5));
        assert_eq!(test_ring(&last, 4, 100.0).1, (6, 0.5, true));
        let rest = at(1590.0);
        assert_eq!(segments(&rest), (2, 0, 0.5));
        let (seg, fill) = test_ring(&rest, 4, 100.0);
        assert_eq!((seg.n, fill), (9, (7, 0.5, true)));
        assert_eq!(ring_label(&rest, 5), "Interval 5 of 5, recover, 1:30 left");
        assert_eq!(resume_words(&rest), "Resume easy 5");
        let extra = at(1800.0);
        assert_eq!(segments(&extra), (2, 1, 0.5));
        assert_eq!(Lap::of(&rest, iv).from, Lap::of(&extra, iv).from);
        assert_eq!((Lap::of(&extra, iv).from, rest.p), (1500.0, extra.p));
        // Finished as that recovery began, the four are whole, and no more.
        let done = Snapshot {
            phase: Phase::Done,
            level: 4,
            shuttle: 1,
            ..at(1510.0)
        };
        assert_eq!(segments(&done), (1, 1, 0.0));
        assert_eq!(level_segments(&done, 4).0, 4);
        // With a warm-up, that's first on the session's, 10 of its 35
        // minutes; the outer ring goes round once for it, with the
        // shuttle's, and then is the intervals' alone.
        let warm = iv.with_warm(600).unwrap();
        let (seg, fill) = test_ring(&of(warm, 300.0), 4, 100.0);
        assert_eq!((seg.n, fill), (8, (0, 0.5, true)));
        assert_eq!([0, 1, 2, 3].map(|i| seg.number(i)), [0, 1, 0, 2]);
        assert!(near(seg.edge(1), 10.0 / 35.0));
        assert_eq!(segments(&of(warm, 300.0)), (1, 0, 0.5));
        assert_eq!(shuttle_arc(&of(warm, 300.0)), (0.0, 0.5));
        assert_eq!(segments(&of(warm, 720.0)), (2, 0, 0.5));
        let ready = Snapshot {
            p: Prog::Intervals(warm),
            ..snap(Phase::Ready)
        };
        assert_eq!(segments(&ready).0, 1);
        // Paused in it and gone on: in the warm-up, then the hard part's
        // half and the recovery's of the first interval, by their time.
        let gone = |to: Option<(u32, u32)>, t| {
            let paused = Snapshot {
                paused: Some(run::Paused {
                    t,
                    now: to,
                    can_resume: true,
                }),
                ..of(warm, 300.0)
            };
            faded(&paused, 4).unwrap().level
        };
        let (whole, into) = gone(Some((0, 0)), 450.0);
        assert!(whole == 0 && near(into, 0.75), "{into}");
        let (whole, into) = gone(Some((1, 0)), 720.0);
        assert!(whole == 0 && near(into, 2.0 / 7.0), "{into}");
        let (whole, into) = gone(Some((1, 1)), 930.0);
        assert!(whole == 0 && near(into, 5.5 / 7.0), "{into}");
        assert_eq!(segments(&of(warm, 1140.0)), (2, 0, 0.5));
        assert_eq!(level_segments(&of(warm, 300.0), 4), (4, 0, 0.0));
        assert_eq!(ring_label(&of(warm, 300.0), 4), "Warm-up, 5:00 left");
        assert_eq!(resume_words(&of(warm, 300.0)), "Resume warm-up");
        // Paused and gone on a while, where each button goes on from.
        let paused = Snapshot {
            paused: Some(run::Paused {
                t: 700.0,
                now: Some((2, 2)),
                can_resume: true,
            }),
            ..at(540.0)
        };
        let words: Vec<String> = buttons(&paused, false)
            .into_iter()
            .map(|b| b.1.words)
            .collect();
        assert!(words.contains(&"Resume hard 2".to_string()), "{words:?}");
        assert!(words.contains(&"Rejoin easy 2".to_string()), "{words:?}");
        // Its graph's bands: each part, the recoveries known from the hard
        // ones.
        let bands: Vec<_> = graph_levels(&at(540.0))
            .iter()
            .map(|b| (b.level, b.recovery, b.start_s, b.end_s))
            .collect();
        assert_eq!(
            bands,
            [
                (1, Some(false), 0.0, 240.0),
                (1, Some(true), 240.0, 420.0),
                (2, Some(false), 420.0, 540.0),
            ]
        );
    }

    /// Turn detection's line: warnings only counts in a row or in the
    /// whole test as Settings has it, and says which.
    #[test]
    fn late_words_say_how_they_count() {
        let late = |x, mt, mw| late_words(Some(run::Late { x, of: 2, mt, mw })).unwrap().0;
        assert_eq!(
            late(2, false, true),
            "Late for the beep: 2 in a row · warning only"
        );
        assert_eq!(
            late(2, true, true),
            "Late for the beep: 2 in the test · warning only"
        );
        assert_eq!(late(1, true, false), "Late turns: 1 of 2 in the test");
        assert_eq!(late(1, false, false), "Late for the beep: 1 of 2");
    }

    /// Each level keeps its place as the test goes on from the level before
    /// it to it: the levels run take turns, from the left, and alternating
    /// levels' steps back with them.
    #[test]
    fn a_level_keeps_its_place_when_it_starts() {
        for alt in [None, tables::Alt::new(2, 50)] {
            let p = Prog::STANDARD.with_alt(alt);
            let spans = tables::stage_spans(20, p);
            let mut waiting = None;
            for (i, (from, long)) in spans.iter().enumerate() {
                for t in [from + 0.01, from + long - 0.01] {
                    let at = tables::position(20, t, p);
                    let s = Snapshot {
                        p,
                        t,
                        level: at.level,
                        next: at.next,
                        stage: at.stage,
                        ..snap(Phase::Running)
                    };
                    assert_eq!(now_place(&s), i % 2, "{alt:?}, {t}");
                    if t == from + 0.01 {
                        if let Some(was) = waiting {
                            assert_eq!((now_place(&s), Some(s.level)), was);
                        }
                        waiting = Some((1 - now_place(&s), next_level(&s)));
                    }
                }
            }
        }
    }

    /// The next level shows from the start of each level, on a treadmill
    /// or not.
    #[test]
    fn the_next_level_shows_all_through_a_level() {
        let tm = crate::link::TM_ON | crate::link::DEFAULT_TM;
        let at = |shuttle| {
            next_level(&Snapshot {
                phase: Phase::Running,
                tm,
                level: 2,
                shuttle,
                shuttles: 8,
                ..snap(Phase::Running)
            })
        };
        assert_eq!(at(0), Some(3));
        assert_eq!(at(7), Some(3));
        // Off a treadmill too, but not past the last level, nor once
        // it's over.
        assert_eq!(
            next_level(&Snapshot {
                tm: 0,
                ..snap(Phase::Running)
            }),
            Some(3)
        );
        assert_eq!(
            next_level(&Snapshot {
                level: 21,
                next: None,
                ..snap(Phase::Running)
            }),
            None
        );
        assert_eq!(next_level(&snap(Phase::Done)), None);
    }

    #[test]
    fn the_graphs_levels_are_the_tests_so_far() {
        // 100 s into the standard test on 20 m: level 1 (7 shuttles of 9 s)
        // whole, and level 2 from 63 s to now.
        let s = Snapshot {
            level: 2,
            t: 100.0,
            ..snap(Phase::Running)
        };
        let rows = graph_levels(&s);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].level, rows[0].start_s), (1, 0.0));
        assert!((rows[0].end_s - 63.0).abs() < 1e-6, "{rows:?}");
        assert!((rows[1].start_s - 63.0).abs() < 1e-6, "{rows:?}");
        assert_eq!((rows[1].level, rows[1].end_s), (2, 100.0));
        assert!(
            rows.iter()
                .all(|r| r.avg_hr.is_none() && r.max_hr.is_none())
        );
        // Never more levels than the test has, and none before its start.
        let s = Snapshot {
            level: 99,
            t: 5000.0,
            ..snap(Phase::Running)
        };
        assert_eq!(graph_levels(&s).len(), 21);
        let s = Snapshot {
            t: -1.0,
            ..snap(Phase::Countdown)
        };
        assert!(graph_levels(&s).is_empty());
    }

    /// In a step back of alternating levels the whole test's ring stays at
    /// the levels reached, the box says it's one, and the graph has a band
    /// each time a level is run.
    #[test]
    fn a_step_back_keeps_the_levels_reached() {
        let p = Prog::STANDARD.with_alt(tables::Alt::new(2, 50));
        // Level 4 run, two shuttles into the step back to level 2.
        let t = tables::level_end(20, 4, p) + 2.5 * tables::shuttle_time(20, 2, p);
        let at = tables::position(20, t, p);
        let s = Snapshot {
            p,
            t,
            level: at.level,
            shuttle: at.shuttle,
            shuttles: at.of,
            back_from: at.back_from,
            next: at.next,
            stage: at.stage,
            ..snap(Phase::Running)
        };
        assert_eq!((s.level, s.shuttle, s.shuttles), (2, 2, 4));
        assert_eq!(level_segments(&s, 10), (10, 4, 0.0));
        assert_eq!(level_segments(&s, 3), (4, 4, 0.0), "grown to level 4");
        // The whole test's ring has it: 1, 2, 1, 3, 1, 4 run, and 2.75 of the
        // 4 shuttles of the step back after them.
        let (seg, (run, into, part)) = test_ring(&s, 10, 100.0);
        assert_eq!((seg.n, seg.levels(), run, part), (18, 10, 6, true));
        assert!((into - 2.75 / 4.0).abs() < 1e-3, "{into}");
        let (seg, fill) = test_ring(&s, 3, 100.0);
        assert_eq!((seg.n, seg.levels()), (7, 4), "there with no level 5 yet");
        assert_eq!(fill, (run, into, part));
        assert_eq!(next_level(&s), Some(5));
        assert_eq!(
            ring_label(&s, 10),
            "Back to level 2 of 10, shuttle 3/4, 2.0 s left"
        );
        assert_eq!(level_words(&s), ("2.3".into(), "/4".into()));
        let bands: Vec<u32> = graph_levels(&s).iter().map(|r| r.level).collect();
        assert_eq!(bands, [1, 2, 1, 3, 1, 4, 2]);
        // Level 4 is achieved, and nothing past it.
        let achieved = |score, back| super::super::ring_text::achieved(&s, Point { score, back });
        let done = |level, shuttle| achieved(Score { level, shuttle }, 0);
        assert!(done(4, 8) && done(5, 0) && !done(5, 1));
        // Nor a best further into the step back than its two shuttles.
        let five = Score {
            level: 5,
            shuttle: 0,
        };
        assert!(achieved(five, 2) && !achieved(five, 3));
        let next = Snapshot {
            level: 5,
            shuttle: 0,
            back_from: None,
            ..s.clone()
        };
        let all = Point {
            score: five,
            back: 4,
        };
        assert!(super::super::ring_text::achieved(&next, all));
    }

    /// Paused `s`, its clock now `t` s in.
    fn paused(s: Snapshot, t: f64) -> Snapshot {
        let pos = tables::position(s.m, t, s.p);
        Snapshot {
            paused: Some(run::Paused {
                t,
                now: (!pos.done).then_some((pos.level, pos.shuttle + 1)),
                can_resume: true,
            }),
            ..s
        }
    }

    /// Paused, the rings go on, faded, to where the test would be by now,
    /// and what was run stays as it was.
    #[test]
    fn a_paused_tests_rings_go_on_faded() {
        let close = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} {b}");
        let s = snap(Phase::Running);
        assert_eq!(faded(&s, 10), None, "not paused");
        // Level 2, shuttle 3 of 8, 6 s of its 8 run.
        let at = |t: f64| {
            let p = paused(s.clone(), t);
            assert_eq!(segments(&p), segments(&s), "what was run stays");
            assert_eq!(shuttle_arc(&p), shuttle_arc(&s));
            (faded(&p, 10).unwrap(), p.by_now().unwrap())
        };
        let start = tables::stage_spans(20, Prog::STANDARD);
        // A quarter into the level's shuttle 4, which drains.
        let (f, now) = at(start[1].0 + 3.25 * 8.0);
        assert_eq!((now.level, now.shuttle, &now.paused), (2, 3, &None));
        close(f.shuttle.0, 0.25);
        close(f.shuttle.1, 1.0);
        assert_eq!((f.level.0, f.test.0), (3, 1));
        close(f.level.1, 0.25);
        close(f.test.1, 3.25 / 8.0);
        // On level 5, half way: half the paused level's ring, whatever its
        // shuttles; the shuttle after an even count fills.
        let (from, long) = start[4];
        let (f, now) = at(from + long / 2.0);
        assert_eq!(now.level, 5);
        assert_eq!((f.level.0, f.test.0), (4, 4));
        close(f.level.1, 0.0);
        close(f.test.1, 0.5);
        // The whole test's ring grows with it.
        let p = paused(s.clone(), start[11].0 + 1.0);
        assert_eq!(level_segments(&p, 10), (12, 1, level_segments(&s, 10).2));
        // Past the end: whole.
        let (f, _) = at(1e5);
        assert_eq!(f.shuttle, (0.0, 1.0));
        assert_eq!((f.level, f.test), ((8, 0.0), (20, 1.0)));
    }

    /// With alternating levels, a step back it would be in by now has its
    /// segment, past the last level the ring shows too.
    #[test]
    fn a_paused_alternating_test_goes_on_into_the_step_back() {
        let p = Prog::STANDARD.with_alt(Some(tables::Alt { back: 2, pct: 50 }));
        let mut s = snap(Phase::Running);
        s.p = p;
        let stages = tables::stages(20, p);
        let i = stages.iter().position(|s| s.back_from == Some(4)).unwrap();
        let (from, long) = tables::stage_spans(20, p)[i];
        let s = paused(s, from + long / 2.0);
        let (seg, fill) = test_ring(&s, 4, 100.0);
        assert_eq!(seg.n as usize, i + 1);
        assert_eq!(fill.0, 1, "level 2 is what was being run");
        let f = faded(&s, 4).unwrap();
        assert_eq!(f.test.0 as usize, i);
        assert!((f.test.1 - 0.5).abs() < 1e-3, "{f:?}");
    }

    /// With no heart rate to colour them, a running test's rings each have
    /// their own colour; in the other states they're one.
    #[test]
    fn a_running_tests_rings_each_have_their_own_colour() {
        let [level, shuttle, test] = plain_colors(Phase::Running);
        assert!(level != shuttle && shuttle != test && level != test);
        for phase in [Phase::Ready, Phase::Countdown, Phase::Done] {
            let [a, b, c] = plain_colors(phase);
            assert!(a == b && b == c, "{phase:?}");
        }
    }

    #[test]
    fn the_rings_drain_to_the_beep_and_fill_a_segment_a_shuttle() {
        let s = snap(Phase::Running);
        // Two of the level's shuttles run: this, its third, fills the
        // ring, three quarters of the way to its beep.
        assert_eq!(shuttle_arc(&s), (0.0, 0.75));
        // The next one drains it, from where that one filled it, so the
        // ring doesn't jump at the beep; and the one after fills again.
        let at = |shuttle, left| Snapshot {
            shuttle,
            total: 7 + shuttle,
            left,
            ..snap(Phase::Running)
        };
        assert_eq!(shuttle_arc(&at(2, 0.0)), (0.0, 1.0));
        assert_eq!(shuttle_arc(&at(3, 8.0)), (0.0, 1.0));
        assert_eq!(shuttle_arc(&at(3, 2.0)), (0.75, 1.0));
        assert_eq!(shuttle_arc(&at(3, 0.0)), (1.0, 1.0));
        assert_eq!(shuttle_arc(&at(4, 8.0)), (0.0, 0.0));
        // The first shuttle fills: the countdown left the ring empty.
        let first = |level, total, left| Snapshot {
            level,
            shuttle: 0,
            total,
            left,
            ..snap(Phase::Running)
        };
        assert_eq!(shuttle_arc(&first(1, 0, 6.0)), (0.0, 0.25));
        // So does every level's first, whatever the shuttles run before:
        // level 1 has 7 and level 2 has 8, so level 2 starts with 7 run
        // in all (odd) and level 3 with 15.
        assert_eq!(shuttle_arc(&first(2, 7, 6.0)), (0.0, 0.25));
        assert_eq!(shuttle_arc(&first(3, 15, 6.0)), (0.0, 0.25));
        assert_eq!(segments(&s), (8, 2, 0.75));
        assert_eq!(shuttle_words(&s), "3/8");
        assert_eq!(level_words(&s), ("2.3".to_string(), "/8".to_string()));
        assert_eq!(ring_label(&s, 10), "Level 2 of 10, shuttle 3/8, 2.0 s left");
        // The countdown: the ring is the time to the start.
        let c = Snapshot {
            t: -2.2,
            left: 2.2,
            dur: 3.0,
            shuttle: 0,
            ..snap(Phase::Countdown)
        };
        let (from, to) = shuttle_arc(&c);
        assert!((to - from - 2.2 / 3.0).abs() < 1e-6 && to == 1.0);
        assert_eq!(segments(&c).1, 0);
        assert_eq!(ring_label(&c, 10), "Get ready: 3");
        assert_eq!(countdown_number(0.01), 1);
        assert_eq!(countdown_number(2.0), 2);
        assert_eq!(countdown_number(-1.0), 1);
        // Ready: full, and it says Start.
        assert_eq!(shuttle_arc(&snap(Phase::Ready)), (0.0, 1.0));
        assert_eq!(ring_label(&snap(Phase::Ready), 10), "Start");
        // The last shuttle of a level: never past the level's count.
        let last = Snapshot {
            shuttle: 8,
            ..snap(Phase::Running)
        };
        assert_eq!(shuttle_words(&last), "8/8");
    }

    /// The police roles' spokes around the middle's text, as the page lays
    /// them out, at the phone's sizes: each is whole roles of its label,
    /// from the first, or its tick alone, never a few letters of a role
    /// ("AF" beside "DI AFO"); and in the countdown they're the same for
    /// every number.
    #[test]
    fn the_spokes_around_the_middle_are_whole_roles_and_stay_as_it_counts() {
        let ctx = egui::Context::default();
        super::super::apply_theme(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let police = |phase| Snapshot {
            p: Prog::POLICE,
            m: 15,
            level: 1,
            speed: tables::speed(1, Prog::POLICE),
            ..snap(phase)
        };
        let done = |score: Score, unheard| Snapshot {
            result: Some(Finished {
                late: None,
                tm: 0,
                m: 15,
                p: Prog::POLICE,
                score,
                dist: 0,
                dur: 0.0,
                f: None,
                on_phone: false,
                completed: false,
                unheard,
            }),
            ..police(Phase::Done)
        };
        let count = |left: f64| Snapshot {
            left,
            countdown: 3.0,
            ..police(Phase::Countdown)
        };
        let middles = [
            ("Ready", police(Phase::Ready)),
            ("3", count(2.5)),
            ("2", count(1.5)),
            ("1", count(0.5)),
            (
                "13.10",
                done(
                    Score {
                        level: 13,
                        shuttle: 10,
                    },
                    false,
                ),
            ),
            (
                "7.6",
                done(
                    Score {
                        level: 7,
                        shuttle: 6,
                    },
                    false,
                ),
            ),
            ("--", done(Score::default(), true)),
        ];
        // (At 240 dp, without room kept for the widest number, "Air
        // support" came and went as it counted.)
        for d in [240.0, 288.0, 340.0] {
            let g = geometry(d);
            let size = ring_text::spoke_font_size(g.room).map(|s| s * ring_text::SPOKE_LEAST);
            let font = FontId::proportional(size.unwrap_or(ring_text::FONT_MIN));
            let height = ctx.fonts_mut(|f| f.row_height(&font));
            let edges = |t: &str| ctx.fonts_mut(|f| ring_text::edges(f, t, font.clone()));
            let measure = ring_text::Measure {
                size,
                height,
                edges: &edges,
            };
            for levels in [7, 9, 10, 11, 12, 13] {
                let marks = ring_text::inner_marks(Segments::new(levels, g.r_test, SEGMENT_GAP));
                let mut counted: Vec<Vec<String>> = Vec::new();
                for (what, s) in &middles {
                    let lines = centre(s);
                    let avoid = avoid(d, &lines, &mut |t, f| {
                        ctx.fonts_mut(|fonts| fonts.layout_no_wrap(t, f, Color32::WHITE))
                    });
                    let spokes = ring_text::spokes(g.room, &marks, &measure, &avoid);
                    let case = format!("{d} dp, {levels} levels, {what}");
                    assert_eq!(spokes.len(), marks.len(), "{case}");
                    let mut sorted: Vec<&ring_text::Mark> = marks.iter().collect();
                    sorted.sort_by(|a, b| a.at.total_cmp(&b.at));
                    for (sp, m) in spokes.iter().zip(sorted) {
                        let whole = sp.text.is_empty()
                            || m.text == sp.text
                            || m.text.starts_with(&format!("{}, ", sp.text));
                        assert!(whole, "{case}: {:?} of {:?}", sp.text, m.text);
                    }
                    if s.phase == Phase::Countdown {
                        counted.push(spokes.into_iter().map(|s| s.text).collect());
                    }
                }
                // The same for 3, 2 and 1.
                assert!(
                    counted.windows(2).all(|w| w[0] == w[1]),
                    "{d} dp, {levels} levels: {counted:?}"
                );
            }
        }
    }

    /// Each line of the middle, at its longest, inside the innermost ring
    /// (the whole test's) at every size the ring can be, with no line over
    /// the next.
    #[test]
    fn the_middle_fits_inside_the_innermost_ring() {
        let ctx = egui::Context::default();
        super::super::apply_theme(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let longest = |phase| Snapshot {
            level: 21,
            shuttle: 20,
            shuttles: 21,
            left: 120.0,
            speed: 25.0,
            result: Some(Finished {
                late: None,
                tm: 0,
                m: 15,
                p: Prog::STANDARD,
                score: Score {
                    level: 21,
                    shuttle: 21,
                },
                dist: 4000,
                dur: 1500.0,
                f: None,
                on_phone: true,
                completed: true,
                unheard: false,
            }),
            ..snap(phase)
        };
        for d in [
            ring_size(0.0),
            ring_size(288.0),
            ring_size(320.0),
            ring_size(1000.0),
        ] {
            let room = geometry(d).room;
            for phase in [Phase::Ready, Phase::Countdown, Phase::Running, Phase::Done] {
                let s = Snapshot {
                    left: if phase == Phase::Countdown {
                        10.0
                    } else {
                        120.0
                    },
                    ..longest(phase)
                };
                let mut spans: Vec<(f32, f32)> = Vec::new();
                for line in centre(&s) {
                    let font = if line.bold {
                        FontId::new(d * line.size, FontFamily::Name(BOLD.into()))
                    } else {
                        FontId::proportional(d * line.size)
                    };
                    let size = ctx.fonts_mut(|f| {
                        f.layout_no_wrap(line.text.clone(), font, Color32::WHITE)
                            .size()
                    });
                    let (w, h) = (size.x / 2.0, size.y / 2.0);
                    let y = d * line.dy;
                    // Its corners, the farther from the centre.
                    let far = y.abs() + h;
                    let corner = (w * w + far * far).sqrt();
                    assert!(
                        corner <= room,
                        "{d}: {:?} reaches {corner} of {room}",
                        line.text
                    );
                    spans.push((y - h, y + h));
                }
                for pair in spans.windows(2) {
                    // A line's box has room above and below its glyphs
                    // (and digits have no descenders): the boxes may meet
                    // by a little of the larger's height.
                    let larger = (pair[0].1 - pair[0].0).max(pair[1].1 - pair[1].0);
                    assert!(
                        pair[0].1 <= pair[1].0 + 0.15 * larger,
                        "{d} {phase:?}: {spans:?}"
                    );
                }
            }
        }
    }

    fn entry(m: u32, p: Prog, l: u32) -> Entry {
        Entry {
            f: format!("beeptest.{l}.csv"),
            t: 0,
            m,
            p,
            l,
            s: 3,
            d: 0,
            dur: 0,
            max: 0,
            avg: 0,
            late: None,
            tm: 0,
        }
    }

    #[test]
    fn todays_best_and_the_last_days_are_of_the_test_type_being_run() {
        use crate::store::{LogState, TestResult};
        let now = 1_795_000_000;
        let result = |days: i64, m, l| TestResult {
            entry: Entry {
                t: (now - days * 86_400) * 1000,
                d: l * 160,
                ..entry(m, Prog::STANDARD, l)
            },
            log: LogState::Complete,
            edited: None,
            note: String::new(),
        };
        let best = |results: &[TestResult], m| {
            let view = super::super::View {
                days: super::super::day_bests(results),
                ..Default::default()
            };
            let s = Snapshot {
                m,
                p: Prog::STANDARD,
                ..snap(Phase::Ready)
            };
            let b = bests(&view, &s, crate::health::local_day(now));
            (
                b.today.map(|p| p.score.level),
                b.last.map(|p| p.score.level),
            )
        };
        // The best of each day, whichever order they were run in; the last
        // day's, not a better one's before it; none of another type's.
        let all = [
            result(0, 20, 5),
            result(0, 20, 7),
            result(0, 20, 6),
            result(2, 20, 8),
            result(2, 20, 4),
            result(3, 20, 11),
            result(1, 15, 9),
        ];
        assert_eq!(best(&all, 20), (Some(7), Some(8)));
        assert_eq!(best(&all, 15), (None, Some(9)));
        assert_eq!(best(&all, 18), (None, None));
        // The first day: nothing before it. One dated tomorrow is neither.
        assert_eq!(best(&all[..3], 20), (Some(7), None));
        assert_eq!(best(&[result(-1, 20, 7)], 20), (None, None));
    }

    #[test]
    fn the_personal_best_is_the_best_of_the_test_type_being_run() {
        use crate::store::{LogState, TestResult};
        let result = |m, p, l, tm| TestResult {
            entry: Entry {
                f: format!("beeptest.{m}.{l}.{tm}.csv"),
                tm,
                ..entry(m, p, l)
            },
            log: LogState::Complete,
            edited: None,
            note: String::new(),
        };
        let results = vec![
            result(20, Prog::STANDARD, 9, 0),
            result(20, Prog::STANDARD, 12, crate::link::TM_ON),
            result(15, Prog::POLICE, 6, 0),
        ];
        let bests = results
            .iter()
            .map(|r| (r.entry.kind(), r.entry.f.clone()))
            .collect();
        let view = super::super::View {
            results,
            bests,
            ..Default::default()
        };
        let pb = |m, p, tm| {
            personal_best(
                &view,
                &Snapshot {
                    m,
                    p,
                    tm,
                    ..snap(Phase::Ready)
                },
            )
        };
        let score = |level| Some(Point::from(Score { level, shuttle: 3 }));
        assert_eq!(pb(20, Prog::STANDARD, 0), score(9));
        // On a treadmill: its own, not the one between two lines.
        assert_eq!(pb(20, Prog::STANDARD, crate::link::TM_ON), score(12));
        assert_eq!(pb(15, Prog::POLICE, 0), score(6));
        // A type never run: none (not another type's).
        assert_eq!(pb(15, Prog::STANDARD, 0), None);
        assert_eq!(pb(20, Prog::Preset(1), 0), None);
    }

    #[test]
    fn the_test_rings_levels_come_from_the_setting_or_my_best() {
        let results = [
            entry(20, Prog::STANDARD, 7),
            entry(20, Prog::STANDARD, 9),
            entry(15, Prog::STANDARD, 12),
            entry(20, Prog::Preset(1), 14),
        ];
        let n = |set, m, p| ring_levels(set, &results, m, p);
        // A number: that, whatever the results.
        assert_eq!(n(RingLevels::Levels(10), 20, Prog::STANDARD), 10);
        assert_eq!(n(RingLevels::Levels(3), 20, Prog::STANDARD), 3);
        // My best: the highest level reached on the same course and
        // speeds...
        assert_eq!(n(RingLevels::Best, 20, Prog::STANDARD), 9);
        assert_eq!(n(RingLevels::Best, 15, Prog::STANDARD), 12);
        assert_eq!(n(RingLevels::Best, 20, Prog::Preset(1)), 14);
        // ...with none on it, on any...
        assert_eq!(n(RingLevels::Best, 18, Prog::STANDARD), 14);
        assert_eq!(n(RingLevels::Best, 15, Prog::POLICE), 14);
        // ...and with no results at all, 10.
        assert_eq!(ring_levels(RingLevels::Best, &[], 20, Prog::STANDARD), 10);
        assert_eq!(my_best(&[], 20, Prog::STANDARD), None);
        // A result with no level completed still counts as level 1.
        assert_eq!(
            my_best(&[entry(20, Prog::STANDARD, 0)], 20, Prog::STANDARD),
            Some(1)
        );
    }

    #[test]
    fn the_test_ring_grows_past_its_levels_up_to_the_tests() {
        // Level 2, 2 of its 8 shuttles run and three quarters of the third:
        // level 1 filled, level 2 (2.75 / 8) of the way.
        let s = snap(Phase::Running);
        assert_eq!(level_segments(&s, 10), (10, 1, 2.75 / 8.0));
        // Past the levels set: a segment more for each level reached.
        let at = |level, n| {
            level_segments(
                &Snapshot {
                    level,
                    ..snap(Phase::Running)
                },
                n,
            )
            .0
        };
        assert_eq!(at(10, 10), 10);
        assert_eq!(at(11, 10), 11);
        assert_eq!(at(15, 10), 15);
        assert_eq!(at(3, 1), 3);
        // Never more than the test has: 21, the police test's 17.
        assert_eq!(at(5, 25), 21);
        let police = Snapshot {
            p: Prog::POLICE,
            m: 15,
            ..snap(Phase::Running)
        };
        assert_eq!(level_segments(&police, 21).0, 17);
        assert_eq!(level_segments(&police, 10).0, 10);
        // Custom speeds: their table's count.
        let custom = Prog::custom(8.5, 0.25).unwrap();
        assert_eq!(
            level_segments(
                &Snapshot {
                    p: custom,
                    m: 18,
                    ..snap(Phase::Ready)
                },
                30
            )
            .0,
            tables::shuttles(18, custom).len() as u32
        );
        // The level being run fills as its shuttles do: none at its
        // first beep, all of it at its last.
        let fill = |shuttle, left| {
            level_segments(
                &Snapshot {
                    shuttle,
                    left,
                    ..snap(Phase::Running)
                },
                10,
            )
            .2
        };
        assert_eq!(fill(0, 8.0), 0.0);
        assert_eq!(fill(4, 4.0), 4.5 / 8.0);
        assert_eq!(fill(7, 0.0), 1.0);
        assert_eq!(fill(8, 8.0), 1.0, "never past the level");
        // Ready and counting down: N empty segments, capped at the test's.
        assert_eq!(level_segments(&snap(Phase::Ready), 10), (10, 0, 0.0));
        assert_eq!(level_segments(&snap(Phase::Countdown), 7), (7, 0, 0.0));
        assert_eq!(level_segments(&snap(Phase::Ready), 0), (1, 0, 0.0));
        assert_eq!(
            level_segments(
                &Snapshot {
                    p: Prog::POLICE,
                    ..snap(Phase::Countdown)
                },
                21
            ),
            (17, 0, 0.0)
        );
        // Done: what was reached. 12.4 with 10 set: 12 levels, 11 run,
        // 4 of the 12th's 11 shuttles.
        let done = |level, shuttle, shuttles| {
            level_segments(
                &Snapshot {
                    level,
                    shuttle,
                    shuttles,
                    ..snap(Phase::Done)
                },
                10,
            )
        };
        assert_eq!(done(12, 4, 11), (12, 11, 4.0 / 11.0));
        assert_eq!(done(6, 2, 10), (10, 5, 0.2));
        // Every level run: all of it.
        assert_eq!(done(21, 16, 16), (21, 20, 1.0));
        // Ended on the watch unheard: no level yet, none filled.
        assert_eq!(done(0, 0, 7), (10, 0, 0.0));
        // The label says of how many.
        let s = Snapshot {
            level: 11,
            ..snap(Phase::Running)
        };
        let n = level_segments(&s, 10).0;
        assert_eq!(ring_label(&s, n), "Level 11 of 11, shuttle 3/8, 2.0 s left");
    }

    /// Alternating levels: the whole test's ring fills in the order the
    /// levels are run, a step back a segment of its own, each timed as it
    /// was run.
    #[test]
    fn the_test_ring_fills_in_the_order_levels_are_run() {
        let p = Prog::STANDARD.with_alt(tables::Alt::new(2, 50));
        let at = |t: f64| {
            let at = tables::position(20, t, p);
            Snapshot {
                p,
                t,
                level: at.level,
                shuttle: at.shuttle,
                shuttles: at.of,
                back_from: at.back_from,
                next: at.next,
                stage: at.stage,
                left: at.next_at - t,
                dur: at.next_at - at.shuttle_start,
                ..snap(Phase::Running)
            }
        };
        let stages = tables::stages(20, p);
        let spans = tables::stage_spans(20, p);
        assert_eq!(stages.len(), spans.len());
        for (i, (stage, &(from, long))) in stages.iter().zip(&spans).enumerate() {
            let s = at(from + long * 0.5);
            let (seg, (run, into, part)) = test_ring(&s, 10, 100.0);
            assert_eq!((run, part), (i as u32, true), "{stage:?}");
            assert!(run < seg.n, "{stage:?}: on the ring");
            assert!((into - 0.5).abs() < 1e-3, "{stage:?}: {into}");
            assert_eq!(seg.number(run), stage.level, "{stage:?}");
        }
        // Ready: every level to 10 and the steps back between them, none run.
        let (seg, fill) = test_ring(
            &Snapshot {
                p,
                ..snap(Phase::Ready)
            },
            10,
            100.0,
        );
        assert_eq!((seg.n, fill), (18, (0, 0.0, false)));
        // Done, by the score: 5.3 is in the new level 5, 5.0 level 4 run to
        // its end, 1.0 nothing.
        let done = |level, shuttle| {
            let s = Snapshot {
                p,
                level,
                shuttle,
                shuttles: 9,
                ..snap(Phase::Done)
            };
            test_ring(&s, 10, 100.0).1
        };
        assert_eq!(done(5, 3), (7, 3.0 / 9.0, true));
        assert_eq!(done(5, 0), (6, 0.0, true));
        assert_eq!(done(1, 0), (0, 0.0, true));
        // Stopped 3 of 4 shuttles into the step back after level 4: that
        // much of it too, and the box says so.
        let score = Score {
            level: 5,
            shuttle: 0,
        };
        let r = Finished {
            p,
            score,
            dist: (tables::total_shuttles(20, 5, 0, p) + 3) * 20,
            m: 20,
            dur: 0.0,
            f: None,
            on_phone: true,
            completed: false,
            unheard: false,
            late: None,
            tm: 0,
        };
        assert_eq!(
            done_score(&r),
            ("4.9+3".into(), "level 4, then 3 of the step back".into())
        );
        let s = Snapshot {
            p,
            level: 5,
            shuttle: 0,
            result: Some(r),
            ..snap(Phase::Done)
        };
        assert_eq!(test_ring(&s, 10, 100.0).1, (6, 0.75, true));
        // Any other test's is as it was: a segment a level.
        let s = snap(Phase::Running);
        let (shown, run, into) = level_segments(&s, 10);
        assert_eq!(
            test_ring(&s, 10, 100.0),
            (Segments::new(shown, 100.0, SEGMENT_GAP), (run, into, true))
        );
    }

    /// The three rings inside one another, each clear of the next, the
    /// whole test's the widest, with its gaps visible at 21 levels.
    #[test]
    fn the_three_rings_nest() {
        for d in [ring_size(0.0), ring_size(288.0), ring_size(1000.0)] {
            let g = geometry(d);
            // The level's outside, the shuttle's inside it, as thick, the
            // whole test's inside that, more than twice as thick, and
            // close: the gap between two is there, and a good deal
            // narrower than a ring.
            assert!(g.r_level + g.w / 2.0 <= d / 2.0, "{d}: {g:?}");
            let gap_out = (g.r_level - g.w / 2.0) - (g.r_shuttle + g.w / 2.0);
            let gap_in = (g.r_shuttle - g.w / 2.0) - (g.r_test + g.w_test / 2.0);
            assert_eq!((gap_out, gap_in), (g.gap, g.gap), "{d}: {g:?}");
            assert!(g.gap >= 2.0 && g.gap <= g.w / 2.0, "{d}: {g:?}");
            assert!(g.w >= 3.0, "{d}: {g:?}");
            assert!(g.w_test >= 2.0 * g.w, "{d}: {g:?}");
            assert_eq!(g.room, g.r_test - g.w_test / 2.0);
            // Each zone has a couple of points of its height at the least
            // on a phone.
            let zone = g.w_test / 5.0;
            assert!(d < 288.0 || zone >= 4.0, "{d}: {zone}");
            // 21 segments of the whole test's ring: each a good deal longer
            // than the gap between them.
            let each = g.r_test * TAU / 21.0;
            assert!(each >= 4.0 * SEGMENT_GAP, "{d}: {each}");
        }
    }

    #[test]
    fn the_arcs_are_smooth_and_go_clockwise_from_twelve() {
        let c = Pos2::new(100.0, 100.0);
        let pts = arc_points(c, 50.0, 0.0, 0.25);
        // Twelve o'clock to three.
        assert!((pts[0] - Pos2::new(100.0, 50.0)).length() < 1e-3);
        assert!((*pts.last().unwrap() - Pos2::new(150.0, 100.0)).length() < 1e-3);
        // A point every couple of points' length, at most.
        assert!(pts.windows(2).all(|w| (w[1] - w[0]).length() <= 2.01));
    }

    #[test]
    fn done_says_where_the_result_is() {
        let r = Finished {
            late: None,
            tm: 0,
            m: 20,
            p: Prog::STANDARD,
            score: Score {
                level: 7,
                shuttle: 4,
            },
            dist: 1000,
            dur: 400.0,
            f: Some("beeptest.1.csv".into()),
            on_phone: false,
            completed: false,
            unheard: false,
        };
        assert!(done_words(&r, false).0.contains("next sync"));
        assert!(done_words(&r, true).0.contains("and here"));
        let phone = Finished {
            on_phone: true,
            f: Some("beepphone.1.csv".into()),
            ..r.clone()
        };
        assert_eq!(
            done_words(&phone, true),
            (
                "Run on the phone alone, and saved here, with no heart rate.".into(),
                false
            )
        );
        let lost = Finished {
            on_phone: true,
            f: None,
            ..r.clone()
        };
        assert!(done_words(&lost, false).1);
        // Ended on the watch unheard: no score, and not said to be saved.
        let unheard = Finished {
            score: Score::default(),
            dist: 0,
            dur: 0.0,
            unheard: true,
            ..r
        };
        let (words, warn) = done_words(&unheard, false);
        assert!(words.contains("if it was saved") && !warn, "{words}");
        let s = Snapshot {
            result: Some(unheard),
            ..snap(Phase::Done)
        };
        assert_eq!(ring_label(&s, 10), "Done: ended on the watch");
        assert!(centre(&s).is_empty());
        let unheard = s.result.unwrap();
        assert_eq!(done_score(&unheard), ("--".into(), "on the watch".into()));
        let r = Finished {
            score: Score {
                level: 7,
                shuttle: 10,
            },
            unheard: false,
            ..unheard
        };
        assert_eq!(
            done_score(&r),
            ("7.10".into(), "level 7, shuttle 10".into())
        );
    }

    #[test]
    fn the_words_for_the_test_and_the_watch() {
        assert_eq!(
            test_words(18, Prog::custom(8.5, 0.25).unwrap(), true, false),
            "18 m · 8.5, 8.75, 9.0... kmh · GPS speed"
        );
        assert_eq!(watch_words(WatchLine::InStep, true).0, Dot::Green);
        assert!(
            watch_words(WatchLine::NotConnected, false)
                .1
                .contains("no heart rate")
        );
        assert_eq!(watch_words(WatchLine::NeedsUpdate, false).0, Dot::Amber);
    }

    #[test]
    fn a_state_takes_taps_once_it_has_shown_a_moment() {
        let mut s = State::default();
        assert!(!s.settled(0.0));
        s.see(&snap(Phase::Ready), 1.0);
        assert!(!s.settled(1.2));
        assert!(s.settled(1.5));
        // The same phase again doesn't start it over.
        s.see(&snap(Phase::Ready), 2.0);
        assert!(s.settled(2.0));
        s.see(&snap(Phase::Countdown), 2.0);
        assert!(!s.settled(2.1));
    }
}
