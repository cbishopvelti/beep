//! The level tables, as the watch's `lib.js` has them (between its
//! `TABLES_START` and `TABLES_END` marks): the speed of each level, how long
//! a shuttle takes, how many shuttles each level has on an `m` metre
//! course, where a test is at a time since its start, and the result it
//! scores there, for each speed progression ([`Prog`]: one of the watch's
//! presets, `PROGS`, custom speeds set on the phone, or a table of levels
//! made on the phone, [`Table`]).
//!
//! The phone uses them to run its own tests (`crate::run`), to compare
//! results ("best", the progress chart) and for the demo data. They must
//! give what `lib.js` gives for the same numbers: the same double
//! arithmetic in the same order, so a boundary falls on the same side. The
//! tests check them against values worked out with node from it (here, and
//! every shuttle in `tests/tables.rs`, from `tests/fixtures/tables.json`,
//! which `make.js` writes from `lib.js` and GitHub checks is up to date).
//!
//! A test is described by its course `m` (5 to 100 m, [`is_course`]) and its
//! progression. Only the standard progression (preset 0) on 15 or 20 m has
//! the published tables ([`SHUTTLES_20`], [`SHUTTLES_15`]); every other
//! course and progression gets the fewest shuttles a level that make the
//! level last over a minute (`Math.floor(60 / shuttleTime(m, l, p)) + 1`,
//! the rule the standard 20 m table follows), over [`LEVELS`] levels. The
//! UK police 15 m test (preset [`POLICE`]) is the exception: its shuttles
//! and the time of each come straight from its own table ([`POLICE_TABLE`],
//! 17 levels), and it is always on 15 m whatever `m` says. So is a custom
//! table ([`Prog::Table`]): 1 to 21 levels, each its own speed and
//! shuttles, on any course.
//!
//! Any of them can alternate levels ([`Prog::Alternating`], [`Alt`]): after
//! each new level, a step back to an easier one for part of its shuttles.
//! [`stages`] is the levels in the order they're run, which everything about
//! when goes by; a score, a level's speed and its shuttles are the speeds'
//! own.

use serde_json::Value;
use std::cmp::Ordering;
use std::fmt;

/// The courses the watch has always offered, in metres, in the order the
/// phone shows them. A watch app without the live link (before 0.0.7) has
/// only these.
pub const COURSES: [u32; 2] = [20, 15];

/// The shortest and longest course a test can have, metres.
pub const MIN_COURSE: u32 = 5;
pub const MAX_COURSE: u32 = 100;

/// Whether `m` is a course a test can have: 5 to 100 m.
pub fn is_course(m: u32) -> bool {
    (MIN_COURSE..=MAX_COURSE).contains(&m)
}

/// The presets, by index (`lib.js` `PROGS`): the speed of level 1, then of
/// level 2, km/h, every level after adding 0.5; or `None` for the UK police
/// test ([`POLICE`]), which isn't speeds but a table.
///
/// - 0: 8.0, 9.0, 9.5... the standard 20 m beep test (the default, and all
///   a watch from before the Speeds setting has);
/// - 1: 8.0, 8.5, 9.0... Leger & Lambert's original (1982);
/// - 2: 8.5, 9.5, 10.0...;
/// - 3: the UK police test;
/// - 4: 8.5, 9.0, 9.5... (a watch app has it from 0.0.9);
/// - 5: the UK police test on the College's printed times
///   ([`POLICE_DOC`], a watch app has it from 0.0.24).
///
/// A preset keeps its index for good (results, logs and the watch's
/// settings have it): a new one goes on the end, and the phone says how
/// many it knows ([`PRESETS`]) in every `beeptest-sync`.
pub const PROGRESSIONS: [Option<[f64; 2]>; 6] = [
    Some([8.0, 9.0]),
    Some([8.0, 8.5]),
    Some([8.5, 9.5]),
    None,
    Some([8.5, 9.0]),
    None,
];

/// The standard speeds: preset 0's.
const STANDARD_PAIR: [f64; 2] = [8.0, 9.0];

/// How many presets there are (0 to 5): what the phone's `beeptest-sync`
/// says it knows (`presets`), and what a watch app from 0.0.9 says it has.
pub const PRESETS: u32 = PROGRESSIONS.len() as u32;

/// The presets a watch app had before it said how many it has: 0 to 2 (and
/// with `police` `"1"`, 0.0.8's, the police test too: [`watch_presets`]).
pub const CLASSIC_PRESETS: u32 = 3;

/// The presets in the order the phone's Settings and the watch's Speeds
/// menu show them: by their speeds, not their index. 8, 9 / 8, 8.5 /
/// 8.5, 9 / 8.5, 9.5, then the police test, on the recording's times then
/// the printed ones (the phone shows the two as one chip and a switch;
/// then, on the phone, Custom).
pub const SHOWN: [u32; 6] = [0, 1, 4, 2, POLICE, POLICE_DOC];

/// The speeds of preset `i`, if it is one of speeds.
fn pair(i: u32) -> Option<[f64; 2]> {
    PROGRESSIONS.get(i as usize).copied().flatten()
}

/// The levels in every table but the police test's.
pub const LEVELS: u32 = 21;

/// The UK police 15 m multi-stage fitness test (the "police bleep test"):
/// preset 3 (`lib.js` `POLICE`), `"3"` as text, `3` as JSON. A watch app
/// has it from 0.0.8 (its `state` says `police` `"1"`).
pub const POLICE: u32 = 3;

/// The same test on the College of Policing's printed times
/// ([`POLICE_DOC_TABLE`]): preset 5 (`lib.js` `POLICE_DOC`). A watch app
/// has it from 0.0.24 (its `state` says `presets` `"6"`).
pub const POLICE_DOC: u32 = 5;

/// The police test's course, metres: it's always run on 15 m.
pub const POLICE_COURSE: u32 = 15;

/// The police test, levels 1 to 17: the shuttles in each, and the seconds
/// each of them takes (`lib.js` `POLICE_T`), timed from the College of
/// Policing's own recording ("JRFT MSSR test_01.mp3"): each level's time
/// between the double beeps around it, over its shuttles. 5.4 (35 shuttles,
/// 525 m, 3:36) is the standard for officers. The College's printed
/// table (levels 1 to 5 only) rounds these, and its 5.6 for level 4 is the
/// recording's 5.75. The one place on the phone they are: a change goes in
/// `lib.js` too, then `node tests/fixtures/beeplog/make.js` makes the
/// fixtures the tests hold this to.
pub const POLICE_TABLE: [(u32, f64); 17] = [
    (7, 6.826),
    (8, 6.429),
    (8, 6.075),
    (8, 5.752),
    (9, 5.47),
    (9, 5.213),
    (10, 4.976),
    (10, 4.757),
    (10, 4.561),
    (11, 4.377),
    (11, 4.21),
    (12, 4.049),
    (12, 3.907),
    (13, 3.777),
    (13, 3.648),
    (13, 3.534),
    (14, 3.42),
];

/// The police test on the College's printed times ([`POLICE_DOC`]): its
/// table for levels 1 to 5 (*Implementation guidance for fitness testing*,
/// August 2021, page 9: 6.9, 6.4, 6.1, 5.6, 5.5 s), which goes no further,
/// then [`POLICE_TABLE`]'s (`lib.js` `POLICE_DT`). 5.4 is at 215.1 s, 3:35.
pub const POLICE_DOC_TABLE: [(u32, f64); 17] = {
    let mut t = POLICE_TABLE;
    let printed = [6.9, 6.4, 6.1, 5.6, 5.5];
    let mut i = 0;
    while i < printed.len() {
        t[i].1 = printed[i];
        i += 1;
    }
    t
};

/// The police table of `p`: the recording's, or the printed one's.
fn police_table(p: Prog) -> &'static [(u32, f64); 17] {
    if p.base() == Prog::POLICE_DOC {
        &POLICE_DOC_TABLE
    } else {
        &POLICE_TABLE
    }
}

/// The police test's standard for officers: 5.4.
pub const POLICE_STANDARD: (u32, u32) = (5, 4);

/// The range of a custom progression's starting speed (km/h at level 1)
/// and its increase per level (km/h), as the watch takes them.
pub const START_RANGE: (f64, f64) = (3.0, 25.0);
pub const INC_RANGE: (f64, f64) = (0.0, 5.0);

/// Whether `p` is a preset: an index into [`PROGRESSIONS`].
pub fn is_progression(p: u32) -> bool {
    p < PRESETS
}

/// A speed progression: one of the watch's presets ([`PROGRESSIONS`], by
/// index, or the police test, [`POLICE`]), custom speeds: `start` km/h
/// at level 1 and `inc` km/h more each level after (`start + inc * (l -
/// 1)`), each rounded to 2 decimals, or a custom table ([`Table`]: each
/// level its own speed and shuttles, made in the Levels pop-up), or any of
/// those alternating levels ([`Alternating`]).
///
/// It travels in two forms:
///
/// - as text ([`Prog::text`], [`Prog::parse_text`]) in the watch's `state`
///   and `live` events and the fifth field of a log's `start` line: a
///   preset is its index (`"0"`), a custom one `<start>+<inc>` with
///   JavaScript's `String(n)` numbers (`"8.5+0.25"`, `"10+0"`), a table
///   `t` and its levels (`"t8.5x7;9x8"`, [`Table::text`]), alternating
///   levels `a<back>x<percent>:` and the speeds' own (`"a2x50:0"`);
/// - as JSON ([`Prog::json`], [`Prog::from_json`]) in the phone's
///   `beeptest-set` and `beeptest-start` lines, history entries and the
///   store: a number, `[start, inc]`, or a table's text or alternating
///   levels' as a string.
///
/// Made through [`Prog::preset`], [`Prog::custom`], [`Table::new`] or one
/// of the parsers, a `Prog` is always valid (a preset that exists, finite
/// custom speeds in range, a table in range), so it is `Eq` and `Ord`
/// (presets first, in the order they're shown, [`SHOWN`], then custom ones
/// by start and increase, then tables, then alternating ones by their
/// speeds), and can key a map. It is `Copy`: a
/// table is kept in place, at most 21 levels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Prog {
    /// An index into [`PROGRESSIONS`], or [`POLICE`].
    Preset(u32),
    /// Custom speeds, km/h.
    Custom { start: f64, inc: f64 },
    /// A custom table.
    Table(Table),
    /// Alternating levels on one of the others.
    Alternating(Alternating),
    /// Interval training, which has no speeds.
    Intervals(Intervals),
}

impl Eq for Prog {}

/// How a test alternates levels (Chris, 28 Dec): after each new level from
/// level 2 up, but the last, it steps back to the level [`Alt::back`] below
/// it (never below level 1) for [`Alt::pct`] percent of that level's
/// shuttles ([`Alt::shuttles`]), then goes on to the next new level: with 2,
/// levels 1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4... Only the new levels score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Alt {
    /// Levels back, 1 to 20.
    pub back: u8,
    /// How much of the level it's back to is run, percent, 1 to 200 (twice
    /// its shuttles).
    pub pct: u8,
}

impl Default for Alt {
    /// Two levels back, for all of one.
    fn default() -> Alt {
        Alt { back: 2, pct: 100 }
    }
}

impl Alt {
    pub const BACK: (u8, u8) = (1, 20);
    pub const PCT: (u8, u8) = (1, 200);
    /// The longest step back a watch app takes that says `alt` but not how
    /// long (`altmax`): 0.0.27 to 0.0.31.
    pub const PCT_AT_FIRST: u8 = 100;

    /// `None` out of range.
    pub fn new(back: u8, pct: u8) -> Option<Alt> {
        let ok =
            (Alt::BACK.0..=Alt::BACK.1).contains(&back) && (Alt::PCT.0..=Alt::PCT.1).contains(&pct);
        ok.then_some(Alt { back, pct })
    }

    /// `"2x50"`, as in a progression's text and the settings.
    pub fn text(self) -> String {
        format!("{}x{}", self.back, self.pct)
    }

    /// Reads [`Alt::text`], only as it writes it.
    pub fn parse(s: &str) -> Option<Alt> {
        let (back, pct) = s.split_once('x')?;
        Alt::new(back.parse().ok()?, pct.parse().ok()?).filter(|a| a.text() == s)
    }

    /// The level it steps back to after `level`.
    pub fn level(self, level: u32) -> u32 {
        level.saturating_sub(u32::from(self.back)).max(1)
    }

    /// The shuttles of a step back to a level of `n`: its percentage to the
    /// nearest whole one, a half up, and one at the least.
    pub fn shuttles(self, n: u32) -> u32 {
        ((n * u32::from(self.pct) + 50) / 100).max(1)
    }

    /// "2 back, 50%".
    pub fn words(self) -> String {
        format!("{} back, {}%", self.back, self.pct)
    }
}

/// Interval training (Chris, 2 Jan): hard parts and recoveries by the
/// clock, with no speeds and no course (so no distance). It goes through
/// everything a beep test does as one whose levels are the intervals, each
/// of two "shuttles" as long as they say: 0 is the hard part, 1 the
/// recovery. It isn't over at the last one planned: another follows, and
/// another, until it's stopped ([`Intervals::most`] at the latest). A
/// warm-up before the first is level 0, of one "shuttle".
///
/// As text and JSON it's `"i<sets>x<work>x<rest>"`, `"i4x240x180"`, and
/// with a warm-up its length after that, `"i4x240x180x600"`
/// (`lib.js` `parseI`); a watch app has it from 0.0.37 (its `state` says
/// `iv` `"1"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Intervals {
    /// How many are planned.
    pub sets: u8,
    /// How long each hard part is, s.
    pub work: u16,
    /// How long the recovery after it is, s.
    pub rest: u16,
    /// How long the warm-up before the first is, s; 0 for none.
    pub warm: u16,
}

impl Default for Intervals {
    /// 4 x 4 minutes, with 3 minutes between, after a 10 minute warm-up.
    fn default() -> Intervals {
        Intervals {
            sets: 4,
            work: 240,
            rest: 180,
            warm: 600,
        }
    }
}

impl Intervals {
    pub const SETS: (u8, u8) = (1, 20);
    pub const WORK: (u16, u16) = (30, 1200);
    pub const REST: (u16, u16) = (30, 600);
    /// (Or none, 0.)
    pub const WARM: (u16, u16) = (60, 1800);
    /// The longest session, planned or not, s.
    pub const LONGEST: u32 = 3 * 3600;

    /// With no warm-up. `None` out of range, or for a session over
    /// [`Intervals::LONGEST`].
    pub fn new(sets: u8, work: u16, rest: u16) -> Option<Intervals> {
        let iv = Intervals {
            sets,
            work,
            rest,
            warm: 0,
        };
        iv.with_warm(0)
    }

    /// The same after a warm-up of `warm` s (0 for none); `None` as
    /// [`Intervals::new`].
    pub fn with_warm(self, warm: u16) -> Option<Intervals> {
        let iv = Intervals { warm, ..self };
        let Intervals {
            sets, work, rest, ..
        } = iv;
        let ok = (Intervals::SETS.0..=Intervals::SETS.1).contains(&sets)
            && (Intervals::WORK.0..=Intervals::WORK.1).contains(&work)
            && (Intervals::REST.0..=Intervals::REST.1).contains(&rest)
            && (warm == 0 || (Intervals::WARM.0..=Intervals::WARM.1).contains(&warm))
            // (With the last one's recovery, as the watch counts it.)
            && iv.planned() + u32::from(rest) <= Intervals::LONGEST;
        ok.then_some(iv)
    }

    /// One and its recovery, s.
    pub fn each(self) -> u32 {
        u32::from(self.work) + u32::from(self.rest)
    }

