//! The targets on the Test page's rings (`crate::targets`): the police
//! roles' standards (`crate::police`), when Settings' "Police role levels
//! on the rings" is on, and the runner's own, from the Levels pop-up
//! ([`place`]), with any test: on the UK police test each role's is where
//! the College puts it; on another, at the same level and shuttle of that
//! test's own table (a target past the shuttles its level has is at the
//! level's end, with any other there in one label), only as a guide. (The
//! words below say standards; the runner's own are the same.)
//!
//! **On the outer ring** (the level being run) the standards of that level,
//! written along the ring:
//!
//! - **Where**: at the end of the standard's shuttle (the gap between that
//!   shuttle's segment and the next: the text starts on the next).
//! - **How**: a tick across the band at each mark ([`TICK`]), and the
//!   label's text inside the band, centred on the ring's radius, a glyph at
//!   a time, each turned to the ring's tangent at its place, in the ring's
//!   width's [`FONT_OF_W`] (no text below [`FONT_MIN`]). A label runs
//!   clockwise from its mark; one whose middle is on the lower half (three
//!   to nine o'clock) is turned over, its glyphs from its far end back to
//!   the mark, tops to the centre, so that it reads left to right there
//!   too, as on a coin.
//! - **Cut**: a label ends at the next one's mark on its ring (or at
//!   twelve o'clock), less half the font's size: what doesn't fit is cut a
//!   character at a time, with nothing put after the cut (a "…" would
//!   take the room of two or three letters); with no room for a
//!   character, only its tick shows.
//! - **The gaps**: where a label's text (as drawn, after cutting) is over
//!   the gap between two segments, that gap isn't drawn ([`closed_gaps`];
//!   the Test page's segment painter meets the two segments under the
//!   text). The gap at a label's own mark stays, and its tick is drawn just
//!   past it ([`Segments::line_at`]), so that where one shuttle (or level)
//!   ends and the next begins always shows. (At twelve o'clock, where the
//!   ring ends, just before it: past it is the ring's start.)
//! - **Colour**: each glyph and tick dark or light, whichever reads better
//!   on what's under it ([`Ink::on`]): the track, the plain fill, or the
//!   heart rate's colour there. A standard the test has achieved
//!   ([`achieved`]) is green instead ([`GREEN_INK`]), dark or pale the same
//!   way.
//!
//! **On the innermost ring** (the whole test) every standard whose level
//! the ring shows has its tick, inside that level's segment at the fraction
//! of it the standard's shuttles are (where the fill is when the standard is
//! reached), and its label inside the circle, as a spoke ([`spokes`]):
//!
//! - **How**: the text along the radius, from just inside the ring towards
//!   the centre, read from the centre out when its mark is on the right
//!   half and from the ring in on the left half (never upside down, but
//!   for the little one turned across six or twelve o'clock is), in the
//!   room's
//!   [`SPOKE_FONT`]; a thin line from the tick to where the text starts.
//!   All three are orange ([`TARGET_TEXT`], the tick [`TARGET_LINE`]), so
//!   that the levels' numbers can be written over the ticks; an achieved
//!   standard's are the page's green for text.
//! - **Apart**: standards a shuttle or two apart would be written over one
//!   another, so spokes too close are turned apart, each as little as it
//!   takes, the nearer the centre they reach the more. When that would take
//!   one more than [`SPOKE_SHIFT`] from its mark, all are cut to fewer
//!   whole roles (the first one cut by characters only when it alone
//!   doesn't fit) until it doesn't.
//! - **The middle**: a spoke stops short of whatever is written in the
//!   middle (Start, the countdown: `avoid`), and of the centre
//!   itself ([`SPOKE_KEEP`]), each spoke's room for that taken before they
//!   are turned apart, so they are spread by the lengths they're drawn at.
//!   What the middle leaves is as many of its roles, from the first, as fit
//!   whole, or nothing but its tick when not even the first does (a few
//!   letters of a role, "AF" beside "DI AFO", would read as another).
//!
//! **The runner's own bests** ([`Bests`], [`own_marks`]: the personal best,
//! today's best and the last day's) are marks on the innermost ring like a
//! standard's, roles on or off, in purple: the tick as wide
//! ([`PB_TICK`], [`PURPLE_LINE`]), the only one where a standard is at the
//! same place, the line and text purple ([`PURPLE_TEXT`]), green once
//! reached.
//! "PB 9.4", "Today 8.8" and "Last 9.1" are written whole, or their words
//! alone where that doesn't fit, never cut ("PB 9" would be another
//! score). Two with the same score have the same tick and a label each.
//!
//! **The numbers** ([`numbers`]), with any test: each segment of the outer
//! ring has its shuttle's number in its middle, and each of the innermost
//! its level's (with alternating levels, the level stepped back to in a
//! step back's), written along the ring as the labels are, in the same
//! font; none that wouldn't fit its segment, or a shuttle's where it would
//! be over a label's text or tick ([`label_spans`]). The levels' are larger
//! than the shuttles' ([`level_numbers`]), and written over the labels'
//! ticks, whose colours are mid tones both inks read on ([`LineInk`]).
//!
//! **The size**: the labels are as large as they can be without more of them
//! being cut than at the smallest ([`largest`]).
//!
//! All of it is pure layout (tested with the app's own fonts) but
//! [`paint`], [`paint_spokes`] and [`paint_glyphs`].

use crate::run::{Phase, Snapshot};
use crate::tables::{self, Alt, Intervals, Point, Score};
use crate::targets::Label;
use egui::{Color32, FontId, Pos2, Rect, Vec2};
use std::f32::consts::{PI, TAU};

/// The tick at a label's mark: how thick, points.
pub const TICK: f32 = 1.5;
/// The labels' font, as a fraction of the ring's width: as large as fits
/// with a little air.
pub const FONT_OF_W: f32 = 0.8;
/// The smallest font written, points: on a ring too thin for it, only the
/// ticks show.
pub const FONT_MIN: f32 = 7.0;
/// The room left before the next label's mark, as a fraction of the font's
/// size.
const PAD: f32 = 0.5;
/// The room between a mark (its tick) and its text, as a fraction of the
/// font's size, besides half the tick.
const LEAD: f32 = 0.25;

/// The spokes' font, as a fraction of the room inside the innermost ring
/// (its inner radius), and the largest it gets, points.
pub const SPOKE_FONT: f32 = 0.125;
pub const SPOKE_FONT_MAX: f32 = 16.0;
/// The room between the innermost ring and a spoke's text, as a fraction of
/// the font's size.
const SPOKE_LEAD: f32 = 0.7;
/// The middle no spoke reaches into, as a fraction of the room.
pub const SPOKE_KEEP: f32 = 0.15;
/// How far a spoke may be turned from its mark to clear its neighbours (a
/// fraction of a turn) before all of them are cut shorter instead.
pub const SPOKE_SHIFT: f32 = 0.03;
/// The same with no more spokes than the runner's own bests: their lines
/// say whose each is however far they're turned.
const FEW: usize = 3;
const FEW_SHIFT: f32 = 0.05;
/// The room two spokes next to each other keep, in line heights: a line
/// and a little air.
const SPOKE_AIR: f32 = 1.08;
/// The shortest the spokes are cut to for that, in font sizes.
const SPOKE_SHORTEST: f32 = 2.0;

/// The spokes' font for `room` inside the innermost ring, at its largest
/// ([`largest`]): `None` when its smallest would be under [`FONT_MIN`].
pub fn spoke_font_size(room: f32) -> Option<f32> {
    Some((room * SPOKE_FONT).min(SPOKE_FONT_MAX)).filter(|&s| s * SPOKE_LEAST >= FONT_MIN)
}

/// The font for a ring `w` thick, at its largest ([`largest`]): `None` when
/// its smallest would be under [`FONT_MIN`].
pub fn font_size(w: f32) -> Option<f32> {
    Some(w * FONT_OF_W).filter(|&s| s * LEAST >= FONT_MIN)
}

/// A ring's segments as the Test page draws them: `n` of them, with `gap`
/// (a fraction of a turn) between each two. Gap `k` (1 to `n`) is the one at
/// `k / n` of a turn ([`Segments::edge`]), between segment `k - 1` and
/// segment `k` (gap `n` is at twelve o'clock).
///
/// With alternating levels (`alt`) the whole test's ring has a segment each
/// time a level is run, in that order (`tables::stages`): level 1, level 2,
/// a step back, level 3, a step back... A step back's is as much shorter
/// (or longer) as it runs of its level, but never under [`BACK_LEAST`].
///
/// Interval training's rings have a segment for each part (`parts`), as long
/// as it takes: the warm-up, then a hard part, its recovery, a hard part...
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segments {
    pub n: u32,
    pub gap: f32,
    pub alt: Option<Alt>,
    /// How long interval training's parts are ([`Segments::parts`]).
    pub parts: Option<Parts>,
}

/// How long the parts of interval training are, s: the warm-up before the
/// first (0 with none on the ring), the hard parts and the recoveries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parts {
    warm: f32,
    work: f32,
    rest: f32,
}

/// The shortest a step back's segment is, of a level's: its number still
/// fits on the usual ring.
const BACK_LEAST: f32 = 0.35;

impl Segments {
    /// `n` segments on a ring of radius `r` with gaps `gap_px` points long
    /// (never more than 0.3 of a segment).
    pub fn new(n: u32, r: f32, gap_px: f32) -> Segments {
        Segments {
            n,
            gap: (gap_px / (r * TAU)).min(0.3 / n as f32),
            alt: None,
            parts: None,
        }
    }

    /// The whole session's ring of `n` intervals: each hard part and each
    /// recovery between two divided off (Chris, 2 Jan), as long as it
    /// takes, after the warm-up. None after the last.
    pub fn session(iv: Intervals, n: u32, r: f32, gap_px: f32) -> Segments {
        let n = (2 * n).saturating_sub(1).max(1) + u32::from(iv.warm > 0);
        Segments::parts(iv.warm, iv.work, iv.rest, n, r, gap_px)
    }

    /// `n` parts: one of `first` s (0 for none), then of `work` and `rest`
    /// s in turn.
    pub fn parts(first: u16, work: u16, rest: u16, n: u32, r: f32, gap_px: f32) -> Segments {
        let parts = Parts {
            warm: first.into(),
            work: work.into(),
            rest: rest.into(),
        };
        let mut seg = Segments {
            n,
            gap: 0.0,
            alt: None,
            parts: Some(parts),
        };
        let least = [parts.warm, parts.work, parts.rest]
            .into_iter()
            .filter(|&s| s > 0.0)
            .fold(f32::INFINITY, f32::min);
        seg.gap = (gap_px / (r * TAU)).min(0.3 * least / seg.units(seg.n));
        seg
    }

    /// The whole test's ring of `levels` levels alternating as `alt`, to the
    /// end of the last of them, or with `past` of the step back after it.
    pub fn alternating(levels: u32, past: bool, alt: Alt, r: f32, gap_px: f32) -> Segments {
        let mut seg = Segments {
            n: 0,
            gap: 0.0,
            alt: Some(alt),
            parts: None,
        };
        seg.n = seg.of_level(levels) + 1 + u32::from(past && levels > 1);
        let least = seg.back_share().min(1.0) / seg.units(seg.n);
        seg.gap = (gap_px / (r * TAU)).min(0.3 * least);
        seg
    }

    /// How long a step back's segment is, of a level's.
    fn back_share(self) -> f32 {
        self.alt
            .map_or(1.0, |a| (f32::from(a.pct) / 100.0).max(BACK_LEAST))
    }

    /// How long the first `k` segments are, in levels (interval training's
    /// parts in seconds).
    fn units(self, k: u32) -> f32 {
        if let Some(Parts { warm, work, rest }) = self.parts {
            let (first, k) = match k.checked_sub(1) {
                Some(after) if warm > 0.0 => (warm, after),
                _ => (0.0, k),
            };
            return first + (k / 2) as f32 * (work + rest) + (k % 2) as f32 * work;
        }
        if self.alt.is_none() {
            return k as f32;
        }
        // (Segments 2, 4, 6... are the steps back.)
        let backs = k.saturating_sub(1) / 2;
        (k - backs) as f32 + backs as f32 * self.back_share()
    }

    /// Which segment `level` run as a new one is.
    pub fn of_level(self, level: u32) -> u32 {
        match level {
            0 | 1 => 0,
            l if self.alt.is_some() => 2 * l - 3,
            l => l - 1,
        }
    }

    /// The number of segment `i`: its place, or with alternating levels the
    /// level it is. In interval training the interval's, on its hard part; 0
    /// for none, on the others.
    pub fn number(self, i: u32) -> u32 {
        if let Some(parts) = self.parts {
            return match i.checked_sub(u32::from(parts.warm > 0.0)) {
                Some(i) if i.is_multiple_of(2) => i / 2 + 1,
                _ => 0,
            };
        }
        match self.alt {
            Some(alt) if i >= 2 && i.is_multiple_of(2) => alt.level(i / 2 + 1),
            Some(_) if i > 0 => (i + 3) / 2,
            _ => i + 1,
        }
    }

    /// How many levels it shows, each once.
    #[cfg(test)]
    pub fn levels(self) -> u32 {
        if self.alt.is_some() {
            (self.n + 2) / 2
        } else {
            self.n
        }
    }

    /// Where the test is on the whole test's ring once it got to `to`, with
    /// `shuttles` in each level; `None` past what the ring shows. With
    /// alternating levels, a level's start (its 0, scored as the level
    /// before ends) is before the step back between the two, or as far into
    /// that as `to` is.
    fn point_at(self, to: Point, shuttles: &[u32]) -> Option<f32> {
        let Score { level, shuttle } = to.score;
        let of = |level: u32| shuttles.get((level as usize).checked_sub(1)?).copied();
        let (i, done, of) = match self.alt {
            Some(alt) if shuttle == 0 && level > 1 && to.back > 0 => {
                let of = alt.shuttles(of(alt.level(level - 1))?);
                (self.of_level(level - 1) + 1, to.back, of)
            }
            Some(_) if shuttle == 0 && level > 1 => (self.of_level(level - 1), 1, 1),
            _ => (self.of_level(level), shuttle, of(level)?),
        };
        let (a0, a1) = self.bounds(i);
        let into = (done as f32 / of.max(1) as f32).clamp(0.0, 1.0);
        (level > 0 && i < self.n).then_some(a0 + (a1 - a0) * into)
    }

    /// Where gap `k` is, in turns: the middle of it, between segment
    /// `k - 1` and segment `k`.
    pub fn edge(self, k: u32) -> f32 {
        self.units(k) / self.units(self.n)
    }

    /// Where the line of a mark at `at` is drawn, `tick` wide (both in
    /// turns), so that it's over no gap: a mark on one (a level's or a
    /// shuttle's end, or the next one's start) has it just past the gap, but
    /// at the ring's end just before it (past that is the ring's start); one
    /// so near a gap that its line would reach into it, beside it on its own
    /// side.
    pub fn line_at(self, at: f32, tick: f32) -> f32 {
        let (half, clear) = (self.gap / 2.0, (self.gap + tick) / 2.0);
        for k in 0..=self.n {
            let edge = self.edge(k);
            let from = at - edge;
            if from.abs() < clear {
                let on = from.abs() <= half + 1e-6;
                let past = if on { k < self.n } else { from > 0.0 };
                return if past { edge + clear } else { edge - clear };
            }
        }
        at
    }