    /// The warm-up and the intervals planned, s: to the end of the last
    /// one's hard part, with no recovery after it (Chris, 2 Jan).
    pub fn planned(self) -> u32 {
        let all = u32::from(self.warm) + u32::from(self.sets) * self.each();
        all.saturating_sub(self.rest.into())
    }

    /// The interval that part `shuttle` of interval `level` belongs to: its
    /// own, but from the last one planned on a recovery is the next one's,
    /// an extra one's.
    pub fn of_part(self, level: u32, shuttle: u32) -> u32 {
        level + u32::from(shuttle == 1 && level >= u32::from(self.sets))
    }

    /// The most it goes on to (99 at most).
    pub fn most(self) -> u32 {
        let left = Intervals::LONGEST.saturating_sub(self.warm.into());
        (left / self.each().max(1)).min(99)
    }

    /// How long the hard part (0) or the recovery (1) of an interval is, s.
    pub fn part(self, shuttle: u32) -> u16 {
        if shuttle == 0 { self.work } else { self.rest }
    }

    /// `"i4x240x180"`, `"i4x240x180x600"`.
    pub fn text(self) -> String {
        let warm = match self.warm {
            0 => String::new(),
            s => format!("x{s}"),
        };
        format!("i{}x{}x{}{warm}", self.sets, self.work, self.rest)
    }

    /// Reads [`Intervals::text`], only as it writes it.
    pub fn parse(s: &str) -> Option<Intervals> {
        let mut n = s.strip_prefix('i')?.split('x');
        let iv = Intervals::new(
            n.next()?.parse().ok()?,
            n.next()?.parse().ok()?,
            n.next()?.parse().ok()?,
        )?;
        let iv = iv.with_warm(n.next().map_or(Ok(0), str::parse).ok()?)?;
        (iv.text() == s).then_some(iv)
    }

    /// "4 × 4:00 hard, 3:00 recovery", and with a warm-up ", 10:00
    /// warm-up".
    pub fn words(self) -> String {
        let t = |s: u16| format!("{}:{:02}", s / 60, s % 60);
        let warm = match self.warm {
            0 => String::new(),
            s => format!(", {} warm-up", t(s)),
        };
        format!(
            "{} × {} hard, {} recovery{warm}",
            self.sets,
            t(self.work),
            t(self.rest)
        )
    }

    /// The intervals run to the end of their hard part, by a result's score.
    pub fn done(score: Score) -> u32 {
        score.level.saturating_sub(1) + u32::from(score.level > 0 && score.shuttle > 0)
    }
}

/// Alternating levels ([`Alt`]) on speeds of their own: what
/// [`Prog::with_alt`] makes, and [`Prog::base`] and [`Prog::alt`] take apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alternating {
    alt: Alt,
    on: Base,
}

/// The speeds alternating levels run on: every other [`Prog`].
#[derive(Debug, Clone, Copy, PartialEq)]
enum Base {
    Preset(u32),
    Custom { start: f64, inc: f64 },
    Table(Table),
}

impl Ord for Prog {
    fn cmp(&self, other: &Self) -> Ordering {
        // A preset by where it's shown (one that isn't, after), then its
        // index.
        let rank = |i: u32| SHOWN.iter().position(|&s| s == i).unwrap_or(usize::MAX);
        let kind = |p: &Prog| match p {
            Prog::Preset(_) => 0,
            Prog::Custom { .. } => 1,
            Prog::Table(_) => 2,
            Prog::Alternating(_) => 3,
            Prog::Intervals(_) => 4,
        };
        match (self, other) {
            (Prog::Alternating(a), Prog::Alternating(b)) => {
                self.base().cmp(&other.base()).then(a.alt.cmp(&b.alt))
            }
            (Prog::Preset(a), Prog::Preset(b)) => rank(*a).cmp(&rank(*b)).then(a.cmp(b)),
            (Prog::Custom { start: a, inc: b }, Prog::Custom { start: c, inc: d }) => {
                a.total_cmp(c).then(b.total_cmp(d))
            }
            (Prog::Table(a), Prog::Table(b)) => a.cmp(b),
            (Prog::Intervals(a), Prog::Intervals(b)) => a.cmp(b),
            (a, b) => kind(a).cmp(&kind(b)),
        }
    }
}

impl PartialOrd for Prog {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Default for Prog {
    fn default() -> Prog {
        Prog::STANDARD
    }
}

/// `n` rounded to 2 decimals as JavaScript's `Math.round(n * 100) / 100`
/// does for the positive numbers a progression has.
fn round2(n: f64) -> f64 {
    (n * 100.0 + 0.5).floor() / 100.0
}

/// A plain decimal as the watch writes one: digits, then maybe a point and
/// digits (no sign, exponent or space).
fn decimal(s: &str) -> Option<f64> {
    let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
    let digits = |d: &str| !d.is_empty() && d.len() <= 10 && d.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(part) {
        return None;
    }
    s.parse().ok()
}

impl Prog {
    /// The standard speeds, 8.0, 9.0, 9.5...: preset 0.
    pub const STANDARD: Prog = Prog::Preset(0);

    /// The UK police 15 m test: preset [`POLICE`].
    pub const POLICE: Prog = Prog::Preset(POLICE);

    /// The UK police 15 m test on the College's printed times: preset
    /// [`POLICE_DOC`].
    pub const POLICE_DOC: Prog = Prog::Preset(POLICE_DOC);

    /// Preset `i`, if there is one.
    pub fn preset(i: u32) -> Option<Prog> {
        is_progression(i).then_some(Prog::Preset(i))
    }

    /// Custom speeds: `start` km/h at level 1 (3 to 25) and `inc` km/h more
    /// a level (0 to 5), each rounded to 2 decimals first. `None` out of
    /// range, or for a number that isn't finite.
    pub fn custom(start: f64, inc: f64) -> Option<Prog> {
        if !start.is_finite() || !inc.is_finite() {
            return None;
        }
        let (start, inc) = (round2(start), round2(inc));
        let ok = (START_RANGE.0..=START_RANGE.1).contains(&start)
            && (INC_RANGE.0..=INC_RANGE.1).contains(&inc);
        // -0.0 rounds to 0.0, which writes as "0".
        ok.then_some(Prog::Custom {
            start,
            inc: inc + 0.0,
        })
    }

    /// The speeds it runs on: alternating levels' own, else itself.
    pub fn base(self) -> Prog {
        match self {
            Prog::Alternating(a) => match a.on {
                Base::Preset(i) => Prog::Preset(i),
                Base::Custom { start, inc } => Prog::Custom { start, inc },
                Base::Table(t) => Prog::Table(t),
            },
            p => p,
        }
    }

    /// The intervals, if it is interval training.
    pub fn intervals(self) -> Option<Intervals> {
        match self {
            Prog::Intervals(iv) => Some(iv),
            _ => None,
        }
    }

    /// How it alternates levels, if it does.
    pub fn alt(self) -> Option<Alt> {
        match self {
            Prog::Alternating(a) => Some(a.alt),
            _ => None,
        }
    }

    /// Its speeds alternating levels as `alt`, or not alternating.
    /// (Intervals have none to alternate.)
    pub fn with_alt(self, alt: Option<Alt>) -> Prog {
        let base = self.base();
        let Some(alt) = alt else {
            return base;
        };
        let on = match base {
            Prog::Preset(i) => Base::Preset(i),
            Prog::Custom { start, inc } => Base::Custom { start, inc },
            Prog::Table(t) => Base::Table(t),
            Prog::Alternating(a) => a.on,
            Prog::Intervals(_) => return base,
        };
        Prog::Alternating(Alternating { alt, on })
    }

    /// Whether it is one the watch can run: a preset that exists, or custom
    /// speeds in range, rounded to 2 decimals.
    pub fn is_valid(self) -> bool {
        match self {
            Prog::Alternating(a) => {
                Alt::new(a.alt.back, a.alt.pct).is_some() && self.base().is_valid()
            }
            Prog::Preset(i) => is_progression(i),
            Prog::Custom { start, inc } => Prog::custom(start, inc) == Some(self),
            Prog::Table(t) => Table::parse(&t.text()) == Some(t),
            Prog::Intervals(iv) => Intervals::new(iv.sets, iv.work, iv.rest).is_some(),
        }
    }

    /// Whether it is custom speeds, `[start, inc]` (a watch app without the
    /// live link, from before 0.0.7, has only the presets). Not a table.
    pub fn is_custom(self) -> bool {
        matches!(self.base(), Prog::Custom { .. })
    }

    /// Whether it is a custom table (a watch app has them from 0.0.10: its
    /// `state` says `table` `"1"`).
    pub fn is_table(self) -> bool {
        matches!(self.base(), Prog::Table(_))
    }

    /// Whether it is one set on the phone, custom speeds or a table:
    /// Settings' Custom.
    pub fn is_own(self) -> bool {
        self.is_custom() || self.is_table()
    }

    /// Whether it is the UK police test, on either timing (a watch app
    /// has it from 0.0.8, on the printed times from 0.0.24), alternating
    /// levels or not.
    pub fn is_police(self) -> bool {
        matches!(self.base(), Prog::Preset(POLICE | POLICE_DOC))
    }

    /// The text form: `"0"`, `"8.5+0.25"`, `"t8.5x7;9x8"`, `"a2x50:0"`,
    /// `"i4x240x180"`.
    pub fn text(self) -> String {
        match self {
            Prog::Alternating(a) => format!("a{}:{}", a.alt.text(), self.base().text()),
            Prog::Preset(i) => i.to_string(),
            Prog::Custom { start, inc } => format!(
                "{}+{}",
                crate::beeplog::js_number(start),
                crate::beeplog::js_number(inc)
            ),
            Prog::Table(t) => t.text(),
            Prog::Intervals(iv) => iv.text(),
        }
    }

    /// Reads the text form: exactly a preset's index (`"0"` to `"4"`, one
    /// digit), `<start>+<inc>` with plain decimals (digits, maybe a
    /// point and digits) in range, or a table in its canonical form
    /// ([`Table::parse`]), or `a<back>x<percent>:` and one of those, only as
    /// [`Prog::text`] writes it, or intervals ([`Intervals::parse`]).
    /// Anything else is `None`.
    pub fn parse_text(s: &str) -> Option<Prog> {
        match s.as_bytes() {
            [b'a', rest @ ..] if !rest.starts_with(b"a") => {
                let (alt, base) = s[1..].split_once(':')?;
                if base.starts_with(['a', 'i']) {
                    return None;
                }
                let p = Prog::parse_text(base)?.with_alt(Some(Alt::parse(alt)?));
                (p.text() == s).then_some(p)
            }
            [d] if d.is_ascii_digit() => Prog::preset(u32::from(d - b'0')),
            [b't', ..] => Table::parse(s).map(Prog::Table),
            [b'i', ..] => Intervals::parse(s).map(Prog::Intervals),
            _ => {
                let (a, b) = s.split_once('+')?;
                Prog::custom(decimal(a)?, decimal(b)?)
            }
        }
    }

    /// The JSON form, as the phone writes it in a line: `0`, `[8.5,0.25]`
    /// (JavaScript's `JSON.stringify`, so `8`, not `8.0`), `"t8.5x7;9x8"`
    /// (a table's text has nothing a JSON string escapes).
    pub fn json_text(self) -> String {
        match self {
            Prog::Preset(i) => i.to_string(),
            Prog::Custom { start, inc } => format!(
                "[{},{}]",
                crate::beeplog::js_number(start),
                crate::beeplog::js_number(inc)
            ),
            Prog::Table(_) | Prog::Alternating(_) | Prog::Intervals(_) => {
                format!("\"{}\"", self.text())
            }
        }
    }

    /// The JSON form as a value, for the phone's own files.
    pub fn json(self) -> Value {
        match self {
            Prog::Preset(i) => Value::from(i),
            Prog::Custom { start, inc } => Value::from(vec![start, inc]),
            Prog::Table(_) | Prog::Alternating(_) | Prog::Intervals(_) => Value::from(self.text()),
        }
    }

    /// Reads the JSON form: a whole number that is a preset's index (`1`,
    /// `1.0`; not `1.5`, `"1"` or `-1`), `[start, inc]`, two numbers in
    /// range, or a string that is a table's canonical text or alternating
    /// levels' or intervals'. Anything else is `None`.
    pub fn from_json(v: &Value) -> Option<Prog> {
        match v {
            Value::Number(n) => {
                let n = n.as_f64()?;
                (n.fract() == 0.0 && (0.0..1e9).contains(&n))
                    .then(|| Prog::preset(n as u32))
                    .flatten()
            }
            Value::Array(a) if a.len() == 2 => Prog::custom(a[0].as_f64()?, a[1].as_f64()?),
            Value::String(s) if s.starts_with(['t', 'a', 'i']) => Prog::parse_text(s),
            _ => None,
        }
    }

    /// How the watch's Mode menu says it: a preset's first two speeds,
    /// "8, 8.5"; the police test, "Police 15m"; custom speeds as their
    /// start and increase, "8.5 +0.25"; a table, "Table"; alternating
    /// levels, their speeds.
    pub fn short(self) -> String {
        match self {
            Prog::Alternating(_) => self.base().short(),
            Prog::Preset(POLICE) => "Police 15m".into(),
            Prog::Preset(POLICE_DOC) => "Police doc".into(),
            Prog::Preset(i) => {
                let [a, b] = pair(i).unwrap_or(STANDARD_PAIR);
                format!("{a}, {b}")
            }
            Prog::Custom { start, inc } => format!(
                "{} +{}",
                crate::beeplog::js_number(start),
                crate::beeplog::js_number(inc)
            ),
            Prog::Table(_) => "Table".into(),
            Prog::Intervals(_) => "Intervals".into(),
        }
    }
}

impl fmt::Display for Prog {
    /// The text form ([`Prog::text`]).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

/// The most levels a custom table has.
pub const TABLE_LEVELS: u32 = 21;
/// A custom table level's speed, km/h (at most 2 decimals), and shuttles.
pub const TABLE_SPEEDS: (f64, f64) = (3.0, 25.0);
pub const TABLE_SHUTTLES: (u32, u32) = (1, 99);

/// A level of a table: its speed in hundredths of a km/h, and shuttles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Step {
    cs: u16,
    n: u8,
}

/// A custom table: 1 to [`TABLE_LEVELS`] levels, each a speed in km/h
/// ([`TABLE_SPEEDS`], at most 2 decimals) and a number of shuttles
/// ([`TABLE_SHUTTLES`]). A shuttle of a level takes `m * 3.6 / speed`
/// seconds on an `m` metre course, as every other progression's; the
/// table's shuttles are the same on every course.
///
/// Its text ([`Table::text`]) is `t` and the levels joined with `;`, each
/// `<speed>x<shuttles>`, the speed as JavaScript's `String(n)`:
/// `"t8.5x7;9x8;9.5x8"`. The same string everywhere a progression goes:
/// the watch's `state` and `live`, a log's `start` line, and as a JSON
/// string in the phone's lines, history entries and files.
///
/// Kept in place (no allocation) so a [`Prog`] stays `Copy`; the levels
/// past its length are always zero, so `Eq` is the levels'.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Table {
    len: u8,
    steps: [Step; TABLE_LEVELS as usize],
}

impl fmt::Debug for Table {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Table({})", self.text())
    }
}

impl Ord for Table {
    /// By the levels, level 1 first: speed, then shuttles.
    fn cmp(&self, other: &Self) -> Ordering {
        self.steps().cmp(other.steps())
    }
}

impl PartialOrd for Table {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Table {
    /// A table of `levels`, level 1 first: (speed km/h, shuttles). Each
    /// speed is rounded to 2 decimals first. `None` for no levels, more
    /// than [`TABLE_LEVELS`], or a speed or shuttles out of range.
    pub fn new(levels: &[(f64, u32)]) -> Option<Table> {
        if levels.is_empty() || levels.len() > TABLE_LEVELS as usize {
            return None;
        }
        let mut t = Table {
            len: levels.len() as u8,
            steps: [Step::default(); TABLE_LEVELS as usize],
        };
        for (step, &(speed, n)) in t.steps.iter_mut().zip(levels) {
            if !speed.is_finite() {
                return None;
            }
            let v = round2(speed);
            let ok = (TABLE_SPEEDS.0..=TABLE_SPEEDS.1).contains(&v)
                && (TABLE_SHUTTLES.0..=TABLE_SHUTTLES.1).contains(&n);
            if !ok {
                return None;
            }
            *step = Step {
                cs: (v * 100.0).round() as u16,
                n: n as u8,
            };
        }
        Some(t)
    }

    fn steps(&self) -> &[Step] {
        &self.steps[..usize::from(self.len)]
    }

    /// How many levels it has (1 to 21).
    pub fn levels(&self) -> u32 {
        u32::from(self.len)
    }

    /// Its levels, level 1 first: (speed km/h, shuttles).
    pub fn iter(&self) -> impl Iterator<Item = (f64, u32)> + '_ {
        self.steps()
            .iter()
            .map(|s| (f64::from(s.cs) / 100.0, u32::from(s.n)))
    }

    /// The speed of `level` (1 up), km/h: the same double as JavaScript's
    /// for its text (the hundredths over 100, correctly rounded either
    /// way). NaN for a level it hasn't got.
    pub fn speed(&self, level: u32) -> f64 {
        self.step(level)
            .map_or(f64::NAN, |s| f64::from(s.cs) / 100.0)
    }

    /// The shuttles in `level` (1 up); 0 for one it hasn't got.
    pub fn shuttles(&self, level: u32) -> u32 {
        self.step(level).map_or(0, |s| u32::from(s.n))
    }

    fn step(&self, level: u32) -> Option<&Step> {
        (level as usize)
            .checked_sub(1)
            .and_then(|i| self.steps().get(i))
    }

    /// The text form: `"t8.5x7;9x8;9.5x8"`.
    pub fn text(&self) -> String {
        let levels: Vec<String> = self
            .iter()
            .map(|(v, n)| format!("{}x{n}", crate::beeplog::js_number(v)))
            .collect();
        format!("t{}", levels.join(";"))
    }

    /// Reads the text form, only as [`Table::text`] writes it (canonical):
    /// anything that doesn't print back to itself (`"t8.50x7"`, `"t8.5x07"`,
    /// a trailing `;`, a speed or shuttles out of range, more than 21
    /// levels) is `None`.
    pub fn parse(s: &str) -> Option<Table> {
        let body = s.strip_prefix('t')?;
        if body.is_empty() || s.len() > 256 {
            return None;
        }
        let mut levels = Vec::new();
        for part in body.split(';') {
            let (v, n) = part.split_once('x')?;
            let v = decimal(v)?;
            if n.is_empty() || n.len() > 2 || !n.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            levels.push((v, n.parse().ok()?));
        }
        Table::new(&levels).filter(|t| t.text() == s)
    }

    /// Level `level` (1 up) set to `speed` and `shuttles`, or with
    /// `level` one past the last, them added after it. `None` when that
    /// isn't a table (out of range, or past 21 levels).
    pub fn with_level(&self, level: u32, speed: f64, shuttles: u32) -> Option<Table> {
        let mut levels: Vec<(f64, u32)> = self.iter().collect();
        match (level as usize).checked_sub(1) {
            Some(i) if i < levels.len() => levels[i] = (speed, shuttles),
            Some(i) if i == levels.len() => levels.push((speed, shuttles)),
            _ => return None,
        }
        Table::new(&levels)
    }

    /// The table without its last level; `None` when it has only one.
    pub fn without_last(&self) -> Option<Table> {
        let levels: Vec<(f64, u32)> = self.iter().collect();
        Table::new(&levels[..levels.len() - 1])
    }

    /// The level that Add a level puts after the last on an `m` metre
    /// course: the last's speed plus the last step (the last speed less
    /// the one before; 0.5 km/h with one level), kept to
    /// [`TABLE_SPEEDS`], and the shuttles by the one-minute rule (the
    /// fewest that last over a minute, as every table but the published
    /// ones). `None` with 21 levels already.
    pub fn next_level(&self, m: u32) -> Option<(f64, u32)> {
        if self.levels() >= TABLE_LEVELS {
            return None;
        }
        let last = self.speed(self.levels());
        let step = if self.levels() > 1 {
            last - self.speed(self.levels() - 1)
        } else {
            0.5
        };
        let v = round2(last + step).clamp(TABLE_SPEEDS.0, TABLE_SPEEDS.1);
        Some((v, minute_rule(course(m), v)))
    }

    /// The table that starts as exactly the levels progression `p` has on
    /// an `m` metre course (the same speeds, to their 2 decimals, and the
    /// same shuttles), so nothing moves when an edit makes custom speeds a
    /// table; `p` itself when it's one. A level faster than a table can
    /// be (25 km/h, which custom speeds can pass by level 21) is left out,
    /// and so is every one after it.
    pub fn of(m: u32, p: Prog) -> Table {
        let p = p.base();
        if let Prog::Table(t) = p {
            return t;
        }
        let m = course_for(m, p);
        let tab = shuttles(m, p);
        let levels: Vec<(f64, u32)> = (1..)
            .zip(&tab)
            .map(|(l, &n)| (round2(speed(l, p)), n.min(TABLE_SHUTTLES.1)))
            .take_while(|&(v, _)| (TABLE_SPEEDS.0..=TABLE_SPEEDS.1).contains(&v))
            .collect();
        // (Level 1 of every progression is in range: custom speeds start
        // at 3 to 25 km/h.)
        Table::new(&levels).unwrap_or_else(|| Table::new(&[(8.5, 8)]).expect("a table"))
    }
}

/// The fewest shuttles at `speed` km/h on an `m` metre course that last
/// over a minute (`Math.floor(60 / shuttleTime) + 1`), kept to
/// [`TABLE_SHUTTLES`].
pub fn minute_rule(m: u32, speed: f64) -> u32 {
    let each = f64::from(m) * 3.6 / speed;
    ((60.0 / each).floor() as u32 + 1).clamp(TABLE_SHUTTLES.0, TABLE_SHUTTLES.1)
}

/// Whether a watch app from before the live link (0.0.7) can run a test on
/// an `m` metre course with progression `p`: 15 or 20 m, on one of the
/// first three presets (not the police test, which came with 0.0.8, or 8.5,
/// 9.0, 9.5..., with 0.0.9).
pub fn is_classic(m: u32, p: Prog) -> bool {
    COURSES.contains(&m) && matches!(p, Prog::Preset(i) if i < CLASSIC_PRESETS)
}

/// How many presets a watch app has, from its `state`: its `presets` (from
/// 0.0.9), else 4 with `police` `"1"` (0.0.8), else [`CLASSIC_PRESETS`].
pub fn watch_presets(presets: Option<u32>, police: bool) -> u32 {
    presets.unwrap_or(if police { POLICE + 1 } else { CLASSIC_PRESETS })
}

/// What a watch app can run, from its last `state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Can {
    /// The live link (`live` `"1"`, 0.0.7 on): any course, custom speeds.
    pub live: bool,
    /// How many presets it has ([`watch_presets`]: the police test from
    /// 0.0.8, 8.5, 9.0, 9.5... from 0.0.9).
    pub presets: u32,
    /// Custom tables (`table` `"1"`, 0.0.10 on).
    pub table: bool,
    /// Alternating levels: the longest step back, percent (`alt` `"1"`,
    /// 0.0.27 on, and `altmax`, 0.0.32 on); 0 for none.
    pub alt: u8,
    /// Interval training (`iv` `"1"`, 0.0.37 on).
    pub iv: bool,
}

/// Whether a watch app that can do `can` can run a test on an `m` metre
/// course with progression `p`. Every preset past the first three came
/// after the live link, and tables after them.
pub fn watch_takes(m: u32, p: Prog, can: Can) -> bool {
    match p {
        Prog::Preset(i) if i >= CLASSIC_PRESETS => i < can.presets,
        Prog::Table(_) => can.table,
        Prog::Intervals(_) => can.iv,
        Prog::Alternating(a) => a.alt.pct <= can.alt && watch_takes(m, p.base(), can),
        _ => can.live || is_classic(m, p),
    }
}

/// Shuttles per level on the standard 20 m test (Leger / UK beep test),
/// levels 1 to 21: `lib.js` `TESTS[20]`.
pub const SHUTTLES_20: [u32; 21] = [
    7, 8, 8, 9, 9, 10, 10, 11, 11, 11, 12, 12, 13, 13, 13, 14, 14, 15, 15, 16, 16,
];

/// Shuttles per level on the 15 m version (FitnessGram 15 m PACER lap
/// counts): `lib.js` `TESTS[15]`.
pub const SHUTTLES_15: [u32; 21] = [
    9, 10, 11, 12, 12, 13, 13, 14, 14, 15, 15, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21,
];

/// A course the tables can take: `m`, or 20 for one that isn't a course
/// (a hand-edited file, say).
fn course(m: u32) -> u32 {
    if is_course(m) { m } else { 20 }
}

/// The course a test set to `m` metres with progression `p` runs on, as
/// `lib.js` `courseFor(m, p)`: 15 m for the police test, else `m` (20 for
/// one that isn't a course).
pub fn course_for(m: u32, p: Prog) -> u32 {
    if p.is_police() {
        POLICE_COURSE
    } else {
        course(m)
    }
}

/// How many levels a test with progression `p` has: 17 for the police
/// test, a table's own, the most intervals, [`LEVELS`] for every other.
pub fn levels(p: Prog) -> u32 {
    match p.base() {
        Prog::Table(t) => t.levels(),
        Prog::Intervals(iv) => iv.most(),
        _ if p.is_police() => POLICE_TABLE.len() as u32,
        _ => LEVELS,
    }
}

/// The shuttles in each level for an `m` metre course and progression `p`,
/// level 1 first, as `lib.js` `shuttles(m, p)`: the police test's table,
/// the published tables for the standard progression on 20 or 15 m, a
/// custom table's own (on any course), and for everything else the fewest
/// shuttles that make a level last over a minute. A preset `lib.js`
/// hasn't got is the standard one. Alternating levels have their speeds'
/// (a step back runs fewer: [`stages`]).
pub fn shuttles(m: u32, p: Prog) -> Vec<u32> {
    let p = p.base();
    if p.is_police() {
        return POLICE_TABLE.iter().map(|&(n, _)| n).collect();
    }
    if let Prog::Table(t) = p {
        return t.iter().map(|(_, n)| n).collect();
    }
    if let Prog::Intervals(iv) = p {
        return vec![2; iv.most() as usize];
    }
    let m = course(m);
    // (A preset lib.js hasn't got is the standard one.)
    let standard = matches!(p, Prog::Preset(i) if i == 0 || pair(i).is_none());
    match m {
        20 if standard => SHUTTLES_20.to_vec(),
        15 if standard => SHUTTLES_15.to_vec(),
        _ => (1..=LEVELS)
            .map(|l| (60.0 / shuttle_time(m, l, p)).floor() as u32 + 1)
            .collect(),
    }
}

/// The running speed of `level` in progression `p`, km/h, as `lib.js`
/// `speed(l, p)`: for a preset the first speed at level 1, the second at
/// level 2, then 0.5 more a level (a preset it hasn't got is the standard
/// one: 8.0, 9.0, 9.5...); for custom speeds `start + inc * (level - 1)`;
/// for the police test 15 m in its table's time, `15 * 3.6 / seconds`;
/// for a custom table its level's (NaN for a level either hasn't got);
/// for intervals, which have none, 0.
pub fn speed(level: u32, p: Prog) -> f64 {
    match p {
        Prog::Alternating(_) => speed(level, p.base()),
        Prog::Preset(POLICE) | Prog::Preset(POLICE_DOC) => 15.0 * 3.6 / police_time(level, p),
        Prog::Preset(i) => {
            let s = pair(i).unwrap_or(STANDARD_PAIR);
            if level == 1 {
                s[0]
            } else {
                s[1] + 0.5 * (f64::from(level) - 2.0)
            }
        }
        Prog::Custom { start, inc } => start + inc * (f64::from(level) - 1.0),
        Prog::Table(t) => t.speed(level),
        Prog::Intervals(_) => 0.0,
    }
}