    /// Segment `i`'s ends, from and to, in turns, its gaps all open.
    pub fn bounds(self, i: u32) -> (f32, f32) {
        (
            self.edge(i) + self.gap / 2.0,
            self.edge(i + 1) - self.gap / 2.0,
        )
    }

    /// Segment `i`'s ends with the gaps `closed` closed: each reaches to
    /// the middle of a closed gap beside it.
    pub fn ends(self, i: u32, closed: &[u32]) -> (f32, f32) {
        let (a0, a1) = self.bounds(i);
        (
            if closed.contains(&i) {
                self.edge(i)
            } else {
                a0
            },
            if closed.contains(&(i + 1)) {
                self.edge(i + 1)
            } else {
                a1
            },
        )
    }

    /// How far segment `i`'s fill reaches (`run` segments filled, and
    /// `into` of the next when `part`), in turns: its start ([`Self::ends`])
    /// or before when it has none.
    pub fn filled(self, i: u32, (run, into, part): (u32, f32, bool), closed: &[u32]) -> f32 {
        let (a0, a1) = self.bounds(i);
        let (e0, e1) = self.ends(i, closed);
        // (Filled whole across a closed gap at its end; with that gap open,
        // to where `into` takes it, as the rings always were.)
        let whole = i < run || (i == run && part && into >= 1.0 && e1 != a1);
        if whole {
            e1
        } else if i == run && part && into > 0.0 {
            a0 + (a1 - a0) * into
        } else {
            e0
        }
    }

    /// The segment `turn` is on (with the gaps `closed` closed), or `None`
    /// in a gap.
    pub fn at(self, turn: f32, closed: &[u32]) -> Option<u32> {
        (0..self.n).find(|&j| {
            let (e0, e1) = self.ends(j, closed);
            (e0..=e1).contains(&turn)
        })
    }
}

/// A ring the labels go on: its radius, how thick it is and its segments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub r: f32,
    pub w: f32,
    pub seg: Segments,
}

/// A label's mark on a ring: where (a fraction of a turn clockwise from
/// twelve o'clock), whether that's at a gap (the outer ring's: the text
/// starts past it), the label, its standard, and whether the test shown
/// has achieved it ([`place`] says).
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub at: f32,
    pub on_gap: bool,
    pub text: String,
    pub standard: Point,
    pub done: bool,
    /// One of the runner's own bests on this test type, not a role's
    /// standard ([`own_marks`]).
    pub own: bool,
}

/// Whether `standard` ("5.4") is achieved in the test `s` shows:
/// running, once the shuttles completed so far reach it; done, by its
/// result's score (none while that's still to come from the watch); never
/// ready or counting down.
pub fn achieved(s: &Snapshot, standard: Point) -> bool {
    let reached = match (s.phase, &s.result) {
        // (A step back comes after a level run to its end.)
        (Phase::Running, _) if s.back_from.is_some() => Point {
            score: Score {
                level: s.back_from.unwrap_or_default() + 1,
                shuttle: 0,
            },
            back: s.shuttle,
        },
        // (And a level after all of the step back before it.)
        (Phase::Running, _) => Point {
            score: Score {
                level: s.level,
                shuttle: s.shuttle,
            },
            back: u32::MAX,
        },
        (Phase::Done, Some(r)) if !r.unheard => r.point(),
        _ => return false,
    };
    standard <= reached
}

/// The standards on the whole test's ring of `seg.n` levels of the police
/// test ([`inner_marks_of`] its table).
#[cfg(test)]
pub fn inner_marks(seg: Segments) -> Vec<Mark> {
    inner_marks_of(
        &tables::shuttles(tables::POLICE_COURSE, tables::Prog::POLICE),
        seg,
        &crate::targets::labels(true, &[]),
    )
}

/// The targets `labels` on the whole test's ring (`seg`), for a
/// test whose levels have `shuttles` each: each whose level it shows, in
/// its level's segment at the fraction of it the target's shuttles are (at
/// its end for one past them).
pub fn inner_marks_of(shuttles: &[u32], seg: Segments, labels: &[Label]) -> Vec<Mark> {
    let marks = labels
        .iter()
        .filter(|l| l.level >= 1)
        .filter_map(|l| {
            let of = *shuttles.get(l.level as usize - 1)?;
            let standard = Point::from(Score {
                level: l.level,
                shuttle: l.shuttle.min(of),
            });
            Some(Mark {
                at: seg.point_at(standard, shuttles)?,
                on_gap: false,
                standard,
                text: l.text(),
                done: false,
                own: false,
            })
        })
        .collect();
    merged(marks)
}

/// `marks` (in order) with those at the same place made one, their texts
/// joined with ", ": standards past a short level's shuttles all end up at
/// its end.
fn merged(marks: Vec<Mark>) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::with_capacity(marks.len());
    for m in marks {
        match out.last_mut() {
            Some(last) if last.at == m.at => {
                last.text.push_str(", ");
                last.text.push_str(&m.text);
            }
            _ => out.push(m),
        }
    }
    out
}

/// The targets `labels` on `level`, on the level's ring of `seg.n`
/// shuttles: each at the end of its shuttle, the gap before the next
/// segment (twelve o'clock for one at the level's end).
pub fn outer_marks(level: u32, seg: Segments, labels: &[Label]) -> Vec<Mark> {
    merged(
        labels
            .iter()
            .filter(|l| l.level == level)
            .map(|l| Mark {
                at: l.shuttle.min(seg.n) as f32 / seg.n.max(1) as f32,
                on_gap: true,
                standard: Point::from(Score {
                    level: l.level,
                    shuttle: l.shuttle.min(seg.n),
                }),
                text: l.text(),
                done: false,
                own: false,
            })
            .collect(),
    )
}

/// The runner's own bests on the test type being run, each how far its
/// result got: of all time, of today, and of the last day before today
/// with a test of this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bests {
    pub pb: Option<Point>,
    pub today: Option<Point>,
    pub last: Option<Point>,
}

/// The runner's own `bests` on the whole test's ring (`seg`), for a test
/// whose levels have `shuttles` each: each where the fill is when the test
/// reaches it, as a standard's mark is ([`inner_marks_of`]), written
/// "PB 9.4", or "PB 7.10+3" in a step back. None of one whose level the ring doesn't show (it
/// grows to it as the test does), or that's no score at all.
pub fn own_marks(shuttles: &[u32], seg: Segments, bests: Bests) -> Vec<Mark> {
    [(PB, bests.pb), ("Today", bests.today), ("Last", bests.last)]
        .into_iter()
        .filter_map(|(name, best)| {
            let best = best?;
            Some(Mark {
                at: seg.point_at(best, shuttles)?,
                on_gap: false,
                text: format!("{name} {}", best.text(shuttles, seg.alt)),
                standard: best,
                done: false,
                own: true,
            })
        })
        .collect()
}

/// What the personal best's spoke starts with.
pub const PB: &str = "PB";
/// The runner's own bests' ticks, as wide as a standard's ([`TICK`]): their
/// purple tells them apart, points.
pub const PB_TICK: f32 = TICK;

/// The font the labels are measured and drawn in: its size, its line's
/// height, and the left edge of each character of a text as laid out, then
/// its whole width (one more than the characters).
pub struct Measure<'a> {
    pub size: Option<f32>,
    pub height: f32,
    pub edges: &'a dyn Fn(&str) -> Vec<f32>,
}

/// One glyph placed on a ring: its middle at `turn` on the ring's radius,
/// turned `angle` radians clockwise, `size` its advance and line height.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub ch: char,
    pub turn: f32,
    pub angle: f32,
    pub size: Vec2,
}

impl Glyph {
    /// Its middle, on a ring of radius `r` around `c`.
    pub fn centre(&self, c: Pos2, r: f32) -> Pos2 {
        c + r * dir(self.turn)
    }

    /// Its box's corners there.
    #[cfg(test)]
    pub fn corners(&self, c: Pos2, r: f32) -> [Pos2; 4] {
        let m = self.centre(c, r);
        let rot = egui::emath::Rot2::from_angle(self.angle);
        let h = self.size / 2.0;
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| m + rot * Vec2::new(x * h.x, y * h.y))
    }
}

/// A label laid out on its ring.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Its mark, in turns.
    pub at: f32,
    /// Where its tick is drawn: past the gap there ([`Segments::line_at`]).
    pub line: f32,
    /// What's written: the label, cut to fit; empty when nothing fits.
    pub text: String,
    /// Where the written text starts and ends, in turns (both the tick
    /// when nothing is written).
    pub from: f32,
    pub to: f32,
    /// Turned over (on the lower half).
    pub flipped: bool,
    pub glyphs: Vec<Glyph>,
    /// Its standard is achieved: green.
    pub done: bool,
}

/// The direction of a point `turn` round from twelve o'clock, clockwise
/// (on the screen, y down).
fn dir(turn: f32) -> Vec2 {
    let a = TAU * turn - TAU / 4.0;
    Vec2::new(a.cos(), a.sin())
}

/// Lays out the labels at `marks` on `ring`, in order round it.
pub fn layout(ring: Ring, marks: &[Mark], font: &Measure<'_>) -> Vec<Placed> {
    let per_turn = ring.r * TAU;
    let size = font.size.unwrap_or(FONT_MIN);
    let pad = PAD * size / per_turn;
    let mut marks: Vec<&Mark> = marks.iter().collect();
    marks.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut out = Vec::new();
    for (i, m) in marks.iter().enumerate() {
        let end = marks.get(i + 1).map_or(1.0, |n| n.at) - pad;
        let line = ring.seg.line_at(m.at, TICK / per_turn);
        let from = line + (TICK / 2.0 + LEAD * size) / per_turn;
        let room = (end - from) * per_turn;
        let text = if font.size.is_some() {
            fit(&m.text, room, font.edges)
        } else {
            String::new()
        };
        let edges = if text.is_empty() {
            vec![0.0]
        } else {
            (font.edges)(&text)
        };
        let width = edges.last().copied().unwrap_or(0.0);
        let (from, to) = if text.is_empty() {
            (line, line)
        } else {
            (from, from + width / per_turn)
        };
        let middle = (m.at + to) / 2.0;
        let flipped = !text.is_empty() && middle > 0.25 && middle < 0.75;
        let glyphs = glyphs(&text, &edges, (from, to), flipped, per_turn, font.height);
        out.push(Placed {
            at: m.at,
            line,
            text,
            from,
            to,
            flipped,
            glyphs,
            done: m.done,
        });
    }
    out
}