/// A speed as the phone shows it: one decimal ("8.0"), or two when it has
/// them ("8.75").
pub fn speed_text(v: f64) -> String {
    let v = round2(v);
    if ((v * 10.0).round() - v * 10.0).abs() < 1e-9 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// A speed `v` of progression `p` as the phone and the watch show it:
/// [`speed_text`], but one decimal for the police test's, which come from
/// its times ("7.8", as the watch's `toFixed(1)`).
pub fn speed_text_for(v: f64, p: Prog) -> String {
    if p.is_police() {
        format!("{v:.1}")
    } else {
        speed_text(v)
    }
}

/// The first speeds of progression `p`: "8.0, 8.5, 9.0... km/h" (as the
/// watch's `fmtSpeeds` for the presets; custom speeds with two decimals
/// where they have them, "8.5, 8.75, 9.0... km/h"), "UK police test"
/// (as the watch says it), or for a custom table "Custom table, 8.5, 9.0,
/// 9.5... km/h" (as the watch names it; all its speeds when it has three
/// or fewer, "Custom table, 10.0 km/h"). What a result's card and page say
/// when it ran on speeds other than the standard ones, and the Test page's
/// test. Alternating levels say so after their speeds: "8.0, 9.0, 9.5...
/// kmh · alternating (2 back, 50%)". Intervals, which have no speeds, say
/// what they are: "4 × 4:00 hard, 3:00 recovery".
pub fn speeds_text(p: Prog) -> String {
    if let Some(iv) = p.intervals() {
        return iv.words();
    }
    if let Some(alt) = p.alt() {
        return format!("{} · alternating ({})", speeds_text(p.base()), alt.words());
    }
    if p == Prog::POLICE_DOC {
        return "UK police test, printed times".into();
    }
    if p.is_police() {
        return "UK police test".into();
    }
    let n = levels(p);
    let s: Vec<String> = (1..=n.min(3)).map(|l| speed_text(speed(l, p))).collect();
    let more = if n > 3 { "..." } else { "" };
    match p {
        Prog::Table(_) => format!("Custom table, {}{more} kmh", s.join(", ")),
        _ => format!("{}{more} kmh", s.join(", ")),
    }
}

/// The seconds a shuttle of the police test's `level` takes, from its
/// table; NaN for a level it hasn't got.
fn police_time(level: u32, p: Prog) -> f64 {
    (level as usize)
        .checked_sub(1)
        .and_then(|i| police_table(p).get(i))
        .map_or(f64::NAN, |&(_, s)| s)
}

/// How long one shuttle of `level` takes on an `m` metre course in
/// progression `p`, seconds: `m * 3.6 / speed(level, p)`, or for the
/// police test its table's time, as `lib.js` `shuttleTime(m, l, p)`; an
/// interval's hard part.
pub fn shuttle_time(m: u32, level: u32, p: Prog) -> f64 {
    if let Some(iv) = p.intervals() {
        return f64::from(iv.work);
    }
    if p.is_police() {
        return police_time(level, p);
    }
    f64::from(m) * 3.6 / speed(level, p)
}

/// How long shuttle `shuttle` (0 up) of `level` takes: every one of a
/// level's the same, but for an interval's hard part and its recovery (and
/// level 0, the warm-up before them).
pub fn time_of(m: u32, level: u32, shuttle: u32, p: Prog) -> f64 {
    match p.intervals() {
        Some(iv) if level == 0 => f64::from(iv.warm),
        Some(iv) => f64::from(iv.part(shuttle)),
        None => shuttle_time(m, level, p),
    }
}

/// Standard gravity, m/s².
const G: f64 = 9.80665;

/// Air's density, kg/m³ (sea level, 15 °C).
const RHO: f64 = 1.225;
/// A runner's drag area, Cd × frontal area, m² (Pugh's runners: about
/// 0.5 m² of front, Cd about 0.8).
const CDA: f64 = 0.4;

/// What treadmill mode's incline adds for the air a runner on one doesn't
/// push through (with [`crate::link::TM_AIR`]), percent, at `v` m/s for a
/// runner of `kg`: the slope whose pull down it, `M g sin a`, is the drag
/// `½ ρ Cd A v²`. 0.2% at 8 km/h, 0.9% at 18.5 for 70 kg.
pub fn air(v: f64, kg: u32) -> f64 {
    100.0 * RHO * CDA * v * v / (2.0 * f64::from(kg.max(1)) * G)
}

/// Treadmill mode: the incline, percent, of `level` of a test on an `m`
/// metre course in progression `p` that takes the work of the turns, with
/// the treadmill setting's options `tm`, as `lib.js` `incline(m, l, p, f)`.
/// At each turn the runner speeds up again from a stop: the kinetic energy
/// `½ M v²` a shuttle. Climbing a shuttle's length `L` up a slope takes
/// `M g L sin a`, so the slope that takes as much has
/// `sin a = v² / (2 g L)` (the mass drops out); a treadmill's incline is
/// the grade, `100 tan a`. With [`crate::link::TM_BRAKE`] the stop counts
/// (its share, [`crate::link::tm_brake_pct`]),
/// too (the muscles take the energy then), twice the work; with
/// [`crate::link::TM_AIR`], the drag's slope ([`air`]) more. With a fixed incline in `tm`
/// ([`crate::link::tm_fixed`]), that at every level. Infinite past vertical; NaN for
/// a level the test hasn't got.
pub fn incline(m: u32, level: u32, p: Prog, tm: u32) -> f64 {
    if let Some(fixed) = crate::link::tm_fixed(tm) {
        // The same at every level the test has.
        return if speed(level, p).is_nan() {
            f64::NAN
        } else {
            f64::from(fixed) / 10.0
        };
    }
    let v = speed(level, p) / 3.6;
    let brake = 1.0 + f64::from(crate::link::tm_brake_pct(tm)) / 100.0;
    let x = brake * v * v / (2.0 * G * f64::from(course_for(m, p)));
    let air = if tm & crate::link::TM_AIR != 0 {
        air(v, crate::link::tm_kg(tm))
    } else {
        0.0
    };
    if x.is_nan() || x < 1.0 {
        100.0 * x / (1.0 - x * x).sqrt() + air
    } else {
        f64::INFINITY
    }
}

/// An incline as the phone and the watch show it: one decimal and a
/// percent sign, "1.3%"; "--%" for one no slope can give (braking at a
/// speed past what a short course allows: [`incline`] is infinite).
pub fn incline_text(v: f64) -> String {
    if v.is_finite() {
        format!("{v:.1}%")
    } else {
        "--%".into()
    }
}

/// A level as it's run: one after another ([`stages`]), a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    pub level: u32,
    /// The shuttles run in it: the level's, or in a step back part of them.
    pub shuttles: u32,
    /// A step back of alternating levels: the level run before it, the
    /// highest reached.
    pub back_from: Option<u32>,
}

/// The levels of a test on an `m` metre course in progression `p` in the
/// order they're run: 1, 2, 3... each once, or with alternating levels
/// ([`Alt`]) the steps back between them (`lib.js` `table`'s `q`); before
/// intervals their warm-up, level 0.
pub fn stages(m: u32, p: Prog) -> Vec<Stage> {
    let tab = shuttles(course_for(m, p), p);
    let last = tab.len() as u32;
    let mut out = Vec::with_capacity(2 * tab.len());
    if p.intervals().is_some_and(|iv| iv.warm > 0) {
        out.push(Stage {
            level: 0,
            shuttles: 1,
            back_from: None,
        });
    }
    for (level, &shuttles) in (1..).zip(&tab) {
        out.push(Stage {
            level,
            shuttles,
            back_from: None,
        });
        if let Some(alt) = p.alt().filter(|_| level > 1 && level < last) {
            let to = alt.level(level);
            out.push(Stage {
                level: to,
                shuttles: alt.shuttles(tab[to as usize - 1]),
                back_from: Some(level),
            });
        }
    }
    out
}

/// When each of the [`stages`] starts, seconds after the start of the test,
/// and how long it takes: the same sums as [`position`].
pub fn stage_spans(m: u32, p: Prog) -> Vec<(f64, f64)> {
    let m = course_for(m, p);
    let mut at = 0.0;
    stages(m, p)
        .iter()
        .map(|s| {
            let from = at;
            for i in 0..s.shuttles {
                at += time_of(m, s.level, i, p);
            }
            (from, at - from)
        })
        .collect()
}

/// When `level` starts, seconds after the start of the test on an `m` metre
/// course in progression `p`: 0 for level 1, the end of the last level for
/// one past the table. With alternating levels, when it starts as a new
/// level, after the step back before it.
pub fn level_start(m: u32, level: u32, p: Prog) -> f64 {
    sum_until(m, p, |s| s.level >= level && s.back_from.is_none())
}

/// When `level` ends, run as a new level: when the next one starts, or
/// with alternating levels the step back after it.
pub fn level_end(m: u32, level: u32, p: Prog) -> f64 {
    sum_until(m, p, |s| {
        s.back_from.is_some_and(|l| l >= level) || (s.back_from.is_none() && s.level > level)
    })
}

/// How long the stages before the first that `is` last, seconds (the
/// whole test's with none).
fn sum_until(m: u32, p: Prog, is: impl Fn(&Stage) -> bool) -> f64 {
    // The same sums as `position`, a shuttle at a time.
    let m = course_for(m, p);
    let mut at = 0.0;
    for s in stages(m, p).iter().take_while(|s| !is(s)) {
        for i in 0..s.shuttles {
            at += time_of(m, s.level, i, p);
        }
    }
    at
}

/// Where a test is `t` seconds after its start: `lib.js` `position(m, t, p)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    /// The level being run (1 up, or 0 in the warm-up before intervals; the
    /// last level once `done`).
    pub level: u32,
    /// Shuttles completed in that level.
    pub shuttle: u32,
    /// Shuttles completed in the whole test.
    pub total: u32,
    /// When the shuttle being run now started (s).
    pub shuttle_start: f64,
    /// When it ends (s).
    pub next_at: f64,
    /// Past the end of the last level.
    pub done: bool,
    /// Which of [`stages`] it's in (the last, once `done`), and how many
    /// shuttles are run in it.
    pub stage: usize,
    pub of: u32,
    /// In a step back of alternating levels: the level run before it, the
    /// highest reached.
    pub back_from: Option<u32>,
    /// The level it goes to after this one; `None` on the last.
    pub next: Option<u32>,
}

/// Where an `m` metre test in progression `p` is `t` seconds after its
/// start, exactly as `lib.js` `position(m, t, p)` (the same floating point
/// sums, so a boundary falls on the same side). Before the start is the
/// start.
pub fn position(m: u32, t: f64, p: Prog) -> Position {
    let m = course_for(m, p);
    let tab = stages(m, p);
    let mut at = 0.0;
    let mut total = 0;
    for (stage, st) in tab.iter().enumerate() {
        for s in 0..st.shuttles {
            let d = time_of(m, st.level, s, p);
            if at + d > t {
                return Position {
                    level: st.level,
                    shuttle: s,
                    total,
                    shuttle_start: at,
                    next_at: at + d,
                    done: false,
                    stage,
                    of: st.shuttles,
                    back_from: st.back_from,
                    next: tab.get(stage + 1).map(|s| s.level),
                };
            }
            at += d;
            total += 1;
        }
    }
    // (A step back is never the last.)
    let last = tab[tab.len() - 1];
    Position {
        level: last.level,
        shuttle: last.shuttles,
        total,
        shuttle_start: at,
        next_at: at,
        done: true,
        stage: tab.len() - 1,
        of: last.shuttles,
        back_from: None,
        next: None,
    }
}

/// When each shuttle of an `m` metre test in progression `p` starts, in
/// order, with the end of the test last: the times the cues go (`level` is
/// the level that shuttle is in, `first` whether it is the level's first;
/// the end has `level` 0). The same sums as [`position`].
pub fn boundaries(m: u32, p: Prog) -> Vec<Boundary> {
    let m = course_for(m, p);
    let tab = stages(m, p);
    let mut out = Vec::with_capacity(tab.iter().map(|s| s.shuttles as usize).sum::<usize>() + 1);
    let mut at = 0.0;
    for (stage, st) in tab.iter().enumerate() {
        for s in 0..st.shuttles {
            let d = time_of(m, st.level, s, p);
            out.push(Boundary {
                t: at,
                level: st.level,
                first: s == 0,
                stage,
                back: st.back_from.is_some(),
            });
            at += d;
        }
    }
    out.push(Boundary {
        t: at,
        level: 0,
        first: false,
        stage: tab.len(),
        back: false,
    });
    out
}

/// A shuttle's start (or the test's end), from [`boundaries`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boundary {
    /// Seconds after the start.
    pub t: f64,
    /// The level the shuttle is in; 0 for the end of the test
    /// ([`Boundary::is_end`]), and for the warm-up before intervals.
    pub level: u32,
    /// The first shuttle of its level.
    pub first: bool,
    /// Which of [`stages`] the shuttle is in (one past the last, the end).
    pub stage: usize,
    /// It's in a step back of alternating levels.
    pub back: bool,
}

impl Boundary {
    /// The end of the test, not a shuttle's start.
    pub fn is_end(&self) -> bool {
        self.level == 0 && !self.first
    }
}

/// How long a whole test lasts, seconds: when the last level ends.
pub fn test_length(m: u32, p: Prog) -> f64 {
    level_start(m, levels(p) + 1, p)
}

/// A result: the last fully completed shuttle, as `level.shuttle` (`l` and
/// `s` in a history entry). `0.0` when not even one shuttle was completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Score {
    pub level: u32,
    pub shuttle: u32,
}

impl Score {
    /// "9.4".
    pub fn text(self) -> String {
        format!("{}.{}", self.level, self.shuttle)
    }
}

/// How far a test got: its score, and with alternating levels the shuttles
/// run of the step back before the score's level, stopped in it (or at its
/// end). "7.10+3" is level 7 run to its end and 3 shuttles of the step back
/// after it: further than the 8.0 of stopping as level 7 ended, not as far
/// as 8.1. What a personal best is,
/// and where it's marked. A result says it by its distance, which counts
/// every shuttle ([`Point::of`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Point {
    pub score: Score,
    pub back: u32,
}

impl From<Score> for Point {
    fn from(score: Score) -> Point {
        Point { score, back: 0 }
    }
}

impl Point {
    /// Where a test of `dist` metres that scored `score` got to.
    pub fn of(m: u32, p: Prog, score: Score, dist: u32) -> Point {
        let of = step_back(m, p, score);
        let past = |of: u32| {
            (dist / course_for(m, p).max(1))
                .saturating_sub(total_shuttles(m, score.level, 0, p))
                .min(of)
        };
        Point {
            score,
            back: of.map_or(0, past),
        }
    }

    /// The shuttles run to it in all.
    pub fn total(self, m: u32, p: Prog) -> u32 {
        total_shuttles(m, self.score.level, self.score.shuttle, p) + self.back
    }

    /// "9.4". With alternating levels `alt`, the next level's 0 is reached
    /// once the step back before it is run (Chris, 1 Jan): level 5 run to
    /// its end is "5.9", then "5.9+1" a shuttle into the step back, and
    /// "6.0" at the end of it. `shuttles` are the test's levels'
    /// ([`shuttles`]).
    pub fn text(self, shuttles: &[u32], alt: Option<Alt>) -> String {
        let Score { level, shuttle } = self.score;
        let n = |level: u32| shuttles.get((level as usize).checked_sub(1)?).copied();
        // (None after level 1, nor after the last.)
        let Some((alt, before)) = alt.zip(level.checked_sub(1)).filter(|&(_, before)| {
            shuttle == 0 && before > 1 && (before as usize) < shuttles.len()
        }) else {
            return self.score.text();
        };
        let of = n(alt.level(before)).map_or(0, |n| alt.shuttles(n));
        match (n(before), self.back) {
            (Some(n), 0) => format!("{before}.{n}"),
            (Some(n), back) if back < of => format!("{before}.{n}+{back}"),
            _ => self.score.text(),
        }
    }
}

/// The shuttles of the step back that a test scoring `score` can have been
/// stopped in: the one before its level, with nothing run of the level yet.
/// `None` where there's none.
pub fn step_back(m: u32, p: Prog, score: Score) -> Option<u32> {
    if p.alt().is_none() || score.shuttle > 0 {
        return None;
    }
    stages(m, p)
        .iter()
        .find(|s| s.back_from.is_some_and(|from| from + 1 == score.level))
        .map(|s| s.shuttles)
}

/// The result scored at position `pos` on an `m` metre course in
/// progression `p`, as `lib.js` `result(m, pos, p)`: the last fully
/// completed shuttle, a level run to its end counting as the next level
/// reached (`7.0`, not `6.9`; the end of the last level once `done`, there
/// being no level after it). A step back scores nothing: stopped in one,
/// the level before it was run to its end.
pub fn result(m: u32, pos: &Position, p: Prog) -> Score {
    if let Some(level) = pos.back_from {
        return Score {
            level: level + 1,
            shuttle: 0,
        };
    }
    let tab = shuttles(m, p);
    if pos.done {
        Score {
            level: tab.len() as u32,
            shuttle: tab[tab.len() - 1],
        }
    } else if pos.shuttle > 0 || pos.level > 1 {
        Score {
            level: pos.level,
            shuttle: pos.shuttle,
        }
    } else {
        Score::default()
    }
}

/// `score` as [`result`] gives it: a level's last shuttle read as the next
/// level's 0 (`6.9` is `7.0`), but for the last level's, there being no
/// level after it. For results from a watch app before 0.0.19, which
/// scored a level run to its end as its last shuttle, and edits the watch
/// keeps ([`sent`]): `lib.js` `score`.
pub fn canonical(m: u32, score: Score, p: Prog) -> Score {
    let tab = shuttles(m, p);
    let l = score.level as usize;
    match tab.get(l.wrapping_sub(1)) {
        Some(&n) if l >= 1 && l < tab.len() && score.shuttle >= n => Score {
            level: score.level + 1,
            shuttle: 0,
        },
        _ => score,
    }
}

/// `score` as a watch takes it in an edit (`sync.js` `edit`): a level's
/// 0 as the level before's last shuttle (`7.0` as `6.9`), as every watch
/// app with edits takes it (0.0.11 on), and as it gives them back in its
/// history ([`canonical`] reads them).
pub fn sent(m: u32, score: Score, p: Prog) -> Score {
    let tab = shuttles(m, p);
    match tab.get((score.level as usize).wrapping_sub(2)) {
        Some(&n) if score.level >= 2 && score.shuttle == 0 => Score {
            level: score.level - 1,
            shuttle: n,
        },
        _ => score,
    }
}

/// Shuttles completed in all, for a result of `level.shuttle` on an `m`
/// metre course in progression `p`: every shuttle of the levels before,
/// plus `shuttle`, and with alternating levels those of the steps back
/// before it. What the progress chart plots, for results on the same
/// course and progression. (A level's 0 is scored as the level before it
/// ends, before the step back after it.)
pub fn total_shuttles(m: u32, level: u32, shuttle: u32, p: Prog) -> u32 {
    stages(m, p)
        .iter()
        .take_while(|s| match s.back_from {
            None => s.level < level,
            Some(from) => from + 1 < level || (from + 1 == level && shuttle > 0),
        })
        .map(|s| s.shuttles)
        .sum::<u32>()
        .saturating_add(shuttle)
}

/// Where a result of `level.shuttle` on an `m` metre course in progression
/// `p` is, in levels: `level` plus the share of that level's shuttles run,
/// so 7.5 of 10 is 7.5 and 8.11 of 11 (a level run to its end) is 9. What
/// the progress chart plots, so results on any course and speeds share
/// its level axis. A level the table hasn't got counts whole.
pub fn level_position(m: u32, level: u32, shuttle: u32, p: Prog) -> f64 {
    let n = shuttles(m, p)
        .get((level as usize).wrapping_sub(1))
        .copied()
        .unwrap_or(0);
    let share = if n > 0 {
        f64::from(shuttle.min(n)) / f64::from(n)
    } else {
        0.0
    };
    f64::from(level) + share
}

/// Whether a test on an `m` metre course with progression `p` can score
/// `score` ([`result`] gives it at some time, or gave it before 0.0.19):
/// `0.0`, or a level from 1 to its last with 1 to that level's shuttles,
/// or 0 from level 2 on. A level run to its end is the next level's 0
/// (`7.0`), and its last shuttle (`6.9`, as a watch from before 0.0.19
/// scored it, and as edits go to the watch, [`sent`]) the same score; the
/// highest is the last level's last shuttle. What an edited score must
/// be: the watch's `sync.js` `edit` takes the same but the 0s, against the
/// result's own test.
pub fn is_score(m: u32, score: Score, p: Prog) -> bool {
    let tab = shuttles(m, p);
    match score.level {
        0 => score.shuttle == 0,
        l => tab
            .get(l as usize - 1)
            .is_some_and(|&n| (u32::from(l == 1)..=n).contains(&score.shuttle)),
    }
}

/// The highest score a test on an `m` metre course with progression `p`
/// can have: its last level's last shuttle (what one run to its end
/// scores).
pub fn top_score(m: u32, p: Prog) -> Score {
    let tab = shuttles(m, p);
    Score {
        level: tab.len() as u32,
        shuttle: tab.last().copied().unwrap_or(0),
    }
}

/// The shuttles level `level` of a test on an `m` metre course with
/// progression `p` scores, as [`result`] gives them: 1 (0 from level 2 on)
/// to one short of its shuttles, its last being the next level's 0, or to
/// all of them on the last level. `(0, 0)` at level 0.
pub fn shuttle_range(m: u32, level: u32, p: Prog) -> (u32, u32) {
    let tab = shuttles(m, p);
    let Some(&n) = tab.get((level as usize).wrapping_sub(1)) else {
        return (0, 0);
    };
    let lo = u32::from(level == 1);
    let hi = if (level as usize) < tab.len() {
        n - 1
    } else {
        n
    };
    (lo, hi.max(lo))
}

/// `score` as one that test can have, as [`result`] gives it: its level at
/// most the last, and its shuttle brought into that level's
/// ([`shuttle_range`]). What a change of level does to the shuttle.
pub fn clamp_score(m: u32, score: Score, p: Prog) -> Score {
    let level = score.level.min(levels_of(m, p));
    let (lo, hi) = shuttle_range(m, level, p);
    Score {
        level,
        shuttle: score.shuttle.clamp(lo, hi),
    }
}

fn levels_of(m: u32, p: Prog) -> u32 {
    shuttles(m, p).len() as u32
}

#[cfg(test)]
mod tests {
    /// Treadmill mode's incline: `sin a = v² / (2 g L)`, as a grade, twice
    /// as steep counting braking and 1% more for the air, with the values
    /// the watch's tests have (`engine.test.js`).
    #[test]
    fn incline_takes_the_turns_kinetic_energy() {
        let grade = |kmh: f64, l: f64| {
            let v = kmh / 3.6;
            let x = v * v / (2.0 * 9.80665 * l);
            100.0 * x / (1.0 - x * x).sqrt()
        };
        let incline = |m, l, p| incline(m, l, p, crate::link::TM_ON);
        for (m, l, p, kmh) in [
            (20, 1, Prog::STANDARD, 8.0),
            (20, 21, Prog::STANDARD, 18.5),
            (15, 1, Prog::STANDARD, 8.0),
            (18, 3, Prog::Preset(4), 9.5),
        ] {
            assert!((incline(m, l, p) - grade(kmh, f64::from(m))).abs() < 1e-9);
        }
        // The police test: on 15 m whatever the course.
        assert!((incline(20, 5, Prog::POLICE) - grade(15.0 * 3.6 / 5.47, 15.0)).abs() < 1e-9);
        let t = |v| incline_text(v);
        assert_eq!(
            [
                t(incline(20, 1, Prog::STANDARD)),
                t(incline(20, 21, Prog::STANDARD)),
                t(incline(15, 21, Prog::STANDARD))
            ],
            ["1.3%", "6.7%", "9.0%"]
        );
        assert!(incline(20, 22, Prog::POLICE).is_nan());
        // Half the braking: 1.5 times the restart's work.
        let half = crate::link::with_brake_pct(crate::link::TM_ON | crate::link::TM_BRAKE, 50);
        let x = |kmh: f64, l: f64| {
            let v = kmh / 3.6;
            v * v / (2.0 * 9.80665 * l)
        };
        let want = |x: f64| 100.0 * x / (1.0 - x * x).sqrt();
        assert!(
            (super::incline(20, 10, Prog::STANDARD, half) - want(1.5 * x(13.0, 20.0))).abs() < 1e-9
        );
        // The options: braking twice as steep; air its drag's slope, more
        // the faster and less the heavier.
        let with = |l, tm| incline_text(super::incline(20, l, Prog::STANDARD, tm));
        assert_eq!(
            [with(1, 1), with(1, 3), with(1, 5), with(1, 7)],
            ["1.3%", "2.5%", "1.4%", "2.7%"]
        );
        assert_eq!([with(21, 5), with(21, 7)], ["7.7%", "14.5%"]);
        let kg = |kg| crate::link::with_kg(7, kg);
        assert_eq!([with(21, kg(55)), with(21, kg(90))], ["14.8%", "14.3%"]);
        assert!((air(18.5 / 3.6, 70) - 0.94).abs() < 0.01);
        assert!((air(8.0 / 3.6, 70) - 0.18).abs() < 0.01);
        // A fixed incline: that at every level, whatever the options.
        let fixed = crate::link::with_fixed(7, Some(25));
        assert_eq!([with(1, fixed), with(21, fixed)], ["2.5%", "2.5%"]);
        assert_eq!(with(9, crate::link::with_fixed(1, Some(0))), "0.0%");
    }

    use super::*;

    fn pos(level: u32, shuttle: u32, total: u32, start: f64, next: f64, done: bool) -> Position {
        Position {
            level,
            shuttle,
            total,
            shuttle_start: start,
            next_at: next,
            done,
            // (On the standard speeds a stage a level.)
            stage: level as usize - 1,
            of: 0,
            back_from: None,
            next: None,
        }
    }

    fn pr(i: u32) -> Prog {
        Prog::Preset(i)
    }

    fn custom(start: f64, inc: f64) -> Prog {
        Prog::custom(start, inc).unwrap()
    }

    /// A watch app with (or without) the live link and `presets` presets,
    /// without tables.
    fn can(live: bool, presets: u32) -> Can {
        Can {
            live,
            presets,
            table: false,
            alt: 0,
            iv: false,
        }
    }

    #[test]
    fn intervals_are_levels_of_two_unequal_shuttles() {
        let p = Prog::Intervals(Intervals::new(4, 240, 180).unwrap());
        assert_eq!(
            (p.text().as_str(), p),
            ("i4x240x180", Prog::parse_text("i4x240x180").unwrap())
        );
        assert_eq!(Prog::from_json(&p.json()), Some(p));
        assert_eq!(speeds_text(p), "4 × 4:00 hard, 3:00 recovery");
        // No speeds to alternate, nor any course or distance.
        assert_eq!(p.with_alt(Some(Alt::default())), p);
        assert!(!p.is_own() && !p.is_police() && p.is_valid());
        assert_eq!(speed(3, p), 0.0);
        // More follow the four planned, to three hours.
        assert_eq!(levels(p), 25);
        assert_eq!(stage_spans(20, p)[4], (1680.0, 420.0));
        assert_eq!(level_start(20, 2, p), 420.0);
        assert_eq!(test_length(20, p), 10_500.0);
        let at = |t| {
            let b = position(20, t, p);
            (b.level, b.shuttle, b.shuttle_start, b.next_at, b.next)
        };
        assert_eq!(at(239.0), (1, 0, 0.0, 240.0, Some(2)));
        assert_eq!(at(240.0), (1, 1, 240.0, 420.0, Some(2)));
        assert_eq!(at(1700.0), (5, 0, 1680.0, 1920.0, Some(6)));
        // Each counts once its hard part is run.
        let done = |t| Intervals::done(result(20, &position(20, t, p), p));
        assert_eq!([0.0, 239.0, 240.0, 430.0, 1e9].map(done), [0, 0, 1, 1, 25]);
        // Too long for three hours.
        assert_eq!(Intervals::new(20, 480, 180), None);
        let can = |iv| Can { iv, ..can(true, 6) };
        assert!(watch_takes(20, p, can(true)) && !watch_takes(20, p, can(false)));
    }

    /// A warm-up is level 0, before the first interval, and scores nothing.
    #[test]
    fn a_warm_up_is_level_0() {
        let iv = Intervals::default();
        let p = Prog::Intervals(iv);
        assert_eq!(p.text(), "i4x240x180x600");
        assert_eq!(Prog::from_json(&p.json()), Some(p));
        assert_eq!(
            speeds_text(p),
            "4 × 4:00 hard, 3:00 recovery, 10:00 warm-up"
        );
        assert_eq!((iv.planned(), levels(p)), (600 + 4 * 420 - 180, 24));
        let at = |t| {
            let b = position(20, t, p);
            (b.level, b.shuttle, b.total, b.next_at, b.of, b.next)
        };
        assert_eq!(at(0.0), (0, 0, 0, 600.0, 1, Some(1)));
        assert_eq!(at(600.0), (1, 0, 1, 840.0, 2, Some(2)));
        assert_eq!(at(1021.0), (2, 0, 3, 1260.0, 2, Some(3)));
        assert_eq!(
            (level_start(20, 1, p), test_length(20, p)),
            (600.0, 600.0 + 24.0 * 420.0)
        );
        // Its start isn't the end, which has level 0 too.
        let b = boundaries(20, p);
        assert!(b[0].level == 0 && b[0].first && !b[0].is_end());
        assert!(b.last().unwrap().is_end() && b[1].t == 600.0);
        assert_eq!(result(20, &position(20, 700.0, p), p), Score::default());
        assert_eq!([0, 1800].map(|s| iv.with_warm(s).is_some()), [true, true]);
        assert_eq!([30, 1860].map(|s| iv.with_warm(s)), [None, None]);
    }

    /// What `lib.js` gives, worked out with node from its tables
    /// (`position` and `result` at these times; the other progressions
    /// from the Speeds setting's `lib.js`, PR #6).
    #[test]
    fn position_and_result_are_lib_js() {
        /// (course, progression, time, where, result).
        type Case = (u32, u32, f64, Position, (u32, u32));
        #[rustfmt::skip]
        let cases: [Case; 22] = [
            (20, 0, 0.0, pos(1, 0, 0, 0.0, 9.0, false), (0, 0)),
            (20, 0, 8.9, pos(1, 0, 0, 0.0, 9.0, false), (0, 0)),
            (20, 0, 9.0, pos(1, 1, 1, 9.0, 18.0, false), (1, 1)),
            (20, 0, 62.9, pos(1, 6, 6, 54.0, 63.0, false), (1, 6)),
            (20, 0, 63.0, pos(2, 0, 7, 63.0, 71.0, false), (2, 0)),
            (20, 0, 200.5, pos(4, 1, 24, 194.8315789473683, 202.0315789473683, false), (4, 1)),
            (20, 0, 1e9, pos(21, 16, 247, 1321.1501661580282, 1321.1501661580282, true), (21, 16)),
            (15, 0, 6.75, pos(1, 1, 1, 6.75, 13.5, false), (1, 1)),
            (15, 0, 1234.5, pos(21, 0, 302, 1234.373306924307, 1237.2922258432259, false), (21, 0)),
            (15, 0, 1e9, pos(21, 21, 323, 1295.6706042216051, 1295.6706042216051, true), (21, 21)),
            // 8.0, 8.5, 9.0...
            (20, 1, 63.0, pos(2, 0, 7, 63.0, 71.47058823529412, false), (2, 0)),
            (20, 1, 200.5, pos(4, 0, 23, 194.76470588235293, 202.34365325077397, false), (4, 0)),
            (20, 1, 600.0, pos(10, 4, 84, 599.013811650726, 604.773811650726, false), (10, 4)),
            (20, 1, 1e9, pos(21, 16, 239, 1326.6446017701107, 1326.6446017701107, true), (21, 16)),
            (15, 1, 200.5, pos(4, 1, 31, 195.96362229102172, 201.6478328173375, false), (4, 1)),
            (15, 1, 1234.5, pos(20, 15, 289, 1232.474147260442, 1235.559861546156, false), (20, 15)),
            (15, 1, 1e9, pos(21, 21, 315, 1310.9027186890128, 1310.9027186890128, true), (21, 21)),
            // 8.5, 9.5, 10.0...
            (20, 2, 9.0, pos(1, 1, 1, 8.470588235294118, 16.941176470588236, false), (1, 1)),
            (20, 2, 63.0, pos(1, 7, 7, 59.29411764705882, 67.76470588235294, false), (1, 7)),
            (20, 2, 1234.5, pos(20, 8, 232, 1230.7797369052475, 1234.6716287971394, false), (20, 8)),
            (15, 2, 600.0, pos(10, 9, 123, 599.2193656552099, 603.2193656552099, false), (10, 9)),
            (15, 2, 1e9, pos(21, 22, 338, 1307.9763317757834, 1307.9763317757834, true), (21, 22)),
        ];
        for (m, p, t, want, (l, s)) in cases {
            let at = position(m, t, pr(p));
            // (Its shuttles and the level after: `tests/tables.rs` and
            // [`alternating_levels_step_back_after_each_new_one`].)
            let want = Position {
                of: at.of,
                next: at.next,
                ..want
            };
            assert_eq!(at, want, "{m} m, progression {p}, at {t} s");
            assert_eq!(
                result(m, &at, pr(p)),
                Score {
                    level: l,
                    shuttle: s
                },
                "{m} m, progression {p}, at {t} s"
            );
        }
        // Before the start is the start.
        assert_eq!(position(20, -1.0, pr(0)), position(20, 0.0, pr(0)));
        // A progression lib.js hasn't got is the standard one.
        assert_eq!(position(20, 200.5, pr(7)), position(20, 200.5, pr(0)));
    }