/// `text` as it fits in `room` points: whole, or cut a character at a
/// time (and any space or comma it then ends with), with nothing put after
/// the cut, so that a narrow place keeps as many letters as it can; empty
/// when not even a character fits.
fn fit(text: &str, room: f32, edges: &dyn Fn(&str) -> Vec<f32>) -> String {
    let width = |t: &str| edges(t).last().copied().unwrap_or(0.0);
    if width(text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    for n in (1..chars.len()).rev() {
        let kept: String = chars[..n].iter().collect();
        let kept = kept.trim_end_matches([' ', ',']);
        if kept.is_empty() {
            continue;
        }
        if width(kept) <= room {
            return kept.to_string();
        }
    }
    String::new()
}

/// A label written inside the innermost ring, along a radius.
#[derive(Debug, Clone, PartialEq)]
pub struct Spoke {
    /// Its mark's tick on the ring, in turns ([`Segments::line_at`]).
    pub at: f32,
    /// Where its text is, in turns: its mark, or turned from it to clear
    /// its neighbours.
    pub turn: f32,
    /// What's written: the label, cut to fit; empty when nothing fits.
    pub text: String,
    /// How far from the centre the text ends and starts (both `outer` when
    /// nothing is written).
    pub inner: f32,
    pub outer: f32,
    /// The text's line height.
    pub height: f32,
    /// Read from the ring in (its mark is on the left half), not from the
    /// centre out.
    pub flipped: bool,
    /// Its standard is achieved: green.
    pub done: bool,
    /// One of the runner's own bests' ([`own_marks`]).
    pub own: bool,
}

impl Spoke {
    /// How far the text is turned, radians clockwise.
    pub fn angle(&self) -> f32 {
        TAU * self.turn - TAU / 4.0 + if self.flipped { PI } else { 0.0 }
    }

    /// The text's middle, around `c`.
    pub fn middle(&self, c: Pos2) -> Pos2 {
        c + (self.inner + self.outer) / 2.0 * dir(self.turn)
    }

    /// The text's box's corners, around `c`.
    #[cfg(test)]
    pub fn corners(&self, c: Pos2) -> [Pos2; 4] {
        let d = dir(self.turn);
        let across = Vec2::new(-d.y, d.x) * (self.height / 2.0);
        [
            c + self.inner * d - across,
            c + self.outer * d - across,
            c + self.outer * d + across,
            c + self.inner * d + across,
        ]
    }
}

/// How far apart (in turns) two spokes next to each other must be, the
/// nearer to the centre of their inner ends `r` from it, their lines
/// `height` high: a corner of one's box clear of the other's by a little
/// ([`SPOKE_AIR`]).
fn spoke_apart(r: f32, height: f32) -> f32 {
    2.0 * (height * SPOKE_AIR / 2.0).atan2(r.max(1.0)) / TAU
}

/// `at` (in order round the ring) turned apart so that each two neighbours
/// (the last and the first too) are `need(i, j)` apart at the least, each
/// moved as little as that takes.
fn spread(at: &[f32], need: &dyn Fn(usize, usize) -> f32) -> Vec<f32> {
    let n = at.len();
    let mut turn = at.to_vec();
    if n < 2 {
        return turn;
    }
    for _ in 0..400 {
        let mut moved = false;
        for i in 0..n {
            let j = (i + 1) % n;
            let wrap = if j == 0 { 1.0 } else { 0.0 };
            let short = need(i, j) - (turn[j] + wrap - turn[i]);
            if short > 1e-6 {
                turn[i] -= short / 2.0;
                turn[j] += short / 2.0;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    turn
}

/// How long a spoke at `turn`, `height` high, can be from `outer` towards
/// the centre before it would be over one of `avoid` (around the centre) or
/// nearer the centre than `keep`.
fn spoke_room(turn: f32, outer: f32, keep: f32, height: f32, avoid: &[Rect]) -> f32 {
    let d = dir(turn);
    let across = Vec2::new(-d.y, d.x);
    let mut r = outer;
    while r > keep {
        let hit = [-0.5, 0.0, 0.5].into_iter().any(|k| {
            let p = Pos2::ZERO + r * d + k * height * across;
            avoid.iter().any(|a| a.expand(height * 0.1).contains(p))
        });
        if hit {
            return (outer - r - 1.0).max(0.0);
        }
        r -= 1.0;
    }
    (outer - keep).max(0.0)
}

/// Lays out the labels at `marks` (on the innermost ring) as spokes inside
/// it: `room` is the ring's inner radius, `avoid` what is written in the
/// middle, around the centre.
pub fn spokes(room: f32, marks: &[Mark], font: &Measure<'_>, avoid: &[Rect]) -> Vec<Spoke> {
    let mut marks: Vec<&Mark> = marks.iter().collect();
    marks.sort_by(|a, b| a.at.total_cmp(&b.at));
    let at: Vec<f32> = marks.iter().map(|m| m.at).collect();
    let size = font.size.unwrap_or(FONT_MIN);
    let outer = room - SPOKE_LEAD * size;
    let keep = room * SPOKE_KEEP;
    let width = |t: &str| {
        if t.is_empty() {
            0.0
        } else {
            (font.edges)(t).last().copied().unwrap_or(0.0)
        }
    };
    // As long as they can be, each stopping short of the middle's text at
    // its mark, then shorter until none is turned far from its mark.
    let mut len = if font.size.is_some() {
        (outer - keep).max(0.0)
    } else {
        0.0
    };
    let rooms: Vec<f32> = at
        .iter()
        .map(|&a| spoke_room(a, outer, keep, font.height, avoid))
        .collect();
    let (mut texts, turn) = loop {
        let texts: Vec<String> = marks
            .iter()
            .zip(&rooms)
            .map(|(m, &room)| {
                if m.own {
                    // (Its word stays when the rest are cut shorter than
                    // it: they may be on its line, which would seem theirs.)
                    let word = width(own_word(&m.text));
                    fit_own(&m.text, room.min(len.max(word)), font.edges)
                } else if room < len {
                    whole_roles(&m.text, room, font.edges)
                } else {
                    fit_roles(&m.text, len, font.edges)
                }
            })
            .collect();
        let inner: Vec<f32> = texts.iter().map(|t| outer - width(t)).collect();
        // Those with text written turned apart from each other, the next
        // written one their neighbour (one with nothing written between
        // two keeps neither from the other); the rest stay at their marks.
        let written: Vec<usize> = (0..texts.len()).filter(|&i| !texts[i].is_empty()).collect();
        let need = |a: usize, b: usize| {
            let (i, j) = (written[a], written[b]);
            spoke_apart(inner[i].max(inner[j]), font.height)
        };
        let apart = spread(&written.iter().map(|&i| at[i]).collect::<Vec<f32>>(), &need);
        let mut turn = at.clone();
        for (&i, t) in written.iter().zip(apart) {
            turn[i] = t;
        }
        let shift = turn
            .iter()
            .zip(&at)
            .map(|(t, a)| (t - a).abs())
            .fold(0.0, f32::max);
        let most = if marks.len() <= FEW {
            FEW_SHIFT
        } else {
            SPOKE_SHIFT
        };
        if shift <= most || len <= SPOKE_SHORTEST * size {
            break (texts, turn);
        }
        len -= size / 2.0;
    };
    // Each stops short of the middle's text where it was turned to (shorter
    // never brings two nearer each other).
    for ((text, &turn), m) in texts.iter_mut().zip(&turn).zip(&marks) {
        if !text.is_empty() {
            let room = spoke_room(turn, outer, keep, font.height, avoid);
            if width(text) > room {
                *text = if m.own {
                    fit_own(&m.text, room, font.edges)
                } else {
                    whole_roles(text, room, font.edges)
                };
            }
        }
    }
    marks
        .iter()
        .zip(texts)
        .zip(turn)
        .map(|((m, text), turn)| {
            let turn = if text.is_empty() { m.at } else { turn };
            Spoke {
                at: m.at,
                turn,
                inner: outer - width(&text),
                outer,
                height: font.height,
                // (By its mark's side, not where it was turned to: one
                // nudged across six o'clock reads the way its neighbours
                // do.)
                flipped: m.at.rem_euclid(1.0) > 0.5,
                text,
                done: m.done,
                own: m.own,
            }
        })
        .collect()
}

/// A segment's number, written in its middle along the ring.
#[derive(Debug, Clone, PartialEq)]
pub struct Number {
    /// Its segment, from 0.
    pub segment: u32,
    /// The segment's number, from 1.
    pub n: u32,
    /// Where its text starts and ends, in turns.
    pub from: f32,
    pub to: f32,
    pub glyphs: Vec<Glyph>,
}

/// The room a number keeps from a label's text or tick and from its
/// segment's ends, as a fraction of the font's size.
const NUMBER_PAD: f32 = 0.35;

/// The parts of a ring of radius `r` its labels' text and ticks take (from,
/// to, in turns): a number isn't written over them.
pub fn label_spans(placed: &[Placed], r: f32) -> Vec<(f32, f32)> {
    let tick = TICK / 2.0 / (r * TAU);
    placed
        .iter()
        .map(|p| (p.line.min(p.from) - tick, p.line.max(p.to) + tick))
        .collect()
}

/// The number of each of `ring`'s segments ([`Segments::number`]: 1 for the
/// first, clockwise from twelve o'clock), in the segment's middle, along the ring (turned
/// over on the lower half, as the labels are): none for a segment too short
/// for its number, or where it would be over one of `taken` (see
/// [`label_spans`]), or with no font.
pub fn numbers(ring: Ring, font: &Measure<'_>, taken: &[(f32, f32)]) -> Vec<Number> {
    let Some(size) = font.size else {
        return Vec::new();
    };
    let per_turn = ring.r * TAU;
    let pad = NUMBER_PAD * size / per_turn;
    (0..ring.seg.n)
        .filter_map(|i| {
            let n = Some(ring.seg.number(i)).filter(|&n| n > 0)?;
            let text = n.to_string();
            let edges = (font.edges)(&text);
            let width = edges.last().copied().unwrap_or(0.0) / per_turn;
            let (a0, a1) = ring.seg.bounds(i);
            let mid = (a0 + a1) / 2.0;
            let (from, to) = (mid - width / 2.0, mid + width / 2.0);
            if from - pad < a0 || to + pad > a1 {
                return None;
            }
            if taken
                .iter()
                .any(|&(t0, t1)| from - pad < t1 && to + pad > t0)
            {
                return None;
            }
            let flipped = mid > 0.25 && mid < 0.75;
            let glyphs = glyphs(&text, &edges, (from, to), flipped, per_turn, font.height);
            Some(Number {
                segment: i,
                n,
                from,
                to,
                glyphs,
            })
        })
        .collect()
}

/// `text` (its characters' left edges and width in `edges`) set round the
/// ring from turn `from` to `to`, `per_turn` points to a turn; `flipped`
/// runs it the other way, to read upright at the bottom. Spaces are left
/// out.
fn glyphs(
    text: &str,
    edges: &[f32],
    (from, to): (f32, f32),
    flipped: bool,
    per_turn: f32,
    height: f32,
) -> Vec<Glyph> {
    text.chars()
        .zip(edges.windows(2))
        .filter(|(ch, _)| !ch.is_whitespace())
        .map(|(ch, e)| {
            let along = (e[0] + e[1]) / 2.0 / per_turn;
            let turn = if flipped { to - along } else { from + along };
            Glyph {
                ch,
                turn,
                angle: TAU * turn + if flipped { PI } else { 0.0 },
                size: Vec2::new(e[1] - e[0], height),
            }
        })
        .collect()
}

/// The levels' numbers at their largest, of the wide ring's width: they're
/// read at arm's length, running.
const LEVEL_FONT: f32 = 0.45;

/// The sizes the numbers of the whole test's ring (`w_test` thick) are tried
/// at, largest first, down to that of a ring `w` thick; none on one too
/// small to write on.
pub fn level_sizes(w: f32, w_test: f32) -> Vec<f32> {
    font_size(w).map_or_else(Vec::new, |least| {
        let most = (w_test * LEVEL_FONT).max(least);
        STEPS.iter().map(|k| most + (least - most) * k).collect()
    })
}

/// The whole test's ring's numbers: along its inner edge, at radius `r`,
/// `height` of its width, at `size`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LevelNumbers {
    pub r: f32,
    pub height: f32,
    pub size: Option<f32>,
    pub numbers: Vec<Number>,
}

/// The numbers ([`numbers`]) of the whole test's ring `seg`, `room` inside
/// it, in the largest of `fonts` (largest first) in which as many fit their
/// segments as in the smallest. The labels' ticks are under them.
pub fn level_numbers(seg: Segments, room: f32, fonts: &[Measure<'_>]) -> LevelNumbers {
    let lay = |font: &Measure<'_>| {
        let ring = Ring {
            r: room + font.height / 2.0,
            w: font.height,
            seg,
        };
        LevelNumbers {
            r: ring.r,
            height: ring.w,
            size: font.size,
            numbers: numbers(ring, font, &[]),
        }
    };
    let Some(least) = fonts.last().map(lay) else {
        return LevelNumbers::default();
    };
    fonts
        .iter()
        .map(lay)
        .find(|l| l.numbers.len() == least.numbers.len())
        .unwrap_or(least)
}

/// The word one of the runner's own bests' `text` starts with: "PB".
fn own_word(text: &str) -> &str {
    text.split(' ').next().unwrap_or(text)
}

/// One of the runner's own bests' `text` ("PB 9.4") as it fits in `room`
/// points along a spoke: whole, or its word alone (its tick says where), or
/// nothing; never cut to "PB 9", which would be another score.
fn fit_own(text: &str, room: f32, edges: &dyn Fn(&str) -> Vec<f32>) -> String {
    let width = |t: &str| edges(t).last().copied().unwrap_or(0.0);
    [text, own_word(text)]
        .into_iter()
        .find(|t| width(t) <= room)
        .map_or_else(String::new, str::to_string)
}

/// `text` (roles with ", " between them) as it fits in `room` points
/// along a spoke: as many of its roles, from the first, as fit whole; when
/// not even the first does, that one cut as [`fit`] cuts.
fn fit_roles(text: &str, room: f32, edges: &dyn Fn(&str) -> Vec<f32>) -> String {
    let whole = whole_roles(text, room, edges);
    if whole.is_empty() {
        fit(text.split(", ").next().unwrap_or(text), room, edges)
    } else {
        whole
    }
}

/// `text` (roles with ", " between them) as it fits in `room` points: as
/// many of its roles, from the first, as fit whole; empty when not even
/// the first does.
fn whole_roles(text: &str, room: f32, edges: &dyn Fn(&str) -> Vec<f32>) -> String {
    let width = |t: &str| edges(t).last().copied().unwrap_or(0.0);
    let mut ends: Vec<usize> = text.match_indices(", ").map(|(i, _)| i).collect();
    ends.push(text.len());
    ends.iter()
        .rev()
        .find(|&&end| width(&text[..end]) <= room)
        .map_or_else(String::new, |&end| text[..end].to_string())
}

/// The gaps of `seg` (by number, [`Segments`]) that written text in
/// `placed` is over, in order: not the gap at a label's own mark, nor the
/// one at twelve o'clock.
pub fn closed_gaps(seg: Segments, placed: &[Placed]) -> Vec<u32> {
    (1..seg.n)
        .filter(|&k| {
            let at = seg.edge(k);
            let (g0, g1) = (at - seg.gap / 2.0, at + seg.gap / 2.0);
            placed
                .iter()
                .any(|p| !p.text.is_empty() && (p.at - at).abs() > 1e-6 && g0 < p.to && g1 > p.from)
        })
        .collect()
}

/// The labels on the Test page's rings: along the outer one (the level
/// being run, `level`), and inside the innermost (the whole test, as many
/// levels as its segments) as spokes: the police roles' standards when
/// the setting is on, and the runner's own bests ([`own_marks`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Labels {
    pub outer: Vec<Placed>,
    pub inner: Vec<Spoke>,
    /// The fonts they were laid out in, the outer ring's and the spokes'.
    pub size: Option<f32>,
    pub spoke_size: Option<f32>,
}

/// The smallest the labels are written, of [`font_size`] (the outer ring's)
/// and of [`spoke_font_size`], where they'd be cut shorter at that.
pub const LEAST: f32 = 0.7 / FONT_OF_W;
pub const SPOKE_LEAST: f32 = 0.8;
/// The sizes they're tried at, from the largest (0) to the smallest (1).
const STEPS: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// The labels in the largest font (of [`STEPS`]) that cuts none of them
/// shorter than the smallest does, the outer ring's (`w` thick) and the
/// spokes' (`room` inside the innermost) each on their own: `lay` lays them
/// out in the two sizes given. A few are large; the ten police roles, or
/// the spokes beside Start, as small as it takes.
pub fn largest(w: f32, room: f32, lay: impl Fn(Option<f32>, Option<f32>) -> Labels) -> Labels {
    let at = |k: f32| {
        let of = |size: Option<f32>, least: f32| size.map(|s| s * (1.0 - k * (1.0 - least)));
        lay(
            of(font_size(w), LEAST),
            of(spoke_font_size(room), SPOKE_LEAST),
        )
    };
    let mut out = at(STEPS[STEPS.len() - 1]);
    let (mut outer, mut inner) = (false, false);
    for k in &STEPS[..STEPS.len() - 1] {
        let l = at(*k);
        if !outer
            && l.outer
                .iter()
                .map(|p| &p.text)
                .eq(out.outer.iter().map(|p| &p.text))
        {
            (out.outer, out.size, outer) = (l.outer, l.size, true);
        }
        if !inner
            && l.inner
                .iter()
                .map(|s| &s.text)
                .eq(out.inner.iter().map(|s| &s.text))
        {
            (out.inner, out.spoke_size, inner) = (l.inner, l.spoke_size, true);
        }
        if outer && inner {
            break;
        }
    }
    out
}

/// The middle of the rings, where the innermost ring's labels go: the
/// ring's inner radius, the spokes' font, and what is written there
/// already, around the centre.
pub struct Middle<'a> {
    pub room: f32,
    pub font: &'a Measure<'a>,
    pub avoid: &'a [Rect],
}

/// Lays out [`Labels`] for the test `s` shows (its course and speeds, any,
/// the level being run, the targets it has achieved), on the rings
/// `outer` and `inner`, and in `middle`: the targets `labels` (none:
/// nothing of them), and the runner's own `bests` (green once the test
/// reaches them, as a target is).
pub fn place(
    labels: &[Label],
    s: &Snapshot,
    bests: Bests,
    outer: Ring,
    inner: Ring,
    font: &Measure<'_>,
    middle: &Middle<'_>,
) -> Labels {
    let shuttles = tables::shuttles(tables::course_for(s.m, s.p), s.p);
    let done = |marks: Vec<Mark>| -> Vec<Mark> {
        marks
            .into_iter()
            .map(|m| Mark {
                done: achieved(s, m.standard),
                ..m
            })
            .collect()
    };
    let (outer_marks, mut inner_marks) = (
        // (A step back's shuttles reach no target.)
        if s.back_from.is_some() {
            Vec::new()
        } else {
            outer_marks(s.level, outer.seg, labels)
        },
        inner_marks_of(&shuttles, inner.seg, labels),
    );
    inner_marks.extend(own_marks(&shuttles, inner.seg, bests));
    // (Their lines over none of the gaps between levels.)
    for m in &mut inner_marks {
        m.at = inner.seg.line_at(m.at, TICK / (inner.r * TAU));
    }
    if outer_marks.is_empty() && inner_marks.is_empty() {
        return Labels::default();
    }
    Labels {
        outer: layout(outer, &done(outer_marks), font),
        inner: spokes(middle.room, &done(inner_marks), middle.font, middle.avoid),
        size: font.size,
        spoke_size: middle.font.size,
    }
}

/// The relative luminance of `c` (WCAG's).
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// The labels' dark and light ink.
pub const DARK: Color32 = Color32::from_rgb(0x14, 0x16, 0x1a);
pub const LIGHT: Color32 = Color32::WHITE;

/// An ink for what's written on a ring: a dark one for light grounds and a
/// light one for dark or saturated grounds, whichever reads better where
/// it's written ([`Ink::on`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    pub dark: Color32,
    pub light: Color32,
}