    /// Any course, and custom speeds: what node gave for the contract's
    /// `lib.js` (`speed`: `start + inc * (l - 1)`; the shuttles by the
    /// rule for everything but the standard speeds on 15 or 20 m).
    #[test]
    fn any_course_and_custom_speeds_are_lib_js() {
        assert_eq!(
            shuttles(18, pr(0)),
            [
                8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 13, 14, 14, 15, 15, 16, 16, 17, 17, 18
            ]
        );
        assert_eq!(
            shuttles(40, pr(0)),
            [
                4, 4, 4, 5, 5, 5, 5, 6, 6, 6, 6, 6, 7, 7, 7, 7, 7, 8, 8, 8, 8
            ]
        );
        assert_eq!(
            shuttles(20, custom(8.5, 0.25)),
            [
                8, 8, 8, 8, 8, 9, 9, 9, 9, 9, 10, 10, 10, 10, 11, 11, 11, 11, 11, 12, 12
            ]
        );
        assert_eq!(
            shuttles(15, custom(6.0, 1.0)),
            [
                7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 23, 24, 25, 26, 27, 28, 29
            ]
        );
        assert_eq!(shuttles(18, custom(10.0, 0.0)), [10; 21]);
        // 8 + 0.5 a level is preset 1 (8.0, 8.5, 9.0...), to the bit.
        assert_eq!(shuttles(20, custom(8.0, 0.5)), shuttles(20, pr(1)));
        for l in 1..=LEVELS {
            assert_eq!(speed(l, custom(8.0, 0.5)), speed(l, pr(1)));
        }
        assert_eq!(speed(3, custom(8.5, 0.25)), 9.0);
        assert_eq!(speed(21, custom(6.0, 1.0)), 26.0);
        // The rule, and a level over a minute, for each.
        for p in [pr(0), pr(1), pr(2), custom(8.5, 0.25), custom(6.0, 1.0)] {
            for m in [5, 10, 18, 25, 40, 100] {
                let tab = shuttles(m, p);
                for (l, &n) in (1..).zip(&tab) {
                    assert_eq!(n, (60.0 / shuttle_time(m, l, p)).floor() as u32 + 1);
                    let lasts = level_start(m, l + 1, p) - level_start(m, l, p);
                    assert!(lasts > 60.0, "{m} m {p} level {l}: {lasts}");
                }
            }
        }
        // node: position(18, 200.5, [8.5, 0.25]) and the end of the test.
        let p = custom(8.5, 0.25);
        let at = position(18, 200.5, p);
        assert_eq!((at.level, at.shuttle, at.total), (4, 1, 27));
        assert_eq!(position(18, 1e9, p).total, 225);
        assert_eq!(test_length(18, p), position(18, 1e9, p).next_at);
    }

    #[test]
    fn speeds_and_times() {
        let speeds = |p| [1, 2, 3, 4, 21, 22].map(|l| speed(l, pr(p)));
        assert_eq!(speeds(0), [8.0, 9.0, 9.5, 10.0, 18.5, 19.0]);
        assert_eq!(speeds(1), [8.0, 8.5, 9.0, 9.5, 18.0, 18.5]);
        assert_eq!(speeds(2), [8.5, 9.5, 10.0, 10.5, 19.0, 19.5]);
        assert_eq!(speeds(7), speeds(0));
        // As lib.js before the Speeds setting: 8.0 + 0.5 a level after 1.
        for l in 2..=22 {
            assert_eq!(speed(l, pr(0)), 8.0 + 0.5 * f64::from(l), "level {l}");
        }
        assert_eq!(shuttle_time(20, 1, pr(0)), 9.0);
        assert_eq!(shuttle_time(20, 2, pr(0)), 8.0);
        assert_eq!(shuttle_time(15, 21, pr(0)), 2.918918918918919);
        assert_eq!(shuttle_time(20, 2, pr(1)), 8.470588235294118);
        assert_eq!(shuttle_time(20, 21, pr(1)), 4.0);
        assert_eq!(shuttle_time(15, 2, pr(2)), 5.684210526315789);
        assert_eq!(shuttle_time(15, 3, pr(2)), 5.4);
        assert_eq!(shuttle_time(15, 21, pr(2)), 2.8421052631578947);
        assert_eq!(shuttles(15, pr(0)), SHUTTLES_15);
        assert_eq!(shuttles(20, pr(0)), SHUTTLES_20);
        // Not a course: 20 m.
        assert_eq!(shuttles(0, pr(0)), SHUTTLES_20);
        assert_eq!(shuttles(101, pr(1)), shuttles(20, pr(1)));
        assert_eq!(shuttles(20, pr(9)), SHUTTLES_20);
        // Any other course has its own shuttles, by the rule.
        assert_ne!(shuttles(17, pr(1)), shuttles(20, pr(1)));
        assert_ne!(shuttles(17, pr(0)), SHUTTLES_20);
        assert!(
            is_progression(2)
                && is_progression(3)
                && is_progression(4)
                && is_progression(5)
                && !is_progression(6)
        );
        assert_eq!(speeds_text(pr(0)), "8.0, 9.0, 9.5... kmh");
        assert_eq!(speeds_text(pr(1)), "8.0, 8.5, 9.0... kmh");
        assert_eq!(speeds_text(pr(2)), "8.5, 9.5, 10.0... kmh");
        assert_eq!(speeds_text(custom(8.5, 0.25)), "8.5, 8.75, 9.0... kmh");
        assert_eq!(speeds_text(custom(10.0, 0.0)), "10.0, 10.0, 10.0... kmh");
        assert_eq!(speed_text(9.25), "9.25");
        assert_eq!(speed_text(12.0), "12.0");
    }

    #[test]
    fn progressions_as_text_and_json() {
        assert_eq!(Prog::default(), Prog::STANDARD);
        assert_eq!(Prog::preset(2), Some(pr(2)));
        assert_eq!(Prog::preset(3), Some(Prog::POLICE));
        assert_eq!(Prog::preset(4), Some(pr(4)));
        assert_eq!(Prog::preset(5), Some(Prog::POLICE_DOC));
        assert_eq!(Prog::preset(6), None);
        for (p, text, json) in [
            (pr(0), "0", "0"),
            (pr(2), "2", "2"),
            (Prog::POLICE, "3", "3"),
            (pr(4), "4", "4"),
            (Prog::POLICE_DOC, "5", "5"),
            (custom(8.5, 0.25), "8.5+0.25", "[8.5,0.25]"),
            (custom(10.0, 0.0), "10+0", "[10,0]"),
            (custom(8.0, 0.5), "8+0.5", "[8,0.5]"),
            (custom(25.0, 5.0), "25+5", "[25,5]"),
            (custom(3.0, 0.01), "3+0.01", "[3,0.01]"),
        ] {
            assert_eq!(p.text(), text);
            assert_eq!(p.to_string(), text);
            assert_eq!(p.json_text(), json);
            assert_eq!(Prog::parse_text(text), Some(p), "{text}");
            let v: Value = serde_json::from_str(json).unwrap();
            assert_eq!(Prog::from_json(&v), Some(p), "{json}");
            assert_eq!(Prog::from_json(&p.json()), Some(p), "{json}");
            assert!(p.is_valid());
        }
        // Rounded to 2 decimals on the way in.
        assert_eq!(Prog::custom(8.504, 0.2549), Some(custom(8.5, 0.25)));
        assert_eq!(Prog::parse_text("8.125+0.5"), Some(custom(8.13, 0.5)));
        assert_eq!(Prog::custom(8.0, -0.0).unwrap().text(), "8+0");
        // Out of range, or malformed: none.
        for bad in [
            "",
            "6",
            "9",
            "-1",
            "01",
            "1.0",
            " 1",
            "x",
            "8.5+",
            "+0.25",
            "8.5 +0.25",
            "8.5+-0.25",
            "8.5+0.25+1",
            "2.99+1",
            "25.01+0",
            "8+5.01",
            "1e1+0",
            "8.+0",
            ".5+0",
            "NaN+0",
            "Infinity+0",
            "8,5+0",
        ] {
            assert_eq!(Prog::parse_text(bad), None, "{bad:?}");
        }
        for bad in [
            "6",
            "-1",
            "1.5",
            "\"1\"",
            "null",
            "[8]",
            "[8,0.5,1]",
            "[\"8\",0.5]",
            "[2,0]",
            "[8,6]",
            "[8,-1]",
            "{}",
            "1e9",
        ] {
            let v: Value = serde_json::from_str(bad).unwrap();
            assert_eq!(Prog::from_json(&v), None, "{bad}");
        }
        let one: Value = serde_json::from_str("1.0").unwrap();
        assert_eq!(Prog::from_json(&one), Some(pr(1)));
        assert!(!pr(6).is_valid() && pr(5).is_valid() && pr(3).is_valid() && pr(4).is_valid());
        assert!(
            !Prog::Custom {
                start: 8.123,
                inc: 0.0
            }
            .is_valid()
        );
        assert!(
            !Prog::Custom {
                start: f64::NAN,
                inc: 0.0
            }
            .is_valid()
        );
        assert_eq!(pr(1).short(), "8, 8.5");
        assert_eq!(pr(4).short(), "8.5, 9");
        assert_eq!(custom(8.5, 0.25).short(), "8.5 +0.25");
        // Presets first, as they're shown (by speed), then custom ones in
        // order.
        let mut all = vec![
            custom(9.0, 0.5),
            pr(2),
            custom(8.5, 1.0),
            pr(3),
            pr(0),
            pr(4),
            custom(8.5, 0.25),
        ];
        all.sort();
        assert_eq!(
            all,
            [
                pr(0),
                pr(4),
                pr(2),
                pr(3),
                custom(8.5, 0.25),
                custom(8.5, 1.0),
                custom(9.0, 0.5)
            ]
        );
        // What a watch without the live link can run.
        assert!(is_classic(20, pr(2)) && is_classic(15, pr(0)));
        assert!(!is_classic(18, pr(0)) && !is_classic(20, custom(8.0, 0.5)));
        assert!(!is_classic(20, pr(4)) && !is_classic(15, Prog::POLICE));
        assert!(is_course(5) && is_course(100) && !is_course(4) && !is_course(101));
    }

    /// The other progressions' tables are what lib.js works out (node gave
    /// these), and follow its rule: the fewest shuttles that take over a
    /// minute.
    #[test]
    fn the_other_progressions_tables_are_lib_js() {
        assert_eq!(
            shuttles(20, pr(1)),
            [
                7, 8, 8, 8, 9, 9, 10, 10, 11, 11, 11, 12, 12, 13, 13, 13, 14, 14, 15, 15, 16
            ]
        );
        assert_eq!(
            shuttles(15, pr(1)),
            [
                9, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 16, 16, 17, 17, 18, 18, 19, 19, 20, 21
            ]
        );
        assert_eq!(
            shuttles(20, pr(2)),
            [
                8, 8, 9, 9, 10, 10, 11, 11, 11, 12, 12, 13, 13, 13, 14, 14, 15, 15, 16, 16, 16
            ]
        );
        assert_eq!(
            shuttles(15, pr(2)),
            [
                10, 11, 12, 12, 13, 13, 14, 14, 15, 16, 16, 17, 17, 18, 18, 19, 19, 20, 21, 21, 22
            ]
        );
        for p in [1, 2] {
            for m in COURSES {
                let tab = shuttles(m, pr(p));
                assert_eq!(tab.len(), LEVELS as usize);
                for (l, &n) in (1..).zip(&tab) {
                    let rule = (60.0 / shuttle_time(m, l, pr(p))).floor() as u32 + 1;
                    assert_eq!(n, rule, "{m} m, progression {p}, level {l}");
                    let lasts = level_start(m, l + 1, pr(p)) - level_start(m, l, pr(p));
                    assert!(lasts > 60.0 && lasts < 68.0, "{m} m {p} level {l}: {lasts}");
                }
            }
        }
    }

    /// 8.5, 9.0, 9.5... (preset 4): its speeds, and its shuttles by the
    /// rule on any course, worked out here (and every shuttle against
    /// lib.js in `tests/tables.rs`).
    #[test]
    fn preset_4_is_8_5_then_9_then_half_a_km_h_a_level() {
        let p = pr(4);
        assert_eq!(PROGRESSIONS[4], Some([8.5, 9.0]));
        assert_eq!(
            [1, 2, 3, 4, 20, 21].map(|l| speed(l, p)),
            [8.5, 9.0, 9.5, 10.0, 18.0, 18.5]
        );
        // 20 m at 8.5 km/h is 8.47 s a shuttle: 7 is 59.3 s, so 8; at
        // 18.5, 3.89 s: 15 is 58.4 s, so 16. 15 m at 8.5: 6.35 s, 9 is
        // 57.2 s, so 10; at 9, 6 s, where 10 is a minute exactly (11); at
        // 18.5, 2.92 s (21).
        let (n20, n15) = (shuttles(20, p), shuttles(15, p));
        assert_eq!((n20.len(), &n20[..3], n20[20]), (21, &[8, 8, 8][..], 16));
        assert_eq!((n15.len(), &n15[..3], n15[20]), (21, &[10, 11, 11][..], 21));
        assert_ne!(n20, SHUTTLES_20, "not the standard speeds' table");
        for m in [20, 15, 18, 5, 100] {
            for (l, &n) in (1..).zip(&shuttles(m, p)) {
                let secs = f64::from(m) * 3.6 / speed(l, p);
                assert_eq!(shuttle_time(m, l, p), secs);
                assert_eq!(n, (60.0 / secs).floor() as u32 + 1, "{m} m level {l}");
            }
            assert_eq!(course_for(m, p), m);
        }
        assert_eq!(levels(p), 21);
        assert_eq!(position(20, 1e9, p).total, 248);
        assert_eq!(position(15, 1e9, p).total, 327);
        assert_eq!(speeds_text(p), "8.5, 9.0, 9.5... kmh");
        // Which watch app can run it: one that says it has 5 presets (0.0.9).
        assert_eq!(watch_presets(Some(5), true), 5);
        assert_eq!(watch_presets(None, true), 4);
        assert_eq!(watch_presets(None, false), 3);
        assert!(watch_takes(20, p, can(true, 5)) && watch_takes(18, p, can(true, 9)));
        assert!(!watch_takes(20, p, can(true, 4)) && !watch_takes(20, p, can(false, 3)));
        assert!(watch_takes(15, Prog::POLICE, can(true, 5)));
        // The printed times only on a watch that has 6 (0.0.24).
        assert!(!watch_takes(15, Prog::POLICE_DOC, can(true, 5)));
        assert!(watch_takes(15, Prog::POLICE_DOC, can(true, 6)));
        // Shown in order of speed, every preset once.
        assert_eq!(
            SHOWN.map(|i| pr(i).short()),
            [
                "8, 9",
                "8, 8.5",
                "8.5, 9",
                "8.5, 9.5",
                "Police 15m",
                "Police doc"
            ]
        );
        let mut all = SHOWN;
        all.sort();
        assert_eq!(all, [0, 1, 2, 3, 4, 5]);
        assert_eq!(SHOWN.len() as u32, PRESETS);
    }

    #[test]
    fn level_starts_are_positions_sums() {
        assert_eq!(level_start(20, 1, pr(0)), 0.0);
        assert_eq!(level_start(20, 2, pr(0)), 63.0);
        assert_eq!(level_start(20, 4, pr(0)), 187.63157894736833);
        assert_eq!(level_start(15, 2, pr(0)), 60.75);
        assert_eq!(level_start(15, 4, pr(0)), 183.2763157894736);
        assert_eq!(level_start(20, 22, pr(0)), 1321.1501661580282);
        assert_eq!(level_start(20, 99, pr(0)), 1321.1501661580282);
        assert_eq!(level_start(15, 22, pr(0)), 1295.6706042216051);
        assert_eq!(level_start(20, 0, pr(0)), 0.0);
        assert_eq!(level_start(20, 4, pr(1)), 194.76470588235293);
        assert_eq!(level_start(15, 4, pr(1)), 190.27941176470594);
        assert_eq!(level_start(15, 22, pr(1)), 1310.9027186890128);
        assert_eq!(level_start(20, 2, pr(2)), 67.76470588235294);
        assert_eq!(level_start(20, 4, pr(2)), 193.19628482972126);
        assert_eq!(level_start(15, 22, pr(2)), 1307.9763317757834);
        // A level starts where position says its first shuttle does, and
        // the boundaries are position's sums too.
        for p in [pr(0), pr(1), pr(2), custom(8.5, 0.25)] {
            for m in [20, 15, 18] {
                for l in 1..=LEVELS {
                    let at = position(m, level_start(m, l, p) + 1e-9, p);
                    assert_eq!((at.level, at.shuttle), (l, 0), "{m} m {p} level {l}");
                }
                let b = boundaries(m, p);
                assert_eq!(b.len() as u32, position(m, 1e9, p).total + 1);
                for w in b.windows(2) {
                    let at = position(m, w[0].t, p);
                    assert_eq!(at.shuttle_start, w[0].t);
                    assert_eq!(at.next_at, w[1].t);
                    assert_eq!((at.level, at.shuttle == 0), (w[0].level, w[0].first));
                }
                let end = b.last().unwrap();
                assert_eq!((end.t, end.level), (test_length(m, p), 0));
            }
        }
    }

    /// The UK police 15 m test: its table (timed from the College of
    /// Policing's own recording), worked out here rather than read from the
    /// constant, and lib.js's numbers.
    #[test]
    fn the_police_test_is_its_table_on_15_m() {
        let p = Prog::POLICE;
        let table: [(u32, f64); 17] = [
            (7, 6.826),
            (8, 6.429),
            (8, 6.075),
            (8, 5.752),
            (9, 5.47),
            (9, 5.213),
            (10, 4.976),
            (10, 4.757),
            (10, 4.561),
            (11, 4.377),
            (11, 4.21),
            (12, 4.049),
            (12, 3.907),
            (13, 3.777),
            (13, 3.648),
            (13, 3.534),
            (14, 3.42),
        ];
        assert_eq!(POLICE_TABLE, table);
        assert_eq!(levels(p), 17);
        assert_eq!(levels(Prog::STANDARD), 21);
        assert_eq!(shuttles(15, p), table.map(|(n, _)| n));
        for (l, (_, secs)) in (1..).zip(table) {
            assert_eq!(shuttle_time(15, l, p), secs, "level {l}");
            assert_eq!(speed(l, p), 15.0 * 3.6 / secs, "level {l}");
        }
        // Always 15 m, whatever the course says.
        for m in [20, 18, 5, 100, 0] {
            assert_eq!(shuttles(m, p), shuttles(15, p));
            assert_eq!(position(m, 300.5, p), position(15, 300.5, p));
            assert_eq!(course_for(m, p), 15);
        }
        assert_eq!(
            (
                course_for(18, Prog::STANDARD),
                course_for(0, Prog::STANDARD)
            ),
            (18, 20)
        );
        // 5.4, the standard for officers: 35 shuttles, 525 m, at 215.71 s
        // (lib.js: 215.71000000000006, the sums a shuttle at a time).
        let at = position(15, 215.7101, p);
        assert_eq!((at.level, at.shuttle, at.total), (5, 4, 35));
        assert_eq!(at.total * POLICE_COURSE, 525);
        assert_eq!(at.shuttle_start, 215.71000000000006);
        assert!((at.shuttle_start - 215.71).abs() < 1e-9);
        let before = position(15, 215.7, p);
        assert_eq!(
            result(15, &before, p),
            Score {
                level: 5,
                shuttle: 3
            }
        );
        assert_eq!(
            result(15, &at, p),
            Score {
                level: 5,
                shuttle: 4
            }
        );
        assert_eq!(POLICE_STANDARD, (5, 4));
        assert_eq!(total_shuttles(15, 5, 4, p), 35);
        // The end, after level 17: 17.14, 178 shuttles, 2670 m, 13:33.
        let end = test_length(15, p);
        assert_eq!(end, 813.1930000000006);
        let done = position(15, end, p);
        assert!(done.done);
        assert_eq!((done.level, done.shuttle, done.total), (17, 14, 178));
        assert_eq!(
            result(15, &done, p),
            Score {
                level: 17,
                shuttle: 14
            }
        );
        let last = position(15, end - 0.01, p);
        assert_eq!((last.level, last.shuttle, last.done), (17, 13, false));
        assert_eq!(total_shuttles(15, 17, 14, p), 178);
        assert_eq!(boundaries(15, p).len(), 179);
        // The levels start where position says, and nothing past 17.
        for l in 1..=17 {
            let at = position(15, level_start(15, l, p) + 1e-9, p);
            assert_eq!((at.level, at.shuttle), (l, 0), "level {l}");
        }
        assert!(speed(18, p).is_nan() && shuttle_time(15, 0, p).is_nan());
        // As the screens show it.
        assert_eq!(speeds_text(p), "UK police test");
        assert_eq!(p.short(), "Police 15m");
        assert_eq!(speed_text_for(speed(1, p), p), "7.9");
        assert_eq!(speed_text_for(speed(2, p), p), "8.4");
        assert_eq!(speed_text_for(speed(4, p), p), "9.4");
        assert_eq!(speed_text_for(speed(5, p), p), "9.9");
        assert_eq!(speed_text_for(speed(17, p), p), "15.8");
        assert_eq!(speed_text_for(8.75, Prog::STANDARD), "8.75");
        // Which watch can run it: one that says police (0.0.8).
        assert!(p.is_police() && !p.is_custom() && !Prog::STANDARD.is_police());
        assert!(!is_classic(15, p));
        let (old, live, police) = (
            watch_presets(None, false),
            watch_presets(None, false),
            watch_presets(None, true),
        );
        assert!(watch_takes(15, p, can(true, police)));
        assert!(!watch_takes(15, p, can(true, live)) && !watch_takes(15, p, can(false, old)));
        assert!(watch_takes(18, Prog::STANDARD, can(true, live)));
        assert!(watch_takes(20, Prog::STANDARD, can(false, old)));
        assert!(!watch_takes(18, Prog::STANDARD, can(false, old)));
    }

    fn table(s: &str) -> Prog {
        Prog::parse_text(s).unwrap_or_else(|| panic!("{s:?}"))
    }

    /// A custom table in its one form: parsed and printed back, as text,
    /// as JSON and as a JSON string in a line; only canonical strings.
    #[test]
    fn a_custom_table_is_one_string_everywhere() {
        for s in [
            "t8.5x7;9x8;9.5x8;10x9",
            "t10x10",
            "t3x1",
            "t25x99",
            "t8.25x7;8.75x12;9.01x8",
            "t12x5;11.5x6",
        ] {
            let p = table(s);
            assert!(p.is_table() && p.is_own() && !p.is_custom() && p.is_valid());
            assert_eq!(p.text(), s);
            assert_eq!(p.to_string(), s);
            assert_eq!(p.json_text(), format!("\"{s}\""));
            assert_eq!(p.json(), Value::from(s));
            assert_eq!(Prog::from_json(&p.json()), Some(p));
            let v: Value = serde_json::from_str(&p.json_text()).unwrap();
            assert_eq!(Prog::from_json(&v), Some(p));
            assert_eq!(p.short(), "Table");
        }
        // 21 levels, each a different number of shuttles: about 190
        // characters, no comma, quote or space.
        let levels: Vec<(f64, u32)> = (0..21)
            .map(|i| (8.25 + 0.75 * f64::from(i), 7 + (i * 5) % 11))
            .collect();
        let t = Table::new(&levels).unwrap();
        let s = t.text();
        assert!(s.len() < 200 && !s.contains([',', '"', ' ']), "{s}");
        assert_eq!(Table::parse(&s), Some(t));
        assert_eq!(t.levels(), 21);
        assert_eq!(t.iter().collect::<Vec<_>>(), levels);
        // Every bad string is refused, one by one.
        let mut too_many = s.clone();
        too_many.push_str(";9x8");
        for bad in [
            too_many.as_str(),
            "t",
            "t;",
            "t8.5x7;",
            "t;8.5x7",
            "t8.5x7;;9x8",
            "t2.99x7",
            "t25.01x7",
            "t8.5x0",
            "t8.5x100",
            "t8.50x7",
            "t08.5x7",
            "t8.5x07",
            "t8.5X7",
            "t8.5x7.0",
            "t8.5",
            "tx7",
            "t8.5x",
            "t8.5x-1",
            "t8.123x7",
            "t1e1x7",
            "t8.5x7 ",
            " t8.5x7",
            "T8.5x7",
            "t8,5x7",
            "t8.x7",
            "t.5x7",
        ] {
            assert_eq!(Prog::parse_text(bad), None, "{bad:?}");
            assert_eq!(Prog::from_json(&Value::from(bad)), None, "{bad:?}");
        }
        // A string that isn't a table is no progression in JSON either.
        for bad in ["0", "8.5+0.25", ""] {
            assert_eq!(Prog::from_json(&Value::from(bad)), None, "{bad:?}");
        }
        // Rounded to 2 decimals on the way in; out of range is none.
        assert_eq!(Table::new(&[(8.504, 7)]).unwrap().text(), "t8.5x7");
        assert_eq!(Table::new(&[]), None);
        assert_eq!(Table::new(&[(f64::NAN, 7)]), None);
        assert_eq!(Table::new(&[(2.994, 7)]), None);
        assert_eq!(Table::new(&vec![(9.0, 8); 22]), None);
        // After the presets and custom speeds, in order.
        let mut all = vec![
            table("t9x8"),
            custom(8.5, 0.25),
            table("t8.5x9"),
            pr(0),
            table("t8.5x7"),
        ];
        all.sort();
        assert_eq!(
            all,
            [
                pr(0),
                custom(8.5, 0.25),
                table("t8.5x7"),
                table("t8.5x9"),
                table("t9x8")
            ]
        );
        assert_eq!(format!("{:?}", table("t9x8")), "Table(Table(t9x8))");
    }

    /// The engine on a table: every level's shuttles and seconds worked out
    /// here, on 20 m and another course, its end after the last level, and
    /// the results at the boundaries.
    #[test]
    fn the_tables_on_a_custom_table() {
        let p = table("t8.5x7;9x8;9.5x8");
        assert_eq!(levels(p), 3);
        for m in [20, 15, 18, 0] {
            assert_eq!(shuttles(m, p), [7, 8, 8], "the same on every course");
        }
        assert_eq!(course_for(18, p), 18);
        assert_eq!([1, 2, 3].map(|l| speed(l, p)), [8.5, 9.0, 9.5]);
        assert!(speed(4, p).is_nan() && speed(0, p).is_nan());
        assert_eq!(shuttle_time(20, 2, p), 8.0);
        assert_eq!(shuttle_time(18, 1, p), 18.0 * 3.6 / 8.5);
        // 20 m: level 1 is 7 shuttles at 8.47 s, level 2 8 at 8 s, level 3
        // 8 at 7.58 s, the same sums a shuttle at a time.
        let sum = |m: u32, l: u32, n: u32| {
            let mut at = 0.0;
            for _ in 0..n {
                at += f64::from(m) * 3.6 / speed(l, p);
            }
            at
        };
        for m in [20, 18] {
            let mut at = 0.0;
            for (l, n) in [(1, 7), (2, 8), (3, 8)] {
                assert_eq!(level_start(m, l, p), at, "{m} m level {l}");
                let mut t = at;
                for _ in 0..n {
                    t += f64::from(m) * 3.6 / speed(l, p);
                }
                at = t;
            }
            assert_eq!(test_length(m, p), at);
            assert!((test_length(m, p) - sum(m, 1, 7) - sum(m, 2, 8) - sum(m, 3, 8)).abs() < 1e-9);
            // The end after level 3: 3.8, 23 shuttles.
            let end = position(m, at, p);
            assert!(end.done);
            assert_eq!((end.level, end.shuttle, end.total), (3, 8, 23));
            assert_eq!(
                result(m, &end, p),
                Score {
                    level: 3,
                    shuttle: 8
                }
            );
            let last = position(m, at - 0.01, p);
            assert_eq!((last.level, last.shuttle, last.done), (3, 7, false));
            assert_eq!(
                result(m, &last, p),
                Score {
                    level: 3,
                    shuttle: 7
                }
            );
            // Level 2's start: 1.7 done, none of 2 yet, so level 2 reached.
            let two = level_start(m, 2, p);
            let at2 = position(m, two, p);
            assert_eq!((at2.level, at2.shuttle, at2.total), (2, 0, 7));
            assert_eq!(
                result(m, &at2, p),
                Score {
                    level: 2,
                    shuttle: 0
                }
            );
            let before = position(m, two - 1e-6, p);
            assert_eq!(
                result(m, &before, p),
                Score {
                    level: 1,
                    shuttle: 6
                }
            );
            assert_eq!(total_shuttles(m, 3, 8, p), 23);
            assert_eq!(boundaries(m, p).len(), 24);
        }
        // One level, and 21 with uneven shuttles.
        let one = table("t10x10");
        assert_eq!((levels(one), shuttles(20, one)), (1, vec![10]));
        assert_eq!(position(20, 1e9, one).total, 10);
        assert_eq!(
            result(20, &position(20, 1e9, one), one),
            Score {
                level: 1,
                shuttle: 10
            }
        );
        let uneven: Vec<(f64, u32)> = (0..21)
            .map(|i| (8.0 + 0.5 * f64::from(i), 3 + (i * 7) % 13))
            .collect();
        let big = Prog::Table(Table::new(&uneven).unwrap());
        assert_eq!(levels(big), 21);
        let n: Vec<u32> = uneven.iter().map(|&(_, n)| n).collect();
        assert_eq!(shuttles(25, big), n);
        assert_eq!(position(25, 1e9, big).total, n.iter().sum::<u32>());
        for l in 1..=21 {
            let at = position(25, level_start(25, l, big) + 1e-9, big);
            assert_eq!((at.level, at.shuttle), (l, 0), "level {l}");
        }
        // What the screens say.
        assert_eq!(speeds_text(p), "Custom table, 8.5, 9.0, 9.5 kmh");
        assert_eq!(speeds_text(big), "Custom table, 8.0, 8.5, 9.0... kmh");
        assert_eq!(speeds_text(one), "Custom table, 10.0 kmh");
        assert!(!is_classic(20, p));
        // Only a watch that says table takes one.
        let can = |table| Can {
            live: true,
            presets: 5,
            table,
            alt: 0,
            iv: false,
        };
        assert!(watch_takes(20, p, can(true)) && watch_takes(18, p, can(true)));
        assert!(!watch_takes(20, p, can(false)));
        assert!(watch_takes(20, Prog::STANDARD, can(false)));
    }