/// The labels' ink, and the numbers'.
pub const PLAIN_INK: Ink = Ink {
    dark: DARK,
    light: LIGHT,
};
/// An achieved standard's: as dark and as pale as a green can be and still
/// look green, so that one of them reads at 3:1 or more on anything a ring
/// is painted with.
pub const GREEN_INK: Ink = Ink {
    dark: Color32::from_rgb(0x00, 0x40, 0x1a),
    light: Color32::from_rgb(0xb0, 0xff, 0xc0),
};

/// The runner's own bests': a deep purple and a pale one, whichever reads on
/// what's under it, so it reads on the whole test's ring's own violet too.
pub const PURPLE_INK: Ink = Ink {
    dark: Color32::from_rgb(0x3b, 0x0f, 0x7a),
    light: Color32::from_rgb(0xc9, 0xa4, 0xff),
};
/// Their text on the page: a purple that reads on the light
/// theme's ground and one that reads on the dark's.
pub const PURPLE_TEXT: Ink = Ink {
    dark: Color32::from_rgb(0x6b, 0x2f, 0xc4),
    light: Color32::from_rgb(0xc3, 0x9b, 0xff),
};

/// The targets' text inside the whole test's ring, on the page: an orange
/// for each theme, as the bests have a purple.
pub const TARGET_TEXT: Ink = Ink {
    dark: Color32::from_rgb(0xae, 0x4b, 0x00),
    light: Color32::from_rgb(0xff, 0xa5, 0x52),
};

impl Ink {
    /// Its dark or light, for a glyph over all of `under` (one straddling
    /// the end of a fill, say): whichever reads better on the one it reads
    /// worst on.
    pub fn on(self, under: &[Color32]) -> Color32 {
        let worst = |ink: Color32| {
            under
                .iter()
                .map(|&c| contrast(ink, c))
                .fold(f32::INFINITY, f32::min)
        };
        if worst(self.dark) >= worst(self.light) {
            self.dark
        } else {
            self.light
        }
    }

    /// The ink for a label: green when its standard is achieved.
    pub fn of(done: bool) -> Ink {
        if done { GREEN_INK } else { PLAIN_INK }
    }
}

/// The colour of a tick across the whole test's ring: `mid`, a mid tone
/// that shows on the track in both themes and that the numbers read on, dark
/// or light, wherever it shows on what's under it (the track, and so nearly
/// always: what's run past it is green), else whichever of `strong` does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineInk {
    pub mid: Color32,
    pub strong: Ink,
}

/// A target's: orange, as its text is ([`TARGET_TEXT`]).
pub const TARGET_LINE: LineInk = LineInk {
    mid: Color32::from_rgb(0xc8, 0x5a, 0x00),
    strong: Ink {
        dark: Color32::from_rgb(0x4d, 0x20, 0x00),
        light: Color32::from_rgb(0xff, 0xd9, 0xb0),
    },
};
/// One of the runner's own bests': purple, as its text is ([`PURPLE_TEXT`]).
pub const PURPLE_LINE: LineInk = LineInk {
    mid: Color32::from_rgb(0x92, 0x5c, 0xec),
    strong: PURPLE_INK,
};

impl LineInk {
    pub fn on(self, ground: Color32) -> Color32 {
        if contrast(self.mid, ground) >= 3.0 {
            self.mid
        } else {
            self.strong.on(&[ground])
        }
    }
}

/// The contrast between two colours (WCAG's ratio, 1 to 21).
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The left edges of `text`'s characters as `font` lays it out, then its
/// width (see [`Measure`]).
pub fn edges(fonts: &mut egui::epaint::text::FontsView<'_>, text: &str, font: FontId) -> Vec<f32> {
    let galley = fonts.layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER);
    let mut out: Vec<f32> = Vec::new();
    for row in &galley.rows {
        for g in &row.glyphs {
            out.push(row.pos.x + g.pos.x);
        }
    }
    out.push(galley.size().x);
    out
}

/// Paints `placed` on a ring of radius `r`, `w` thick, around `c`: each
/// mark's tick, then each glyph, in the ink ([`Ink::of`]: green for an
/// achieved standard) that reads on `under`'s colour at its place (a
/// turn): for a glyph, at its middle and both its sides ([`Ink::on`]).
pub fn paint(
    painter: &egui::Painter,
    c: Pos2,
    (r, w): (f32, f32),
    placed: &[Placed],
    size: Option<f32>,
    under: &dyn Fn(f32) -> Color32,
) {
    for p in placed {
        let d = dir(p.line);
        // (In the ink that also reads on the gap beside it, or it would
        // look like a wider gap.)
        let ink = Ink::of(p.done).on(&[under(p.line), under(p.at)]);
        painter.line_segment(
            [c + (r - w / 2.0) * d, c + (r + w / 2.0) * d],
            egui::Stroke::new(TICK, ink),
        );
    }
    for p in placed {
        paint_glyphs(
            painter,
            c,
            r,
            p.glyphs.iter(),
            size,
            under,
            Ink::of(p.done),
            1.0,
        );
    }
}

/// Paints `glyphs` on a ring of radius `r` around `c`, at `size` (nothing
/// with none): each in `ink`'s dark or light, whichever reads on `under`'s
/// colour at its middle and both its sides ([`Ink::on`]), `strength` of it
/// (1 for the labels; the numbers are fainter).
#[allow(clippy::too_many_arguments)]
pub fn paint_glyphs<'a>(
    painter: &egui::Painter,
    c: Pos2,
    r: f32,
    glyphs: impl Iterator<Item = &'a Glyph>,
    size: Option<f32>,
    under: &dyn Fn(f32) -> Color32,
    ink: Ink,
    strength: f32,
) {
    let Some(size) = size else {
        return;
    };
    let font = FontId::proportional(size);
    for g in glyphs {
        let half = g.size.x / 2.0 / (r * TAU);
        let ink = ink
            .on(&[under(g.turn - half), under(g.turn), under(g.turn + half)])
            .gamma_multiply(strength);
        let galley = painter.layout_no_wrap(g.ch.to_string(), font.clone(), ink);
        let rot = egui::emath::Rot2::from_angle(g.angle);
        let pos = g.centre(c, r) - rot * (galley.size() / 2.0);
        painter.add(egui::epaint::TextShape::new(pos, galley, ink).with_angle(g.angle));
    }
}