    /// Edits: a table made from custom speeds is exactly the levels they
    /// showed; a level changed moves only what comes after it; a level
    /// added continues from the last, and the last can go, down to one.
    #[test]
    fn a_table_made_from_custom_speeds_and_edited() {
        for (m, p) in [
            (20, custom(8.5, 0.25)),
            (15, custom(6.0, 0.75)),
            (18, custom(10.0, 0.0)),
            (20, custom(8.5, 0.5)),
            (25, pr(4)),
        ] {
            let t = Prog::Table(Table::of(m, p));
            assert_eq!(shuttles(m, t), shuttles(m, p), "{m} m {p}");
            for l in 1..=LEVELS {
                assert_eq!(speed_text(speed(l, t)), speed_text(speed(l, p)));
                assert!((level_start(m, l, t) - level_start(m, l, p)).abs() < 1e-6);
            }
            assert_eq!(Table::of(m, t), Table::of(m, p), "a table is itself");
        }
        // Custom speeds past 25 km/h: those levels can't be a table's.
        let fast = custom(14.0, 2.0);
        let t = Table::of(20, fast);
        assert_eq!(t.levels(), 6, "14 to 24 kmh");
        assert_eq!(t.speed(6), 24.0);
        // A level changed: those after it start later by what it gained.
        let t = Table::of(20, custom(8.5, 0.5));
        let n2 = t.shuttles(2);
        let edited = Prog::Table(t.with_level(2, 9.0, n2 + 4).unwrap());
        let was = Prog::Table(t);
        assert_eq!(level_start(20, 2, edited), level_start(20, 2, was));
        for l in 3..=22 {
            let d = level_start(20, l, edited) - level_start(20, l, was);
            assert!((d - 32.0).abs() < 1e-9, "level {l}: {d}");
        }
        assert_eq!(t.with_level(2, 9.0, 0), None);
        assert_eq!(t.with_level(2, 25.5, 8), None);
        assert_eq!(t.with_level(23, 9.0, 8), None, "past one after the last");
        assert_eq!(t.with_level(22, 9.0, 8), None, "past 21 levels");
        // Add a level: the last's speed and step, the one-minute rule.
        let three = Table::parse("t8.5x7;9x8;9.5x8").unwrap();
        assert_eq!(three.next_level(20), Some((10.0, 9)));
        assert_eq!(three.next_level(15), Some((10.0, minute_rule(15, 10.0))));
        let down = Table::parse("t10x9;9.5x8").unwrap();
        assert_eq!(down.next_level(20), Some((9.0, 8)));
        assert_eq!(Table::parse("t9x8").unwrap().next_level(20), Some((9.5, 8)));
        assert_eq!(
            Table::parse("t25x16;24.5x16").unwrap().next_level(20),
            Some((24.0, 21))
        );
        assert_eq!(
            Table::parse("t3x2;3.5x2").unwrap().next_level(100),
            Some((4.0, 1))
        );
        assert_eq!(
            Table::parse("t24.5x16;25x16").unwrap().next_level(20),
            Some((25.0, 21))
        );
        assert_eq!(t.next_level(20), None, "21 levels");
        let four = three.with_level(4, 10.0, 9).unwrap();
        assert_eq!(four.text(), "t8.5x7;9x8;9.5x8;10x9");
        assert_eq!(four.without_last(), Some(three));
        assert_eq!(Table::parse("t9x8").unwrap().without_last(), None);
        // The rule: the fewest shuttles over a minute.
        for v in [3.0, 8.5, 12.25, 25.0] {
            for m in [5, 20, 100] {
                let n = minute_rule(m, v);
                let each = f64::from(m) * 3.6 / v;
                assert!(f64::from(n) * each > 60.0 || n == 99);
                assert!(f64::from(n - 1) * each <= 60.0 || n == 1);
            }
        }
    }

    /// Alternating levels: a test stopped in a step back got further than
    /// the level before it, by its distance, and not as far as the next.
    #[test]
    fn a_point_says_how_far_into_a_step_back() {
        let p = pr(0).with_alt(Alt::new(2, 50));
        // At every shuttle's end, further than at the one before.
        let mut last = Point::default();
        for b in &boundaries(20, p)[1..] {
            let pos = position(20, b.t + 1e-6, p);
            let point = Point::of(20, p, result(20, &pos, p), pos.total * 20);
            assert!(point > last, "{last:?} then {point:?}");
            assert_eq!(point.total(20, p), pos.total, "{point:?}");
            last = point;
        }
        let at = |level, shuttle, shuttles: u32| {
            Point::of(20, p, Score { level, shuttle }, shuttles * 20)
                .text(&super::shuttles(20, p), p.alt())
        };
        // 40 to the end of level 4, 4 in the step back to level 2.
        assert_eq!((at(5, 0, 40), at(5, 0, 41)), ("4.9".into(), "4.9+1".into()));
        assert_eq!((at(5, 0, 43), at(5, 0, 44)), ("4.9+3".into(), "5.0".into()));
        assert_eq!((at(5, 1, 45), at(2, 0, 7)), ("5.1".into(), "2.0".into()));
        // (Level 2 has 8 shuttles; the last level has no step back after it.)
        assert_eq!((at(3, 0, 16), at(0, 0, 0)), ("2.8+1".into(), "0.0".into()));
        // None in any other test, whatever its distance.
        let score = Score {
            level: 5,
            shuttle: 0,
        };
        assert_eq!(Point::of(20, pr(0), score, 9999), score.into());
    }

    #[test]
    fn scores_and_totals() {
        let s = Score {
            level: 9,
            shuttle: 4,
        };
        assert_eq!(s.text(), "9.4");
        assert_eq!(Score::default().text(), "0.0");
        assert_eq!(total_shuttles(20, 1, 3, pr(0)), 3);
        assert_eq!(total_shuttles(20, 2, 0, pr(0)), 7);
        assert_eq!(
            total_shuttles(20, 9, 4, pr(0)),
            7 + 8 + 8 + 9 + 9 + 10 + 10 + 11 + 4
        );
        assert_eq!(total_shuttles(15, 3, 5, pr(0)), 9 + 10 + 5);
        assert_eq!(total_shuttles(20, 0, 0, pr(0)), 0);
        // The other progressions count their own tables (node: 73, 95, 80, 103).
        assert_eq!(total_shuttles(20, 9, 4, pr(1)), 73);
        assert_eq!(total_shuttles(15, 9, 4, pr(1)), 95);
        assert_eq!(total_shuttles(20, 9, 4, pr(2)), 80);
        assert_eq!(total_shuttles(15, 9, 4, pr(2)), 103);
        // A whole test is every shuttle: what position counts at the end.
        for p in [pr(0), pr(1), pr(2), custom(6.0, 1.0)] {
            for m in [20, 15, 25] {
                let last = *shuttles(m, p).last().unwrap();
                assert_eq!(
                    total_shuttles(m, LEVELS, last, p),
                    position(m, 1e9, p).total,
                    "{m} m {p}"
                );
            }
        }
        assert_eq!(total_shuttles(20, 99, 0, pr(0)), 247);
        assert_eq!(total_shuttles(20, 99, 0, pr(2)), 256);
        // Results on the same course rank by it.
        assert!(total_shuttles(20, 9, 1, pr(0)) > total_shuttles(20, 8, 11, pr(0)));
    }

    #[test]
    fn a_score_is_its_level_and_the_share_of_its_shuttles() {
        let pr = Prog::Preset;
        // 7.5 of level 7's 10 on 20 m is halfway up 7; its end, 7.10, is 8.
        assert_eq!(shuttles(20, pr(0))[6], 10);
        assert_eq!(level_position(20, 7, 5, pr(0)), 7.5);
        assert_eq!(level_position(20, 7, 10, pr(0)), 8.0);
        assert_eq!(level_position(20, 8, 0, pr(0)), 8.0);
        assert_eq!(level_position(20, 0, 0, pr(0)), 0.0);
        // Each test on its own table: 15 m's level 7 has more shuttles.
        let n = shuttles(15, pr(0))[6];
        assert_eq!(level_position(15, 7, 5, pr(0)), 7.0 + 5.0 / f64::from(n));
        // Never past the level's end, nor off the table's.
        assert_eq!(level_position(20, 7, 99, pr(0)), 8.0);
        assert_eq!(level_position(20, 99, 3, pr(0)), 99.0);
        // In step with the shuttles run, on every course and progression.
        for m in [15, 20, 25] {
            for p in [pr(0), pr(1), pr(2), pr(4), Prog::POLICE] {
                let tab = shuttles(m, p);
                let mut last = -1.0;
                for (i, &n) in tab.iter().enumerate() {
                    for s in 1..=n {
                        let y = level_position(m, i as u32 + 1, s, p);
                        assert!(y > last, "{m} m {p:?} {}.{s}", i + 1);
                        last = y;
                    }
                }
            }
        }
    }

    /// The scores an edit may give are exactly those a test scores at some
    /// time: 0.0, then each shuttle's end (a level's last is that level's,
    /// not the next one's 0), up to the end; one each, a shuttle apart.
    #[test]
    fn the_scores_a_test_can_have() {
        let table = Prog::parse_text("t12x2;14.4x1;18x2").unwrap();
        for (m, p) in [
            (20, pr(0)),
            (15, pr(0)),
            (20, pr(4)),
            (18, custom(8.5, 0.25)),
            (15, Prog::POLICE),
            (10, table),
        ] {
            let mut scored = vec![Score::default()];
            for b in boundaries(m, p) {
                let s = result(m, &position(m, b.t + 1e-6, p), p);
                if scored.last() != Some(&s) {
                    scored.push(s);
                }
            }
            let end = result(m, &position(m, 1e9, p), p);
            assert_eq!(scored.last(), Some(&end), "{m} m {p}");
            assert_eq!(end, top_score(m, p), "{m} m {p}");
            let tab = shuttles(m, p);
            assert_eq!(
                scored.len() as u32,
                1 + tab.iter().sum::<u32>(),
                "{m} m {p}"
            );
            for (i, s) in scored.iter().enumerate() {
                assert!(is_score(m, *s, p), "{m} m {p}: {}", s.text());
                assert_eq!(
                    total_shuttles(m, s.level, s.shuttle, p),
                    i as u32,
                    "{m} m {p}: {}",
                    s.text()
                );
            }
            let at = |level, shuttle| Score { level, shuttle };
            let last = tab.len() as u32;
            // A level run to its end, as a watch before 0.0.19 scored it
            // and as edits go to the watch: the next level's 0.
            for l in 1..last {
                let end = at(l, tab[l as usize - 1]);
                assert!(is_score(m, end, p), "{m} m {p}: {}", end.text());
                assert_eq!(canonical(m, end, p), at(l + 1, 0), "{m} m {p}");
                assert_eq!(sent(m, at(l + 1, 0), p), end, "{m} m {p}");
                assert_eq!(
                    total_shuttles(m, l, tab[l as usize - 1], p),
                    total_shuttles(m, l + 1, 0, p)
                );
            }
            for s in &scored {
                assert_eq!(canonical(m, *s, p), *s, "{m} m {p}: {}", s.text());
                assert_eq!(canonical(m, sent(m, *s, p), p), *s, "{m} m {p}");
                assert_eq!(clamp_score(m, *s, p), *s, "{m} m {p}: {}", s.text());
            }
            for s in [
                at(0, 1),
                at(1, 0),
                at(last, tab[tab.len() - 1] + 1),
                at(last + 1, 1),
                at(1, tab[0] + 1),
            ] {
                assert!(!is_score(m, s, p), "{m} m {p}: {} isn't one", s.text());
            }
            // The shuttle brought into the level a change of level gives.
            assert_eq!(clamp_score(m, at(0, 5), p), at(0, 0));
            assert_eq!(clamp_score(m, at(1, 0), p), at(1, 1));
            let one_top = if last > 1 { tab[0] - 1 } else { tab[0] };
            assert_eq!(clamp_score(m, at(1, 99), p), at(1, one_top));
            if last > 1 {
                assert_eq!(clamp_score(m, at(2, 0), p), at(2, 0));
            }
            assert_eq!(clamp_score(m, at(last + 3, 1), p), at(last, 1));
        }
        // The police test's top is 17.14 on any course it's asked for on.
        assert_eq!(top_score(20, Prog::POLICE).text(), "17.14");
        assert_eq!(top_score(20, pr(0)).text(), "21.16");
        assert_eq!(top_score(10, table).text(), "3.2");
    }

    /// Chris's example: "lvl 1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4", 2 levels back
    /// for half of each, rounded; the last level has no step back after it.
    #[test]
    fn alternating_levels_step_back_after_each_new_one() {
        let p = Prog::STANDARD.with_alt(Alt::new(2, 50));
        let run = stages(20, p);
        let levels: Vec<u32> = run.iter().map(|s| s.level).collect();
        assert_eq!(levels[..11], [1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4]);
        // Of 7, 8, 8 and 9 shuttles.
        let shuttles: Vec<u32> = run.iter().map(|s| s.shuttles).collect();
        assert_eq!(shuttles[..11], [7, 8, 4, 8, 4, 9, 4, 9, 4, 10, 5]);
        assert_eq!(levels[levels.len() - 3..], [20, 18, 21]);
        let backs: Vec<_> = run.iter().filter_map(|s| s.back_from).collect();
        assert_eq!(backs, (2..=20).collect::<Vec<u32>>());
        // Not alternating, each level once.
        assert!(
            (1..)
                .zip(stages(20, Prog::STANDARD))
                .all(|(l, s)| (s.level, s.back_from) == (l, None))
        );
        // Rounded to the nearest, a half up, never none.
        let of = |pct, n| Alt::new(2, pct).unwrap().shuttles(n);
        assert_eq!([of(50, 7), of(50, 9), of(33, 9), of(1, 7)], [4, 5, 3, 1]);
        assert_eq!([of(100, 7), of(25, 10), of(24, 10)], [7, 3, 2]);
        assert_eq!([of(150, 7), of(200, 7), of(200, 99)], [11, 14, 198]);
        assert_eq!((Alt::new(2, 0), Alt::new(2, 201)), (None, None));
        // Too short for a step back.
        let two = Prog::Table(Table::parse("t8.5x7;9x8").unwrap()).with_alt(Alt::new(1, 50));
        assert_eq!(stages(20, two).len(), 2);
        // What the screens say, and it's a test type of its own.
        assert_eq!(
            speeds_text(p),
            "8.0, 9.0, 9.5... kmh · alternating (2 back, 50%)"
        );
        assert_ne!(p, Prog::STANDARD);
        assert_eq!((p.base(), p.alt()), (Prog::STANDARD, Alt::new(2, 50)));
        assert_eq!(p.with_alt(None), Prog::STANDARD);
        let police = Prog::POLICE.with_alt(Alt::new(2, 50));
        assert!(police.is_police() && course_for(20, police) == 15);
        // Only a watch that says it can takes one.
        let new = Can {
            alt: 100,
            ..can(true, 6)
        };
        assert!(watch_takes(20, p, new) && !watch_takes(20, p, can(true, 6)));
        // (And a step back no longer than it says.)
        let long = p.with_alt(Alt::new(2, 105));
        assert!(!watch_takes(20, long, new));
        assert!(watch_takes(20, long, Can { alt: 200, ..new }));
        assert!(!watch_takes(20, two, new), "nor a table from no such watch");
    }

    /// Only the new levels score: stopped in a step back, the level before
    /// it was run to its end; its shuttles count in the distance.
    #[test]
    fn a_step_back_scores_nothing() {
        let p = Prog::STANDARD.with_alt(Alt::new(2, 50));
        let at = |t| {
            let pos = position(20, t, p);
            (result(20, &pos, p).text(), pos.total)
        };
        let end = level_end(20, 3, p);
        // Levels 1, 2, 1 for 4 and 3.
        assert_eq!(at(end - 0.1), ("3.7".into(), 26));
        assert_eq!(at(end + 0.1), ("4.0".into(), 27));
        assert_eq!(at(level_start(20, 4, p) - 0.1), ("4.0".into(), 30));
        assert_eq!(at(level_start(20, 4, p) + 0.1), ("4.0".into(), 31));
        assert_eq!(total_shuttles(20, 4, 0, p), 27);
        assert_eq!(total_shuttles(20, 4, 1, p), 32);
        let d = shuttle_time(20, 1, p);
        assert!((level_start(20, 4, p) - end - 4.0 * d).abs() < 1e-9);
        // The whole test.
        assert_eq!(at(1e9).0, "21.16");
        assert_eq!(top_score(20, p).text(), "21.16");
    }
}