/// Paints `spokes` around `c`: each mark's tick across the innermost ring
/// (radius `r`, `w` thick, in the orange that shows on `under`'s colour
/// there: [`TARGET_LINE`]), then a line from the tick to its text and the
/// text along its radius in `target`, at `size`. The runner's own bests'
/// are purple, their ticks as wide ([`PB_TICK`], [`PURPLE_LINE`]), their
/// text and line `purple`. One reached is all in `green`.
#[allow(clippy::too_many_arguments)]
pub fn paint_spokes(
    painter: &egui::Painter,
    c: Pos2,
    (r, w): (f32, f32),
    spokes: &[Spoke],
    size: Option<f32>,
    under: &dyn Fn(f32) -> Color32,
    (target, purple, green): (Color32, Color32, Color32),
) {
    // (Where one of the runner's bests is on a standard's line, the line is
    // its purple alone: the standard's under it would darken its edges.)
    let shared = |s: &Spoke| {
        !s.own
            && spokes
                .iter()
                .any(|o| o.own && (o.at - s.at).abs() * TAU * r < TICK)
    };
    for s in spokes.iter().filter(|s| !shared(s)) {
        let d = dir(s.at);
        painter.line_segment(
            [c + (r - w / 2.0) * d, c + (r + w / 2.0) * d],
            egui::Stroke::new(
                if s.own { PB_TICK } else { TICK },
                if s.done {
                    green
                } else if s.own {
                    PURPLE_LINE.on(under(s.at))
                } else {
                    TARGET_LINE.on(under(s.at))
                },
            ),
        );
    }
    let Some(size) = size else {
        return;
    };
    let font = FontId::proportional(size);
    for s in spokes.iter().filter(|s| !s.text.is_empty()) {
        let ink = if s.done {
            green
        } else if s.own {
            purple
        } else {
            target
        };
        painter.line_segment(
            [
                c + (r - w / 2.0) * dir(s.at),
                c + (s.outer + size * 0.15) * dir(s.turn),
            ],
            egui::Stroke::new(1.0_f32, ink),
        );
        let galley = painter.layout_no_wrap(s.text.clone(), font.clone(), ink);
        let rot = egui::emath::Rot2::from_angle(s.angle());
        let pos = s.middle(c) - rot * (galley.size() / 2.0);
        painter.add(egui::epaint::TextShape::new(pos, galley, ink).with_angle(s.angle()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The police roles' standards, as the rings have them.
    /// The personal best's mark alone ([`own_marks`]).
    fn pb_mark(shuttles: &[u32], seg: Segments, pb: Point) -> Option<Mark> {
        let bests = Bests {
            pb: Some(pb),
            ..Bests::default()
        };
        own_marks(shuttles, seg, bests).pop()
    }

    fn police() -> Vec<Label> {
        crate::targets::labels(true, &[])
    }
    use crate::tables::Prog;
    use crate::ui::test::geometry;

    /// The app's fonts, measuring at `size` (as `rings` does).
    fn with_font<R>(size: Option<f32>, f: impl FnOnce(&Measure<'_>) -> R) -> R {
        let ctx = egui::Context::default();
        crate::ui::apply_theme(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let px = size.unwrap_or(FONT_MIN);
        let font = FontId::proportional(px);
        let height = ctx.fonts_mut(|f| f.row_height(&font));
        let measure = |t: &str| ctx.fonts_mut(|f| edges(f, t, font.clone()));
        f(&Measure {
            size,
            height,
            edges: &measure,
        })
    }

    /// The Test page's rings `d` across: the outer one at `shuttles`, the
    /// innermost at `levels`.
    fn rings(d: f32, shuttles: u32, levels: u32) -> (Ring, Ring) {
        let g = geometry(d);
        (
            Ring {
                r: g.r_level,
                w: g.w,
                seg: Segments::new(shuttles, g.r_level, 2.0),
            },
            Ring {
                r: g.r_test,
                w: g.w,
                seg: Segments::new(levels, g.r_test, 2.0),
            },
        )
    }

    /// The middle of those rings: the spokes' font for it (the smallest, as
    /// the ten police roles' are written), nothing written there but
    /// `avoid`.
    fn with_middle<R>(d: f32, avoid: &[Rect], f: impl FnOnce(&Middle<'_>) -> R) -> R {
        let room = geometry(d).room;
        with_font(spoke_font_size(room).map(|s| s * SPOKE_LEAST), |font| {
            f(&Middle { room, font, avoid })
        })
    }

    /// Whether two boxes (their corners in order) are over one another:
    /// no side of either has the other wholly beyond it.
    fn over(a: &[Pos2; 4], b: &[Pos2; 4]) -> bool {
        let apart = |p: &[Pos2; 4], q: &[Pos2; 4]| {
            (0..4).any(|i| {
                let side = p[(i + 1) % 4] - p[i];
                let out = Vec2::new(side.y, -side.x);
                let inside = out.dot(p[(i + 2) % 4] - p[i]);
                q.iter()
                    .all(|&c| out.dot(c - p[i]) * inside.signum() < -1e-3)
            })
        };
        !apart(a, b) && !apart(b, a)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// A mark at twelve o'clock with no text, to build on.
    fn mark() -> Mark {
        Mark {
            at: 0.0,
            on_gap: false,
            text: String::new(),
            standard: Point::default(),
            done: false,
            own: false,
        }
    }

    /// What the Test page shows of a test with speeds `p` in `phase`, at
    /// `level.shuttle` (its score, when done).
    fn shown(p: Prog, phase: Phase, level: u32, shuttle: u32) -> Snapshot {
        use crate::run::{Finished, Run};
        use crate::store::{TestSettings, WatchState};
        let settings = TestSettings {
            m: tables::course_for(20, p),
            p,
            ..TestSettings::default()
        };
        let ready = Run::new().snapshot(0.0, &WatchState::default(), &settings);
        let score = Score { level, shuttle };
        Snapshot {
            phase,
            level,
            shuttle,
            result: (phase == Phase::Done).then_some(Finished {
                late: None,
                tm: 0,
                m: ready.m,
                p,
                score,
                dist: 0,
                dur: 0.0,
                f: None,
                on_phone: true,
                completed: false,
                unheard: false,
            }),
            ..ready
        }
    }

    /// Alternating levels on the whole test's ring: a segment each time a
    /// level is run, numbered with it, a step back's as much shorter as it
    /// is, round the whole ring; and the marks in the new levels' segments,
    /// a level's 0 at the end of the one before, ahead of the step back.
    #[test]
    fn alternating_levels_have_a_segment_a_step_back() {
        let p = tables::Prog::STANDARD;
        for (back, pct) in [(2, 50), (1, 100), (20, 1), (3, 75), (2, 200)] {
            let alt = Alt::new(back, pct).unwrap();
            let p = p.with_alt(Some(alt));
            let stages = tables::stages(20, p);
            for levels in 1..=21 {
                for past in [false, true] {
                    let seg = Segments::alternating(levels, past, alt, 100.0, 2.0);
                    let case = format!("{back} back {pct}%, {levels} levels, past {past}");
                    assert_eq!(seg.levels(), levels, "{case}");
                    assert_eq!((seg.edge(0), seg.edge(seg.n)), (0.0, 1.0), "{case}");
                    let first = seg.edge(1);
                    for i in 0..seg.n {
                        let (a0, a1) = seg.bounds(i);
                        assert!(a0 < a1, "{case}: segment {i}");
                        assert_eq!(seg.at((a0 + a1) / 2.0, &[]), Some(i), "{case}");
                        // (Past level 21 there is none, nor on the ring.)
                        let Some(stage) = stages.get(i as usize) else {
                            assert!(past && levels == 21, "{case}");
                            continue;
                        };
                        assert_eq!(seg.number(i), stage.level, "{case}: segment {i}");
                        let share = (seg.edge(i + 1) - seg.edge(i)) / first;
                        let want = match stage.back_from {
                            Some(_) => (f32::from(pct) / 100.0).max(BACK_LEAST),
                            None => 1.0,
                        };
                        assert!((share - want).abs() < 1e-3, "{case}: segment {i}: {share}");
                    }
                }
            }
        }
        // 1, 2, 1, 3, 1, 4, 2, 5: level 4's is the sixth, 5's the eighth.
        let seg = Segments::alternating(5, false, Alt::new(2, 50).unwrap(), 100.0, 2.0);
        let shuttles = tables::shuttles(20, p);
        let at =
            |level, shuttle| pb_mark(&shuttles, seg, Score { level, shuttle }.into()).map(|m| m.at);
        assert_eq!(at(5, 0), Some(seg.bounds(5).1), "before the step back");
        assert_eq!(at(1, 0), Some(seg.bounds(0).0));
        let (a0, a1) = seg.bounds(7);
        let half = shuttles[4] / 2;
        let into = half as f32 / shuttles[4] as f32;
        assert_eq!(at(5, half), Some(a0 + (a1 - a0) * into));
        assert_eq!(at(6, 0), Some(a1), "as level 5 ends");
        assert_eq!(at(6, 1), None, "not on the ring yet");
        // In a step back: 3 of the 4 shuttles of the one after level 4 (to
        // level 2), and not on the ring after the last level it shows
        // unless that's being run.
        let back = |seg, level, back| {
            let score = Score { level, shuttle: 0 };
            pb_mark(&shuttles, seg, Point { score, back })
        };
        let m = back(seg, 5, 3).unwrap();
        let (b0, b1) = seg.bounds(6);
        assert_eq!((m.at, m.text.as_str()), (b0 + (b1 - b0) * 0.75, "PB 4.9+3"));
        assert_eq!(back(seg, 6, 2), None);
        let past = Segments::alternating(5, true, Alt::new(2, 50).unwrap(), 100.0, 2.0);
        assert!(back(past, 6, 2).unwrap().at > past.bounds(7).1);
        // The police roles' of level 5, all of those on it, in its segment.
        let marks = inner_marks(seg);
        assert!(!marks.is_empty());
        for m in &marks {
            assert!(m.at > a0 && m.at <= a1, "{m:?}");
        }
    }

    #[test]
    fn the_standards_go_where_they_are_reached() {
        // The whole test's ring at 10 levels: the ten standards, each in
        // its level's segment where its shuttles fill it to.
        let seg = Segments::new(10, 120.0, 2.0);
        let marks = inner_marks(seg);
        let want = [
            (5, 4, 9),
            (5, 7, 9),
            (5, 8, 9),
            (6, 3, 9),
            (6, 4, 9),
            (6, 8, 9),
            (7, 2, 10),
            (7, 6, 10),
            (9, 4, 10),
            (10, 5, 11),
        ];
        assert_eq!(marks.len(), 10);
        for (m, (l, s, of)) in marks.iter().zip(want) {
            let (a0, a1) = seg.bounds(l - 1);
            let at = a0 + (a1 - a0) * s as f32 / of as f32;
            assert!(close(m.at, at), "{}: {} not {at}", m.text, m.at);
            assert!(m.at > a0 && m.at < a1 && !m.on_gap);
        }
        assert_eq!(marks[0].text, "Officer, Marine unit, CBRN, Method of entry");
        assert_eq!(marks[1].text, "Dog handler, Mounted");
        assert_eq!(marks[9].text, "DI AFO");
        // Fewer levels shown than a standard needs: none for it.
        let eight = inner_marks(Segments::new(8, 120.0, 2.0));
        assert_eq!(eight.len(), 8);
        assert_eq!(eight.last().unwrap().text, "AFO");
        assert!(inner_marks(Segments::new(5, 120.0, 2.0)).len() == 3);
        assert!(inner_marks(Segments::new(4, 120.0, 2.0)).is_empty());
        // The level's ring at level 5 (9 shuttles): 5.4 at the gap after
        // the 4th, 5.7 and 5.8 at those after the 7th and 8th.
        let seg = Segments::new(9, 150.0, 2.0);
        let marks = outer_marks(5, seg, &police());
        let at: Vec<f32> = marks.iter().map(|m| m.at).collect();
        assert_eq!(at, [4.0 / 9.0, 7.0 / 9.0, 8.0 / 9.0]);
        assert!(marks.iter().all(|m| m.on_gap));
        // The gap after the 4th: between segment 3 and segment 4.
        assert!(close(seg.bounds(3).1 + seg.gap / 2.0, at[0]));
        assert!(close(seg.bounds(4).0 - seg.gap / 2.0, at[0]));
        // Levels with none.
        assert!(outer_marks(1, Segments::new(7, 150.0, 2.0), &police()).is_empty());
        assert!(outer_marks(8, Segments::new(10, 150.0, 2.0), &police()).is_empty());
        // A standard on a level's last shuttle (none is) would be at twelve
        // o'clock's end, never past it.
        let m = outer_marks(5, Segments::new(4, 150.0, 2.0), &police());
        assert!(m.iter().all(|m| m.at <= 1.0), "{m:?}");
    }

    /// A mark's line is over no gap: just past the one it's at, before the
    /// one at the ring's end, and where the mark is anywhere else.
    #[test]
    fn a_marks_line_is_past_the_gap_it_is_at() {
        let alt = Alt::new(2, 50).unwrap();
        for seg in [
            Segments::new(10, 115.0, 2.0),
            Segments::new(21, 115.0, 2.0),
            Segments::alternating(10, true, alt, 115.0, 2.0),
        ] {
            let tick = TICK / (115.0 * TAU);
            let past = |k: u32| seg.edge(k) + (seg.gap + tick) / 2.0;
            for k in 0..seg.n {
                // The level's end, the gap's middle, the next one's start.
                let (half, at) = (seg.gap / 2.0, seg.edge(k));
                for at in [at - half, at, at + half] {
                    assert!(close(seg.line_at(at, tick), past(k)), "{at} by {k}");
                }
                let (a0, a1) = seg.bounds(k);
                let middle = (a0 + a1) / 2.0;
                assert_eq!(seg.line_at(middle, tick), middle);
                // Almost at its end, or hardly begun: on its own side.
                let (near, just) = (a1 - tick / 4.0, a0 + tick / 4.0);
                assert!(close(seg.line_at(near, tick), a1 - tick / 2.0));
                assert!(close(seg.line_at(just, tick), a0 + tick / 2.0));
            }
            let end = seg.bounds(seg.n - 1).1;
            for at in [end, 1.0] {
                assert!(close(seg.line_at(at, tick), end - tick / 2.0));
            }
        }
    }

    #[test]
    fn a_label_is_cut_by_the_next_one() {
        with_font(font_size(15.0), |font| {
            let (outer, _) = rings(340.0, 9, 10);
            let placed = layout(outer, &outer_marks(5, outer.seg, &police()), font);
            // 5.4's runs to 5.7's, a third of a turn: whole.
            assert_eq!(
                placed[0].text,
                "Officer, Marine unit, CBRN, Method of entry"
            );
            // 5.7's is cut by 5.8's, a shuttle on: its first letters, with
            // nothing put after them.
            let cut = &placed[1].text;
            assert!(cut.len() < "Dog handler, Mounted".len(), "{cut:?}");
            assert!("Dog handler, Mounted".starts_with(cut.as_str()));
            assert!(cut.chars().count() > 5, "{cut:?}");
            assert_eq!(placed[2].text, "Cyclist");
            // Each written text ends before the next mark, with room.
            for pair in placed.windows(2) {
                assert!(pair[0].to < pair[1].at, "{pair:?}");
            }
            assert!(placed.last().unwrap().to < 1.0);
            // Its tick is past the gap at its mark, on the next segment,
            // and the text past that.
            let (_, a1) = outer.seg.bounds(3);
            let (b0, _) = outer.seg.bounds(4);
            let half = TICK / 2.0 / (outer.r * TAU);
            assert!(placed[0].at > a1 && placed[0].at < b0);
            assert!(close(placed[0].line - half, b0));
            assert!(placed[0].from > placed[0].line + half);
        });
        // A cut never ends with a comma or a space, and has nothing after it.
        let edges = |t: &str| (0..=t.chars().count()).map(|i| i as f32 * 5.0).collect();
        assert_eq!(
            fit("Dog handler, Mounted", 100.0, &edges),
            "Dog handler, Mounted"
        );
        assert_eq!(fit("Dog handler, Mounted", 65.0, &edges), "Dog handler");
        assert_eq!(fit("Dog handler, Mounted", 60.0, &edges), "Dog handler");
        assert_eq!(fit("Dog handler, Mounted", 55.0, &edges), "Dog handler");
        assert_eq!(fit("Dog handler, Mounted", 54.0, &edges), "Dog handle");
        assert_eq!(fit("Dog handler, Mounted", 5.0, &edges), "D");
        assert_eq!(fit("Dog handler, Mounted", 4.0, &edges), "");
    }

    #[test]
    fn labels_on_the_lower_half_are_turned_over() {
        let edges = |t: &str| (0..=t.chars().count()).map(|i| i as f32 * 6.0).collect();
        let font = Measure {
            size: Some(10.0),
            height: 12.0,
            edges: &edges,
        };
        let ring = Ring {
            r: 150.0,
            w: 15.0,
            seg: Segments::new(1, 150.0, 2.0),
        };
        let mark = |at: f32| Mark {
            at,
            text: "ABC".into(),
            ..mark()
        };
        // Near the top: clockwise, tops out; the first letter at the mark.
        let top = &layout(ring, &[mark(0.9)], &font)[0];
        assert!(!top.flipped);
        let turns: Vec<f32> = top.glyphs.iter().map(|g| g.turn).collect();
        assert!(turns.windows(2).all(|w| w[0] < w[1]), "{turns:?}");
        assert!(top.glyphs.iter().all(|g| close(g.angle, TAU * g.turn)));
        // On the lower half: the same span, the first letter at its far
        // end, turned over.
        let low = &layout(ring, &[mark(0.45)], &font)[0];
        assert!(low.flipped);
        let turns: Vec<f32> = low.glyphs.iter().map(|g| g.turn).collect();
        assert!(turns.windows(2).all(|w| w[0] > w[1]), "{turns:?}");
        assert!(low.glyphs.iter().all(|g| close(g.angle, TAU * g.turn + PI)));
        let width = (low.to - low.from) * ring.r * TAU;
        assert!((width - 18.0).abs() < 1e-2, "{width}");
        // At the bottom, turned over is upright and reads left to right.
        let bottom = &layout(ring, &[mark(0.49)], &font)[0];
        let c = Pos2::ZERO;
        let x: Vec<f32> = bottom
            .glyphs
            .iter()
            .map(|g| g.centre(c, ring.r).x)
            .collect();
        assert!(x.windows(2).all(|w| w[0] < w[1]), "{x:?}");
        assert!(
            bottom
                .glyphs
                .iter()
                .all(|g| (g.angle.rem_euclid(TAU)).min(TAU - g.angle.rem_euclid(TAU)) < 0.1)
        );
        // By its middle: from 0.24, a label that reaches past 0.25 by more
        // than it's before it turns over; one ending before 0.75 too.
        assert!(!layout(ring, &[mark(0.2)], &font)[0].flipped);
        assert!(layout(ring, &[mark(0.7)], &font)[0].flipped);
        assert!(!layout(ring, &[mark(0.76)], &font)[0].flipped);
    }

    #[test]
    fn the_gaps_close_under_the_text_only() {
        with_font(font_size(15.0).map(|s| s * LEAST), |font| {
            let (outer, _) = rings(340.0, 9, 10);
            {
                let ring = outer;
                let marks = outer_marks(5, ring.seg, &police());
                let placed = layout(ring, &marks, font);
                let closed = closed_gaps(ring.seg, &placed);
                assert!(!closed.is_empty());
                for k in 1..=ring.seg.n {
                    let at = k as f32 / ring.seg.n as f32;
                    let under = placed.iter().any(|p| {
                        !p.text.is_empty()
                            && at + ring.seg.gap / 2.0 > p.from
                            && at - ring.seg.gap / 2.0 < p.to
                    });
                    let mark = placed.iter().any(|p| close(p.at, at));
                    assert_eq!(closed.contains(&k), under && !mark, "gap {k}");
                }
                // Never the gap at a mark.
                assert!(placed.iter().all(|p| {
                    !closed
                        .iter()
                        .any(|&k| close(k as f32 / ring.seg.n as f32, p.at))
                }));
            }
            // The level's ring at level 5: 5.4's text is over the gap
            // after shuttle 5 (it ends before the 6th's), never the one at
            // its mark, after the 4th; 5.7's and 5.8's are over none.
            let placed = layout(outer, &outer_marks(5, outer.seg, &police()), font);
            assert!(placed[0].from < 5.0 / 9.0 && placed[0].to > 5.0 / 9.0);
            assert!(placed[0].to < 6.0 / 9.0);
            assert_eq!(closed_gaps(outer.seg, &placed), [5]);
        });
        // The segments meet at a closed gap, each reaching half of it.
        let seg = Segments::new(4, 100.0, 2.0);
        assert_eq!(seg.ends(1, &[]), seg.bounds(1));
        let (e0, e1) = seg.ends(1, &[1, 2]);
        assert!(close(e0, 0.25) && close(e1, 0.5));
        assert!(close(seg.ends(2, &[2]).0, 0.5));
        assert_eq!(seg.at(0.25, &[]), None);
        assert_eq!(seg.at(0.25, &[1]), Some(0));
        assert_eq!(seg.at(0.3, &[]), Some(1));
        // A fill reaches across a closed gap once its segment is run.
        assert!(close(seg.filled(1, (2, 0.0, true), &[2]), 0.5));
        assert!(close(seg.filled(2, (2, 0.0, true), &[2]), 0.5), "none yet");
        let (a0, a1) = seg.bounds(2);
        assert!(close(seg.filled(2, (2, 0.5, true), &[2]), (a0 + a1) / 2.0));
    }

    #[test]
    fn the_personal_best_goes_where_it_is_reached() {
        // 9.4 of the standard test on 20 m (level 9 has 11 shuttles), on a
        // ring of 10 levels: in level 9's segment, 4/11 of the way.
        let shuttles = tables::shuttles(20, Prog::STANDARD);
        let seg = Segments::new(10, 120.0, 2.0);
        let pb = Point::from(Score {
            level: 9,
            shuttle: 4,
        });
        let m = pb_mark(&shuttles, seg, pb).unwrap();
        let (a0, a1) = seg.bounds(8);
        assert!(close(m.at, a0 + (a1 - a0) * 4.0 / 11.0), "{}", m.at);
        assert_eq!((m.text.as_str(), m.standard, m.own), ("PB 9.4", pb, true));
        // Past the levels the ring shows: none, until it grows to them.
        assert_eq!(pb_mark(&shuttles, Segments::new(8, 120.0, 2.0), pb), None);
        assert!(pb_mark(&shuttles, Segments::new(9, 120.0, 2.0), pb).is_some());
        // No score at all: none.
        assert_eq!(pb_mark(&shuttles, seg, Point::default()), None);
        // An edited score past its level's shuttles: at the level's end.
        let past = Point::from(Score {
            level: 2,
            shuttle: 20,
        });
        assert!(close(
            pb_mark(&shuttles, seg, past).unwrap().at,
            seg.bounds(1).1
        ));
    }

    #[test]
    fn todays_best_and_the_last_days_are_marked_beside_the_personal_best() {
        let shuttles = tables::shuttles(20, Prog::STANDARD);
        let seg = Segments::new(10, 120.0, 2.0);
        let at = |level, shuttle| Some(Point::from(Score { level, shuttle }));
        let texts = |pb, today, last| -> Vec<String> {
            let marks = own_marks(&shuttles, seg, Bests { pb, today, last });
            assert!(marks.iter().all(|m| m.own));
            marks.into_iter().map(|m| m.text).collect()
        };
        assert_eq!(
            texts(at(9, 4), at(8, 8), at(9, 1)),
            ["PB 9.4", "Today 8.8", "Last 9.1"]
        );
        // The same score twice: a label each.
        assert_eq!(
            texts(at(9, 4), at(9, 4), at(9, 1)),
            ["PB 9.4", "Today 9.4", "Last 9.1"]
        );
        // None yet today, and one past the levels the ring shows.
        assert_eq!(texts(at(9, 4), None, at(9, 1)), ["PB 9.4", "Last 9.1"]);
        assert_eq!(texts(at(11, 4), at(8, 8), None), ["Today 8.8"]);
        assert!(texts(None, None, None).is_empty());
    }

    /// The usual three, a few shuttles apart near the end of the ring, are
    /// each written whole with nothing in the middle, and clear of each
    /// other.
    #[test]
    fn three_bests_close_together_are_all_written_whole() {
        let g = crate::ui::test::geometry(340.0);
        with_font(spoke_font_size(g.room).map(|s| s * SPOKE_LEAST), |font| {
            let shuttles = tables::shuttles(20, Prog::STANDARD);
            let seg = Segments::new(10, g.r_test, 2.0);
            let at = |level, shuttle| Some(Point::from(Score { level, shuttle }));
            for (pb, today, last) in [
                (at(9, 4), at(8, 8), at(9, 1)),
                (at(9, 4), at(9, 2), at(9, 3)),
                (at(10, 11), at(10, 10), at(10, 9)),
                (at(6, 2), at(5, 9), at(6, 1)),
                (at(9, 1), at(9, 1), at(8, 9)),
                (at(9, 1), at(9, 1), at(9, 1)),
            ] {
                let marks = own_marks(&shuttles, seg, Bests { pb, today, last });
                let s = spokes(g.room, &marks, font, &[]);
                let mut want: Vec<&str> = marks.iter().map(|m| m.text.as_str()).collect();
                let mut got: Vec<&str> = s.iter().map(|s| s.text.as_str()).collect();
                want.sort_unstable();
                got.sort_unstable();
                assert_eq!(got, want);
                let c = Pos2::new(200.0, 200.0);
                for (i, a) in s.iter().enumerate() {
                    for b in &s[i + 1..] {
                        assert!(!over(&a.corners(c), &b.corners(c)), "{a:?} {b:?}");
                    }
                }
            }
        });
    }

    #[test]
    fn the_labels_are_as_large_as_leaves_them_all_as_they_were() {
        let g = crate::ui::test::geometry(340.0);
        let (most, least) = (spoke_font_size(g.room).unwrap(), SPOKE_LEAST);
        // Laid out as the page does, with an outer label that's cut above
        // `whole` points, and a spoke that is.
        let lay = |whole: f32| {
            largest(g.w, g.room, |size, spoke_size| Labels {
                inner: vec![Spoke {
                    at: 0.0,
                    turn: 0.0,
                    text: if spoke_size.unwrap() <= whole {
                        "Today 8.8"
                    } else {
                        "Today"
                    }
                    .into(),
                    inner: 0.0,
                    outer: 0.0,
                    height: 0.0,
                    flipped: false,
                    done: false,
                    own: true,
                }],
                outer: Vec::new(),
                size,
                spoke_size,
            })
        };
        // It fits at any size: the largest, as do the outer ring's (none).
        let l = lay(100.0);
        assert_eq!((l.spoke_size, l.size), (Some(most), font_size(g.w)));
        // Only at 0.9 of it or less, and only at the smallest.
        for (whole, k) in [(most * 0.91, 0.9), (most * 0.81, least)] {
            let l = lay(whole);
            assert_eq!(l.inner[0].text, "Today 8.8");
            assert!(close(l.spoke_size.unwrap(), most * k), "{:?}", l.spoke_size);
            assert_eq!(l.size, font_size(g.w));
        }
        // It's cut even at the smallest: no reason to be small.
        assert_eq!(lay(0.0).spoke_size, Some(most));
    }

    #[test]
    fn the_personal_best_shows_with_the_roles_off_and_goes_green_once_reached() {
        with_font(font_size(15.0), |font| {
            with_middle(340.0, &[], |middle| {
                let (outer, inner) = rings(340.0, 9, 10);
                let pb = Bests {
                    pb: Some(Point::from(Score {
                        level: 6,
                        shuttle: 3,
                    })),
                    ..Bests::default()
                };
                let at = |level, shuttle| shown(Prog::STANDARD, Phase::Running, level, shuttle);
                // The roles off: the personal best alone, inside the ring.
                let l = place(&[], &at(5, 6), pb, outer, inner, font, middle);
                assert!(l.outer.is_empty());
                assert_eq!(l.inner.len(), 1);
                let spoke = &l.inner[0];
                assert_eq!(
                    (spoke.text.as_str(), spoke.own, spoke.done),
                    ("PB 6.3", true, false)
                );
                // Reached: green, as a standard is.
                let l = place(&[], &at(6, 3), pb, outer, inner, font, middle);
                assert!(l.inner[0].done);
                // Ready: not yet.
                let ready = shown(Prog::STANDARD, Phase::Ready, 1, 0);
                assert!(!place(&[], &ready, pb, outer, inner, font, middle).inner[0].done);
                // With the roles on: beside their standards, and still whole.
                let l = place(&police(), &at(5, 6), pb, outer, inner, font, middle);
                assert_eq!(l.inner.len(), 11);
                let pbs: Vec<&Spoke> = l.inner.iter().filter(|s| s.own).collect();
                assert_eq!(pbs.len(), 1);
                assert!(["PB 6.3", "PB", ""].contains(&pbs[0].text.as_str()));
                assert!(
                    l.inner
                        .iter()
                        .filter(|s| !s.own)
                        .all(|s| !s.text.starts_with(PB))
                );
            });
        });
    }

    #[test]
    fn spokes_either_side_of_one_with_nothing_written_still_keep_apart() {
        // A role too long for the room left between two others (or the
        // personal best at a role's place): the two either side are each
        // other's neighbours, and turned apart.
        with_font(font_size(15.0), |font| {
            let mark = |at: f32, text: &str| Mark {
                at,
                text: text.into(),
                ..mark()
            };
            let marks = [mark(0.3, "Cyclist"), mark(0.301, ""), mark(0.302, "Diver")];
            let s = spokes(100.0, &marks, font, &[]);
            assert_eq!(s[1].text, "");
            assert_eq!(s[1].turn, 0.301, "nothing written: at its mark");
            let need = spoke_apart(s[0].inner.max(s[2].inner), font.height);
            assert!(s[2].turn - s[0].turn >= need - 1e-5, "{s:?}");
        });
    }

    #[test]
    fn the_personal_best_is_never_cut_short() {
        // Too little room for "PB 9.4" whole: "PB" alone, or nothing but
        // its tick, never "PB 9", which would be another score.
        with_font(font_size(15.0), |font| {
            let pb = Mark {
                at: 0.25,
                text: "PB 9.4".into(),
                own: true,
                ..mark()
            };
            let text = |room: u8| {
                spokes(f32::from(room), std::slice::from_ref(&pb), font, &[])[0]
                    .text
                    .clone()
            };
            let all: Vec<String> = (10..=100).map(text).collect();
            assert!(
                all.iter()
                    .all(|t| ["PB 9.4", "PB", ""].contains(&t.as_str())),
                "{all:?}"
            );
            assert!(all.iter().any(|t| t == "PB"), "{all:?}");
            assert_eq!(spokes(100.0, &[pb], font, &[])[0].text, "PB 9.4");
        });
    }

    #[test]
    fn nothing_with_the_setting_off_and_the_same_levels_with_another_test() {
        with_font(font_size(15.0), |font| {
            with_middle(340.0, &[], |middle| {
                let (outer, inner) = rings(340.0, 9, 10);
                let at5 = |p| shown(p, Phase::Running, 5, 6);
                assert_eq!(
                    place(
                        &[],
                        &at5(Prog::POLICE),
                        Bests::default(),
                        outer,
                        inner,
                        font,
                        middle
                    ),
                    Labels::default()
                );
                let on = place(
                    &police(),
                    &at5(Prog::POLICE),
                    Bests::default(),
                    outer,
                    inner,
                    font,
                    middle,
                );
                assert_eq!((on.outer.len(), on.inner.len()), (3, 10));
                // Another test: the same standards, at the same levels and
                // shuttles of its own table.
                for p in [
                    Prog::STANDARD,
                    Prog::Preset(1),
                    Prog::custom(8.5, 0.25).unwrap(),
                ] {
                    let s = at5(p);
                    assert_eq!(
                        place(&[], &s, Bests::default(), outer, inner, font, middle),
                        Labels::default()
                    );
                    let police = crate::targets::labels(true, &[]);
                    let got = place(&police, &s, Bests::default(), outer, inner, font, middle);
                    assert_eq!((got.outer.len(), got.inner.len()), (3, 10), "{p:?}");
                    let shuttles = tables::shuttles(s.m, p);
                    let want: Vec<f32> = police
                        .iter()
                        .map(|l| {
                            let (a0, a1) = inner.seg.bounds(l.level - 1);
                            let of = shuttles[l.level as usize - 1] as f32;
                            a0 + (a1 - a0) * (l.shuttle as f32 / of).min(1.0)
                        })
                        .collect();
                    let at: Vec<f32> = inner_marks_of(&shuttles, inner.seg, &police)
                        .iter()
                        .map(|m| m.at)
                        .collect();
                    assert_eq!(at, want, "{p:?}");
                }
                // Level 1 (ready): none on the level's ring.
                let (outer, _) = rings(340.0, 7, 10);
                let ready = shown(Prog::POLICE, Phase::Ready, 1, 0);
                assert!(
                    place(
                        &police(),
                        &ready,
                        Bests::default(),
                        outer,
                        inner,
                        font,
                        middle
                    )
                    .outer
                    .is_empty()
                );
            });
        });
    }

    /// A level with fewer shuttles than a standard needs (a table of the
    /// user's own): the standards past them are at its end, as one label,
    /// on both rings.
    /// The runner's own targets, with any test: on the whole test's ring
    /// where they are, on the level's ring at their shuttle's end (one at
    /// the level's last shuttle at twelve o'clock), beside a police role's
    /// at a point they share.
    #[test]
    fn the_runners_own_targets_are_on_the_rings() {
        let own = [
            crate::targets::Target::new(9, 5, "My best").unwrap(),
            crate::targets::Target::new(2, 8, "End").unwrap(),
        ];
        let labels = crate::targets::labels(false, &own);
        let shuttles = tables::shuttles(20, Prog::STANDARD);
        let inner = inner_marks_of(&shuttles, Segments::new(10, 120.0, 2.0), &labels);
        let texts: Vec<&str> = inner.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, ["End", "My best"]);
        let outer = outer_marks(2, Segments::new(8, 150.0, 2.0), &labels);
        assert_eq!((outer.len(), outer[0].at), (1, 1.0));
        assert!(outer_marks(3, Segments::new(8, 150.0, 2.0), &labels).is_empty());
        let both =
            crate::targets::labels(true, &[crate::targets::Target::new(6, 3, "Me").unwrap()]);
        let six = outer_marks(6, Segments::new(9, 150.0, 2.0), &both);
        assert_eq!(six[0].text, "PSU, Me");
    }

    #[test]
    fn standards_past_a_short_level_are_one_label_at_its_end() {
        // Level 5 of 6 shuttles: 5.4 is inside it, 5.7 and 5.8 at its end.
        let shuttles = [7, 8, 8, 8, 6, 10, 10, 10, 11, 11];
        let seg = Segments::new(10, 120.0, 2.0);
        let marks = inner_marks_of(&shuttles, seg, &police());
        assert_eq!(marks.len(), 9);
        let (_, a1) = seg.bounds(4);
        assert_eq!(marks[1].at, a1);
        assert_eq!(marks[1].text, "Dog handler, Mounted, Cyclist");
        let at_end = Score {
            level: 5,
            shuttle: 6,
        };
        assert_eq!(marks[1].standard, at_end.into());
        let outer = outer_marks(5, Segments::new(6, 150.0, 2.0), &police());
        let texts: Vec<&str> = outer.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Officer, Marine unit, CBRN, Method of entry",
                "Dog handler, Mounted, Cyclist"
            ]
        );
        assert_eq!(outer[1].at, 1.0);
    }

    /// The rings with the setting off are drawn as they always were: no labels, so no gap closed, and the segments'
    /// ends and fills are the Test page's old painter's, to the bit.
    #[test]
    fn without_labels_the_segments_are_as_they_were() {
        with_font(font_size(15.0), |font| {
            with_middle(340.0, &[], |middle| {
                let (outer, inner) = rings(340.0, 9, 10);
                for p in [Prog::STANDARD, Prog::POLICE] {
                    let s = shown(p, Phase::Running, 5, 6);
                    let none = place(&[], &s, Bests::default(), outer, inner, font, middle);
                    assert!(closed_gaps(outer.seg, &none.outer).is_empty());
                    assert!(none.inner.is_empty());
                }
            });
        });
        for n in [1u32, 2, 7, 9, 11, 13, 21] {
            for r in [52.5f32, 104.5, 125.5, 161.5] {
                // What the painter did before the labels.
                let gap = (2.0 / (r * TAU)).min(0.3 / n as f32);
                let seg = Segments::new(n, r, 2.0);
                assert_eq!(seg.gap.to_bits(), gap.to_bits());
                for i in 0..n {
                    let a0 = i as f32 / n as f32 + gap / 2.0;
                    let a1 = (i + 1) as f32 / n as f32 - gap / 2.0;
                    assert_eq!(seg.bounds(i), (a0, a1));
                    assert_eq!(seg.ends(i, &[]), (a0, a1));
                    for run in 0..=n {
                        for into in [0.0f32, 0.001, 0.37, 0.999, 1.0] {
                            for part in [false, true] {
                                let old = if i < run {
                                    a1
                                } else if i == run && part {
                                    a0 + (a1 - a0) * into
                                } else {
                                    a0
                                };
                                let new = seg.filled(i, (run, into, part), &[]);
                                assert_eq!(new.to_bits(), old.to_bits(), "{n} {i} {run} {into}");
                            }
                        }
                    }
                }
            }
        }
    }

    /// Every glyph's box inside the outer ring's band, at the sizes the
    /// rings can be; too thin a ring for the font: ticks, no text.
    #[test]
    fn the_glyphs_keep_inside_the_band() {
        for d in [120.0, 288.0, 340.0] {
            let w = geometry(d).w;
            with_font(font_size(w), |font| {
                for (shuttles, level) in [(9, 5), (9, 6), (10, 7), (10, 9), (11, 10)] {
                    let (ring, _) = rings(d, shuttles, 13);
                    let placed = layout(ring, &outer_marks(level, ring.seg, &police()), font);
                    assert!(!placed.is_empty());
                    for g in placed.iter().flat_map(|p| &p.glyphs) {
                        for p in g.corners(Pos2::ZERO, ring.r) {
                            let from_c = p.to_vec2().length();
                            assert!(
                                from_c >= ring.r - ring.w / 2.0 && from_c <= ring.r + ring.w / 2.0,
                                "{d}: {:?} at {from_c} of {} ± {}",
                                g.ch,
                                ring.r,
                                ring.w / 2.0
                            );
                        }
                    }
                    // A label's glyphs don't overlap one another.
                    for p in &placed {
                        for pair in p.glyphs.windows(2) {
                            let apart = (pair[1].turn - pair[0].turn).abs() * ring.r * TAU;
                            assert!(apart + 0.01 >= (pair[0].size.x + pair[1].size.x) / 2.0);
                        }
                    }
                    if font.size.is_none() {
                        assert!(placed.iter().all(|p| p.text.is_empty()), "{d}");
                    }
                }
                if d >= 288.0 {
                    assert!(
                        font.size.is_some_and(|s| (s - FONT_OF_W * w).abs() < 1e-4),
                        "{d}"
                    );
                    assert!(font.height < w, "{d}: {} in {w}", font.height);
                } else {
                    assert_eq!(font.size, None, "{d}: {w} is too thin to write in");
                }
            });
        }
    }

    /// The whole test's standards inside its ring: each a spoke at its
    /// mark or near it, in the order of the marks, inside the ring and
    /// clear of the centre, none over another, whole roles where the
    /// neighbours leave room, however many levels the ring shows.
    #[test]
    fn the_whole_tests_labels_are_spokes_inside_its_ring() {
        for d in [288.0, 340.0] {
            let g = geometry(d);
            for levels in [5, 7, 10, 13, 21] {
                with_middle(d, &[], |middle| {
                    let seg = Segments::new(levels, g.r_test, 2.0);
                    let marks = inner_marks(seg);
                    let spokes = spokes(middle.room, &marks, middle.font, middle.avoid);
                    let case = format!("{d} dp, {levels} levels");
                    assert_eq!(spokes.len(), marks.len(), "{case}");
                    let size = middle.font.size.unwrap();
                    for (s, m) in spokes.iter().zip(&marks) {
                        assert_eq!(s.at, m.at, "{case}");
                        // Written, from its first role: whole roles, or
                        // the first one cut.
                        assert!(!s.text.is_empty(), "{case}: {}", m.text);
                        let first = m.text.split(", ").next().unwrap();
                        assert!(
                            is_whole_roles(&s.text, &m.text) || first.starts_with(s.text.as_str()),
                            "{case}: {s:?}"
                        );
                        // Near its mark.
                        assert!((s.turn - s.at).abs() <= 2.0 * SPOKE_SHIFT, "{case}: {s:?}");
                        // Inside the ring, clear of it and of the centre.
                        assert!(s.outer < g.room && s.inner < s.outer, "{case}: {s:?}");
                        assert!(s.inner >= g.room * SPOKE_KEEP - 0.01, "{case}: {s:?}");
                        for p in s.corners(Pos2::ZERO) {
                            assert!(p.to_vec2().length() < g.room, "{case}: {s:?}");
                        }
                        assert!(s.height <= size * 1.5);
                    }
                    // In the marks' order, and none over another.
                    for pair in spokes.windows(2) {
                        assert!(pair[0].turn < pair[1].turn, "{case}: {pair:?}");
                    }
                    for (i, a) in spokes.iter().enumerate() {
                        for b in &spokes[i + 1..] {
                            assert!(
                                !over(&a.corners(Pos2::ZERO), &b.corners(Pos2::ZERO)),
                                "{case}: {:?} over {:?}",
                                a.text,
                                b.text
                            );
                        }
                    }
                });
            }
        }
        // At the size a phone draws it, 10 levels: every standard's first
        // role whole, hardly turned from its mark; those with room to
        // themselves at their marks.
        with_middle(340.0, &[], |middle| {
            let seg = Segments::new(10, geometry(340.0).r_test, 2.0);
            let spokes = spokes(middle.room, &inner_marks(seg), middle.font, &[]);
            let texts: Vec<&str> = spokes.iter().map(|s| s.text.as_str()).collect();
            assert_eq!(
                texts,
                [
                    "Officer",
                    "Dog handler",
                    "Cyclist",
                    "PSU",
                    "Air support",
                    "Diver",
                    "Marine tactical",
                    "AFO",
                    "ARV",
                    "DI AFO"
                ]
            );
            for s in &spokes {
                assert!((s.turn - s.at).abs() <= SPOKE_SHIFT + 1e-4, "{s:?}");
            }
            // Each reads the way its mark's side of the ring does, wherever
            // it was turned to: 5.8's, just before six o'clock and turned
            // past it, still from the centre out, as 5.7's beside it.
            for s in &spokes {
                assert_eq!(s.flipped, s.at > 0.5, "{s:?}");
            }
            assert!(
                spokes[2].at < 0.5 && spokes[2].turn > 0.5,
                "{:?}",
                spokes[2]
            );
            assert!(!spokes[2].flipped && !spokes[1].flipped);
            assert_eq!(spokes[8].turn, spokes[8].at, "ARV");
            assert_eq!(spokes[9].turn, spokes[9].at, "DI AFO");
            // 5.7's and 5.8's, a shuttle apart on the ring, are turned
            // apart.
            assert!(spokes[2].turn - spokes[1].turn > spokes[2].at - spokes[1].at);
        });
    }

    /// A spoke is read from the centre out on the right half and from the
    /// ring in on the left: never upside down.
    #[test]
    fn a_spoke_is_never_upside_down() {
        let edges = |t: &str| (0..=t.chars().count()).map(|i| i as f32 * 6.0).collect();
        let font = Measure {
            size: Some(10.0),
            height: 12.0,
            edges: &edges,
        };
        let mark = |at: f32| Mark {
            at,
            text: "ABC".into(),
            ..mark()
        };
        for at in [0.02, 0.2, 0.25, 0.4, 0.49, 0.51, 0.6, 0.75, 0.9, 0.98] {
            let s = &spokes(100.0, &[mark(at)], &font, &[])[0];
            assert_eq!((s.turn, s.text.as_str()), (at, "ABC"));
            assert_eq!(s.flipped, at > 0.5, "{at}");
            assert!(close(s.outer - s.inner, 18.0));
            // The way the text runs is never to the left.
            let (sin, cos) = s.angle().sin_cos();
            assert!(cos > -1e-4, "{at}: {cos}");
            // Along its radius: out on the right, in on the left.
            let out = dir(at);
            let along = Vec2::new(cos, sin).dot(out);
            assert!(close(along, if s.flipped { -1.0 } else { 1.0 }), "{at}");
            // Its middle is on its radius, between its ends.
            let m = s.middle(Pos2::ZERO).to_vec2();
            assert!(close(m.length(), (s.inner + s.outer) / 2.0));
        }
    }

    /// Whether a spoke's `text` is whole roles of its mark's `label`, from
    /// the first.
    fn is_whole_roles(text: &str, label: &str) -> bool {
        label == text || label.starts_with(&format!("{text}, "))
    }

    /// A spoke stops short of what's written in the middle; one that would
    /// be cut inside its first role is its tick alone; too small a ring:
    /// ticks alone.
    #[test]
    fn a_spoke_stops_at_the_middles_text() {
        let edges = |t: &str| (0..=t.chars().count()).map(|i| i as f32 * 6.0).collect();
        let font = Measure {
            size: Some(10.0),
            height: 12.0,
            edges: &edges,
        };
        let mark = |text: &str| Mark {
            at: 0.25,
            text: text.into(),
            ..mark()
        };
        // At three o'clock, from 93 in: room for 78 points to the centre's
        // 15: thirteen characters.
        let long = "Officer, Marine unit, CBRN";
        let free = &spokes(100.0, &[mark(long)], &font, &[])[0];
        assert_eq!(free.text, "Officer");
        assert_eq!((free.outer, free.inner), (93.0, 93.0 - 42.0));
        let two = &spokes(100.0, &[mark("Officer, CBRN, Diver")], &font, &[])[0];
        assert_eq!(two.text, "Officer, CBRN");
        // Something written from the centre to 45 out: 48 points less a
        // little, room for "Officer" (42).
        let avoid = [Rect::from_min_max(
            Pos2::new(-45.0, -10.0),
            Pos2::new(45.0, 10.0),
        )];
        let cut = &spokes(100.0, &[mark(long)], &font, &avoid)[0];
        assert_eq!(cut.text, "Officer");
        assert!(cut.inner > 45.0);
        for p in cut.corners(Pos2::ZERO) {
            assert!(!avoid[0].contains(p), "{p:?}");
        }
        // To 60 out: 33 points, five characters, "Offic" would read as
        // something else: the tick alone.
        let avoid = [Rect::from_min_max(
            Pos2::new(-60.0, -10.0),
            Pos2::new(60.0, 10.0),
        )];
        let cut = &spokes(100.0, &[mark(long)], &font, &avoid)[0];
        assert_eq!((cut.text.as_str(), cut.turn), ("", 0.25));
        assert_eq!(cut.inner, cut.outer);
        // Text all the way out to the ring there: the tick alone.
        let avoid = [Rect::from_min_max(
            Pos2::new(-99.0, -10.0),
            Pos2::new(99.0, 10.0),
        )];
        let none = &spokes(100.0, &[mark(long)], &font, &avoid)[0];
        assert_eq!((none.text.as_str(), none.turn), ("", 0.25));
        assert_eq!(none.inner, none.outer);
        // No font (too small a ring): the same.
        let small = Measure {
            size: None,
            height: 12.0,
            edges: &edges,
        };
        let none = &spokes(40.0, &[mark(long)], &small, &[])[0];
        assert_eq!((none.text.as_str(), none.turn), ("", 0.25));
        assert_eq!(spoke_font_size(geometry(120.0).room), None);
        assert!(spoke_font_size(geometry(288.0).room).is_some_and(|s| s >= FONT_MIN));
        assert!(spoke_font_size(geometry(340.0).room).is_some_and(|s| s <= SPOKE_FONT_MAX));
    }

    /// The levels' numbers in the sizes the page tries.
    fn levels(seg: Segments, d: f32) -> LevelNumbers {
        let g = geometry(d);
        let ctx = egui::Context::default();
        crate::ui::apply_theme(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let fonts: Vec<(f32, FontId)> = level_sizes(g.w, g.w_test)
            .into_iter()
            .map(|s| (s, FontId::proportional(s)))
            .collect();
        let ctx = &ctx;
        let widths: Vec<_> = fonts
            .iter()
            .map(|(_, font)| move |t: &str| ctx.fonts_mut(|f| edges(f, t, font.clone())))
            .collect();
        let measures: Vec<Measure<'_>> = fonts
            .iter()
            .zip(&widths)
            .map(|((size, font), edges)| Measure {
                size: Some(*size),
                height: ctx.fonts_mut(|f| f.row_height(font)),
                edges,
            })
            .collect();
        level_numbers(seg, g.room, &measures)
    }

    #[test]
    fn the_levels_numbers_are_large_and_give_way_to_short_segments() {
        for d in [288.0, 340.0] {
            let g = geometry(d);
            let (most, least) = (g.w_test * LEVEL_FONT, font_size(g.w).unwrap());
            assert!(most > 1.3 * least, "{most} {least}");
            // Ten levels: all of them, as large as they get, in the ring.
            let seg = Segments::new(10, g.r_test, 2.0);
            let l = levels(seg, d);
            assert_eq!(l.numbers.len(), 10);
            assert!(close(l.size.unwrap(), most));
            assert!(l.height < 0.6 * g.w_test && l.r - l.height / 2.0 >= g.room - 1e-3);
            // As many as a ring shows: every number still, smaller if need be.
            let many = levels(Segments::new(21, g.r_test, 2.0), d);
            assert_eq!(many.numbers.len(), 21);
        }
        // Too small to write on: none.
        let seg = Segments::new(10, geometry(120.0).r_test, 2.0);
        assert!(levels(seg, 120.0).numbers.is_empty());
    }

    /// Each segment's number in its middle, along the ring, inside its
    /// band; none over a label or its tick, or in a segment too short for
    /// it.
    #[test]
    fn the_segments_are_numbered_where_nothing_else_is() {
        with_font(font_size(15.0), |font| {
            let (outer, inner) = rings(340.0, 9, 10);
            // No labels (any other test): every segment has its number, in
            // its middle.
            for ring in [outer, inner] {
                let numbers = numbers(ring, font, &[]);
                let n: Vec<u32> = numbers.iter().map(|n| n.n).collect();
                assert_eq!(n, (1..=ring.seg.n).collect::<Vec<_>>());
                for num in &numbers {
                    let (a0, a1) = ring.seg.bounds(num.n - 1);
                    assert!(close((num.from + num.to) / 2.0, (a0 + a1) / 2.0));
                    assert!(num.from > a0 && num.to < a1, "{num:?}");
                    assert_eq!(num.glyphs.len(), num.n.to_string().len());
                    for g in &num.glyphs {
                        assert!(g.turn > num.from && g.turn < num.to);
                        for p in g.corners(Pos2::ZERO, ring.r) {
                            let from_c = p.to_vec2().length();
                            assert!(
                                from_c >= ring.r - ring.w / 2.0 && from_c <= ring.r + ring.w / 2.0
                            );
                        }
                    }
                    // Turned over on the lower half, as the labels are.
                    let mid = (num.from + num.to) / 2.0;
                    let flipped = mid > 0.25 && mid < 0.75;
                    let turned = if flipped { PI } else { 0.0 };
                    assert!(
                        num.glyphs
                            .iter()
                            .all(|g| close(g.angle, TAU * g.turn + turned))
                    );
                }
                // "10" reads left to right at the top of the ring.
                if let Some(ten) = numbers.iter().find(|n| n.n == 10) {
                    assert_eq!(ten.glyphs.iter().map(|g| g.ch).collect::<String>(), "10");
                    assert!(ten.glyphs[0].turn < ten.glyphs[1].turn);
                }
            }
            // The police test at level 5: on the level's ring 5.4's label
            // is written from the end of shuttle 4 over shuttles 5 and 6,
            // 5.7's over shuttle 8 and 5.8's at the start of shuttle 9.
            let placed = layout(outer, &outer_marks(5, outer.seg, &police()), font);
            let taken = label_spans(&placed, outer.r);
            let shown: Vec<u32> = numbers(outer, font, &taken).iter().map(|n| n.n).collect();
            assert_eq!(shown, [1, 2, 3, 4, 7, 9]);
            for num in numbers(outer, font, &taken) {
                for p in &placed {
                    assert!(
                        num.to < p.at.min(p.from) || num.from > p.at.max(p.to),
                        "{} over {:?}",
                        num.n,
                        p.text
                    );
                }
            }
        });
        // Segments too short for their numbers: none (99 shuttles on a
        // small ring), and none with no font.
        with_font(font_size(13.0), |font| {
            let (ring, _) = rings(288.0, 99, 10);
            assert!(numbers(ring, font, &[]).is_empty());
        });
        with_font(font_size(geometry(120.0).w), |font| {
            assert_eq!(font.size, None);
            let (outer, inner) = rings(120.0, 9, 10);
            assert!(numbers(outer, font, &[]).is_empty());
            assert!(numbers(inner, font, &[]).is_empty());
        });
    }

    #[test]
    fn a_standard_is_achieved_once_its_shuttle_is_completed() {
        let officers = Point::from(Score {
            level: 5,
            shuttle: 4,
        });
        let at = |phase, l, s| achieved(&shown(Prog::POLICE, phase, l, s), officers);
        // Running: the shuttle before, no; the shuttle itself just
        // completed, and anything after it, yes.
        assert!(!at(Phase::Running, 5, 3));
        assert!(!at(Phase::Running, 4, 8));
        assert!(at(Phase::Running, 5, 4));
        assert!(at(Phase::Running, 5, 5));
        assert!(at(Phase::Running, 6, 0));
        assert!(at(Phase::Running, 13, 2));
        // Done: by the score, the same way.
        assert!(!at(Phase::Done, 5, 3));
        assert!(at(Phase::Done, 5, 4));
        assert!(at(Phase::Done, 9, 1));
        // Not while its score is still to come from the watch.
        let mut unheard = shown(Prog::POLICE, Phase::Done, 9, 1);
        unheard.result.as_mut().unwrap().unheard = true;
        assert!(!achieved(&unheard, officers));
        // Never ready or counting down.
        assert!(!at(Phase::Ready, 5, 4));
        assert!(!at(Phase::Countdown, 6, 0));
        // Any standard, 1.1 say: once its shuttle is completed, not before.
        let first = Point::from(Score {
            level: 1,
            shuttle: 1,
        });
        let s = |l, sh| shown(Prog::POLICE, Phase::Running, l, sh);
        assert!(!achieved(&s(1, 0), first) && achieved(&s(1, 1), first));
    }

    /// The labels whose standards are achieved are green, on both rings:
    /// roles that share one are one label, green together; the rest, and
    /// every label ready or counting down, are as they were.
    #[test]
    fn the_achieved_labels_are_the_green_ones() {
        with_font(font_size(15.0), |font| {
            with_middle(340.0, &[], |middle| {
                let (outer, inner) = rings(340.0, 9, 10);
                let done = |s: &Snapshot| {
                    let l = place(&police(), s, Bests::default(), outer, inner, font, middle);
                    let outer: Vec<bool> = l.outer.iter().map(|p| p.done).collect();
                    let inner: Vec<bool> = l.inner.iter().map(|p| p.done).collect();
                    (outer, inner)
                };
                let tens = |n: usize| (0..10).map(|i| i < n).collect::<Vec<bool>>();
                // Level 5, its 7th shuttle just completed: 5.4 and 5.7, not
                // 5.8; the officers' four roles together.
                let s = shown(Prog::POLICE, Phase::Running, 5, 7);
                assert_eq!(done(&s), (vec![true, true, false], tens(2)));
                let l = place(&police(), &s, Bests::default(), outer, inner, font, middle);
                assert_eq!(l.inner[0].text, "Officer");
                assert_eq!(
                    l.outer[0].text,
                    "Officer, Marine unit, CBRN, Method of entry"
                );
                // The shuttle before 5.4: none.
                let s = shown(Prog::POLICE, Phase::Running, 5, 3);
                assert_eq!(done(&s), (vec![false; 3], tens(0)));
                // Level 7 at its start: all of 5 and 6, neither of 7's.
                let s = shown(Prog::POLICE, Phase::Running, 7, 0);
                assert_eq!(done(&s), (vec![false; 2], tens(6)));
                // Done at 9.4: all but DI AFO's; at 6.2, those of level 5.
                let s = shown(Prog::POLICE, Phase::Done, 9, 4);
                assert_eq!(done(&s).1, tens(9));
                let s = shown(Prog::POLICE, Phase::Done, 6, 2);
                assert_eq!(done(&s).1, tens(3));
                // Ready and counting down: none.
                for phase in [Phase::Ready, Phase::Countdown] {
                    let s = shown(Prog::POLICE, phase, 5, 8);
                    assert_eq!(done(&s), (vec![false; 3], tens(0)), "{phase:?}");
                }
            });
        });
    }

    /// On the innermost ring an achieved standard's tick is the page's
    /// green, with its line (and text): not the outer ring's dark green,
    /// which on the running ring's violet is as near black as the plain
    /// ink is. One not achieved keeps the plain ink.
    #[test]
    fn an_achieved_spokes_tick_is_the_green_given() {
        let violet = crate::ui::test::plain_colors(Phase::Running)[2];
        let green = Color32::from_rgb(0x1a, 0x73, 0x38);
        let orange = TARGET_TEXT.dark;
        let spoke = |at: f32, done: bool| Spoke {
            at,
            turn: at,
            text: "Officer".into(),
            inner: 40.0,
            outer: 100.0,
            height: 14.0,
            flipped: false,
            done,
            own: false,
        };
        let spokes = [spoke(0.1, true), spoke(0.3, false)];
        let ctx = egui::Context::default();
        crate::ui::apply_theme(&ctx);
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            paint_spokes(
                &painter,
                Pos2::new(200.0, 200.0),
                (120.0, 12.0),
                &spokes,
                Some(14.0),
                &|_| violet,
                (orange, Color32::BLUE, green),
            );
        });
        let lines: Vec<Color32> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::LineSegment { stroke, .. } => Some(stroke.color),
                _ => None,
            })
            .collect();
        // The two ticks, then the two lines to the text.
        assert_eq!(lines, [green, TARGET_LINE.on(violet), green, orange]);
    }

    /// The personal best's tick is purple on whatever it's over,
    /// with its line and text the purple given; green once reached.
    #[test]
    fn the_personal_bests_spoke_is_purple() {
        let violet = crate::ui::test::plain_colors(Phase::Running)[2];
        let (green, purple) = (Color32::GREEN, Color32::from_rgb(0x6b, 0x2f, 0xc4));
        let spoke = |done: bool| Spoke {
            at: 0.2,
            turn: 0.2,
            text: "PB 9.4".into(),
            inner: 40.0,
            outer: 100.0,
            height: 14.0,
            flipped: false,
            done,
            own: true,
        };
        let ctx = egui::Context::default();
        crate::ui::apply_theme(&ctx);
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            paint_spokes(
                &painter,
                Pos2::new(200.0, 200.0),
                (120.0, 12.0),
                &[spoke(false), spoke(true)],
                Some(14.0),
                &|_| violet,
                (Color32::GRAY, purple, green),
            );
        });
        let lines: Vec<(f32, Color32)> = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::LineSegment { stroke, .. } => Some((stroke.width, stroke.color)),
                _ => None,
            })
            .collect();
        assert_eq!(
            lines,
            [
                (PB_TICK, PURPLE_LINE.on(violet)),
                (PB_TICK, green),
                (1.0, purple),
                (1.0, green),
            ]
        );
    }

    /// Where one of the runner's bests is on a standard's line, there's one
    /// line across the ring, in its purple, plainly purple on the track in
    /// both themes; and its label is still there.
    #[test]
    fn a_bests_line_is_purple_with_a_standard_on_it() {
        let ctx = egui::Context::default();
        crate::ui::apply_theme(&ctx);
        for v in [egui::Visuals::light(), egui::Visuals::dark()] {
            let track = v.panel_fill.lerp_to_gamma(v.text_color(), 0.12);
            let ink = PURPLE_LINE.on(track);
            assert_eq!(ink, PURPLE_LINE.mid);
            with_font(spoke_font_size(95.0).map(|s| s * SPOKE_LEAST), |font| {
                let at = |at: f32, text: &str, own: bool| Mark {
                    at,
                    text: text.into(),
                    own,
                    ..mark()
                };
                let marks = [
                    at(0.75, "Warm up", false),
                    at(0.79, "Mounted", false),
                    at(0.81, "Goal", false),
                    at(0.81, "PB 9.1", true),
                    at(0.75, "Today 8.5", true),
                    at(0.79, "Last 8.9", true),
                ];
                let spokes = spokes(95.0, &marks, font, &[]);
                for word in ["PB", "Today", "Last"] {
                    assert!(
                        spokes.iter().any(|s| s.own && s.text.starts_with(word)),
                        "{word}: {spokes:?}"
                    );
                }
                let out = ctx.run(egui::RawInput::default(), |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    paint_spokes(
                        &painter,
                        Pos2::new(200.0, 200.0),
                        (115.0, 37.0),
                        &spokes,
                        font.size,
                        &|_| track,
                        (Color32::GRAY, ink, Color32::GREEN),
                    );
                });
                let ticks: Vec<Color32> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::LineSegment { stroke, .. } if stroke.width == TICK => {
                            Some(stroke.color)
                        }
                        _ => None,
                    })
                    .collect();
                assert_eq!(ticks, [ink; 3]);
            });
        }
    }

    /// The ticks across the whole test's ring, a target's orange and a
    /// best's purple, show at 3:1 or more on everything that ring can be
    /// under them: the track in both themes, each zone's colour, the rings'
    /// plain colours (its own violet among them). On the track, where
    /// nearly all are, the levels' numbers read over them too. Their text
    /// on the page is 4.5:1 in both themes, and each looks its colour.
    #[test]
    fn the_ticks_read_on_every_ground_and_the_numbers_on_them() {
        let themes = [egui::Visuals::light(), egui::Visuals::dark()];
        let tracks = themes
            .each_ref()
            .map(|v| v.panel_fill.lerp_to_gamma(v.text_color(), 0.12));
        let mut grounds = tracks.to_vec();
        for p in 0..=100 {
            grounds.push(crate::ui::heart::zone_ring_color(p as f32));
        }
        for phase in [Phase::Ready, Phase::Countdown, Phase::Running, Phase::Done] {
            grounds.extend(crate::ui::test::plain_colors(phase));
        }
        for (line, text) in [(TARGET_LINE, TARGET_TEXT), (PURPLE_LINE, PURPLE_TEXT)] {
            for &g in &grounds {
                let ink = line.on(g);
                let c = contrast(ink, g);
                assert!(c >= 3.0, "{ink:?} on {g:?}: {c:.2}");
            }
            for &track in &tracks {
                assert_eq!(line.on(track), line.mid);
                let c = contrast(ink_on(track), line.mid);
                assert!(c >= 4.0, "a number on {:?}: {c:.2}", line.mid);
            }
            for v in &themes {
                let ink = text.on(&[v.panel_fill]);
                let c = contrast(ink, v.panel_fill);
                assert!(c >= 4.5, "{ink:?} on {:?}: {c:.2}", v.panel_fill);
            }
        }
        let all = |l: LineInk, t: Ink| [l.mid, l.strong.dark, l.strong.light, t.dark, t.light];
        for c in all(PURPLE_LINE, PURPLE_TEXT) {
            assert!(c.b() > c.g() && c.r() > c.g(), "{c:?}");
        }
        for c in all(TARGET_LINE, TARGET_TEXT) {
            assert!(c.r() > c.g() && c.g() > c.b(), "{c:?}");
        }
    }

    /// The green ink reads at 3:1 or more on everything a label on the
    /// outer ring can be written over: the track and the page in both
    /// themes, every heart rate colour from 50% to 100%, the rings' plain
    /// colours, green and amber. (The dark green is as dark as a green
    /// gets and still looks green, the pale one as pale: the worst grounds,
    /// between blue and green at about 64% and red at about 94%, are mid
    /// tones where no ink of either can reach much more.)
    #[test]
    fn the_green_ink_reads_on_every_ground() {
        let mut grounds = Vec::new();
        for v in [egui::Visuals::light(), egui::Visuals::dark()] {
            grounds.push(v.panel_fill);
            grounds.push(v.panel_fill.lerp_to_gamma(v.text_color(), 0.12));
        }
        for p in 0..=100 {
            grounds.push(crate::ui::heart::ring_color(50.0 + p as f32 * 0.5));
        }
        for phase in [Phase::Ready, Phase::Countdown, Phase::Running, Phase::Done] {
            grounds.extend(crate::ui::test::plain_colors(phase));
        }
        grounds.extend([crate::ui::GREEN, crate::ui::AMBER]);
        let mut worst = f32::INFINITY;
        for &g in &grounds {
            let ink = GREEN_INK.on(&[g]);
            let c = contrast(ink, g);
            assert!(c >= 3.0, "{ink:?} on {g:?}: {c:.2}");
            // The better of the pair, always.
            assert!(c >= contrast(GREEN_INK.dark, g).max(contrast(GREEN_INK.light, g)) - 1e-6);
            worst = worst.min(c);
        }
        assert!(worst > 3.2, "{worst}");
        // Dark on the light theme's track and on green; pale on the dark
        // theme's track and page.
        let light = egui::Visuals::light();
        let dark = egui::Visuals::dark();
        let track = |v: &egui::Visuals| v.panel_fill.lerp_to_gamma(v.text_color(), 0.12);
        assert_eq!(GREEN_INK.on(&[track(&light)]), GREEN_INK.dark);
        assert_eq!(GREEN_INK.on(&[crate::ui::GREEN]), GREEN_INK.dark);
        assert_eq!(GREEN_INK.on(&[track(&dark)]), GREEN_INK.light);
        assert_eq!(GREEN_INK.on(&[dark.panel_fill]), GREEN_INK.light);
        // Both look green: green the most of their three.
        for c in [GREEN_INK.dark, GREEN_INK.light] {
            assert!(c.g() > c.r() && c.g() > c.b(), "{c:?}");
        }
        assert_eq!(Ink::of(false), PLAIN_INK);
        assert_eq!(Ink::of(true), GREEN_INK);
    }

    fn ink_on(under: Color32) -> Color32 {
        PLAIN_INK.on(&[under])
    }

    fn ink_on_all(under: &[Color32]) -> Color32 {
        PLAIN_INK.on(under)
    }

    #[test]
    fn the_ink_reads_on_what_is_under_it() {
        assert_eq!(ink_on(Color32::WHITE), DARK);
        assert_eq!(ink_on(Color32::from_gray(0xe0)), DARK);
        assert_eq!(ink_on(Color32::BLACK), LIGHT);
        assert_eq!(ink_on(Color32::from_gray(0x30)), LIGHT);
        assert_eq!(ink_on(crate::ui::AMBER), DARK);
        // Over two colours, the one that reads on both: light over the
        // dark theme's track and the fill (dark is lost on the track).
        let dark_track = Color32::from_gray(0x2a);
        assert_eq!(ink_on(crate::ui::ACCENT), DARK);
        assert_eq!(ink_on_all(&[dark_track, crate::ui::ACCENT]), LIGHT);
        assert_eq!(
            ink_on_all(&[Color32::from_gray(0xe2), crate::ui::ACCENT]),
            DARK
        );
        // Whichever has the more contrast, on any colour.
        for c in [
            crate::ui::ACCENT,
            crate::ui::GREEN,
            crate::ui::RED,
            Color32::from_gray(0x77),
        ] {
            let l = luminance(c);
            let ratio = |k: Color32| (l.max(luminance(k)) + 0.05) / (l.min(luminance(k)) + 0.05);
            assert!(ratio(ink_on(c)) >= ratio(DARK).min(ratio(LIGHT)), "{c:?}");
            assert!(
                ratio(ink_on(c)) >= ratio(DARK).max(ratio(LIGHT)) - 1e-6,
                "{c:?}"
            );
        }
    }
}
