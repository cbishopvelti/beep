//! The level tables, as the watch's `lib.js` has them (between its
//! `TABLES_START` and `TABLES_END` marks): the speed of each level, how long
//! a shuttle takes, how many shuttles each level has on an `m` metre
//! course, where a test is at a time since its start, and the result it
//! scores there, for each speed progression ([`Prog`]: one of the watch's
//! presets, `PROGS`, or custom speeds set on the phone).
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
//! the rule the standard 20 m table follows).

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

/// The preset speed progressions, by index: the speed of level 1, then of
/// level 2, km/h; every level after adds 0.5. `lib.js` `PROGS`.
///
/// - 0: 8.0, 9.0, 9.5... the standard 20 m beep test (the default, and all
///   a watch from before the Speeds setting has);
/// - 1: 8.0, 8.5, 9.0... Leger & Lambert's original (1982);
/// - 2: 8.5, 9.5, 10.0...
pub const PROGRESSIONS: [[f64; 2]; 3] = [[8.0, 9.0], [8.0, 8.5], [8.5, 9.5]];

/// The levels in every table.
pub const LEVELS: u32 = 21;

/// The range of a custom progression's starting speed (km/h at level 1)
/// and its increase per level (km/h), as the watch takes them.
pub const START_RANGE: (f64, f64) = (3.0, 25.0);
pub const INC_RANGE: (f64, f64) = (0.0, 5.0);

/// Whether `p` is one of [`PROGRESSIONS`].
pub fn is_progression(p: u32) -> bool {
    (p as usize) < PROGRESSIONS.len()
}

/// A speed progression: one of the watch's presets ([`PROGRESSIONS`], by
/// index), or custom speeds: `start` km/h at level 1 and `inc` km/h more
/// each level after (`start + inc * (l - 1)`), each rounded to 2 decimals.
///
/// It travels in two forms:
///
/// - as text ([`Prog::text`], [`Prog::parse_text`]) in the watch's `state`
///   and `live` events and the fifth field of a log's `start` line: a
///   preset is its index (`"0"`), a custom one `<start>+<inc>` with
///   JavaScript's `String(n)` numbers (`"8.5+0.25"`, `"10+0"`);
/// - as JSON ([`Prog::json`], [`Prog::from_json`]) in the phone's
///   `beeptest-set` and `beeptest-start` lines, history entries and the
///   store: a number, or `[start, inc]`.
///
/// Made through [`Prog::preset`], [`Prog::custom`] or one of the parsers, a
/// `Prog` is always valid (a preset that exists, finite custom speeds in
/// range), so it is `Eq` and `Ord` (presets first, by index, then custom
/// ones by start and increase), and can key a map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Prog {
    /// An index into [`PROGRESSIONS`].
    Preset(u32),
    /// Custom speeds, km/h.
    Custom { start: f64, inc: f64 },
}

impl Eq for Prog {}

impl Ord for Prog {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Prog::Preset(a), Prog::Preset(b)) => a.cmp(b),
            (Prog::Preset(_), Prog::Custom { .. }) => Ordering::Less,
            (Prog::Custom { .. }, Prog::Preset(_)) => Ordering::Greater,
            (Prog::Custom { start: a, inc: b }, Prog::Custom { start: c, inc: d }) => {
                a.total_cmp(c).then(b.total_cmp(d))
            }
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

    /// Whether it is one the watch can run: a preset that exists, or custom
    /// speeds in range, rounded to 2 decimals.
    pub fn is_valid(self) -> bool {
        match self {
            Prog::Preset(i) => is_progression(i),
            Prog::Custom { start, inc } => Prog::custom(start, inc) == Some(self),
        }
    }

    /// Whether it is custom speeds (a watch app without the live link, from
    /// before 0.0.7, has only the presets).
    pub fn is_custom(self) -> bool {
        matches!(self, Prog::Custom { .. })
    }

    /// The text form: `"0"`, `"8.5+0.25"`.
    pub fn text(self) -> String {
        match self {
            Prog::Preset(i) => i.to_string(),
            Prog::Custom { start, inc } => format!(
                "{}+{}",
                crate::beeplog::js_number(start),
                crate::beeplog::js_number(inc)
            ),
        }
    }

    /// Reads the text form: exactly `"0"`, `"1"` or `"2"`, or
    /// `<start>+<inc>` with plain decimals (digits, maybe a point and
    /// digits) in range. Anything else is `None`.
    pub fn parse_text(s: &str) -> Option<Prog> {
        match s {
            "0" | "1" | "2" => Prog::preset(s.parse().ok()?),
            _ => {
                let (a, b) = s.split_once('+')?;
                Prog::custom(decimal(a)?, decimal(b)?)
            }
        }
    }

    /// The JSON form, as the phone writes it in a line: `0`, `[8.5,0.25]`
    /// (JavaScript's `JSON.stringify`, so `8`, not `8.0`).
    pub fn json_text(self) -> String {
        match self {
            Prog::Preset(i) => i.to_string(),
            Prog::Custom { start, inc } => format!(
                "[{},{}]",
                crate::beeplog::js_number(start),
                crate::beeplog::js_number(inc)
            ),
        }
    }

    /// The JSON form as a value, for the phone's own files.
    pub fn json(self) -> Value {
        match self {
            Prog::Preset(i) => Value::from(i),
            Prog::Custom { start, inc } => Value::from(vec![start, inc]),
        }
    }

    /// Reads the JSON form: a whole number that is a preset's index (`1`,
    /// `1.0`; not `1.5`, `"1"` or `-1`), or `[start, inc]`, two numbers in
    /// range. Anything else is `None`.
    pub fn from_json(v: &Value) -> Option<Prog> {
        match v {
            Value::Number(n) => {
                let n = n.as_f64()?;
                (n.fract() == 0.0 && (0.0..1e9).contains(&n))
                    .then(|| Prog::preset(n as u32))
                    .flatten()
            }
            Value::Array(a) if a.len() == 2 => Prog::custom(a[0].as_f64()?, a[1].as_f64()?),
            _ => None,
        }
    }

    /// How the watch's Speeds menu says it: a preset's first two speeds,
    /// "8, 8.5"; custom speeds as their start and increase, "8.5 +0.25".
    pub fn short(self) -> String {
        match self {
            Prog::Preset(i) => {
                let [a, b] = PROGRESSIONS
                    .get(i as usize)
                    .copied()
                    .unwrap_or(PROGRESSIONS[0]);
                format!("{a}, {b}")
            }
            Prog::Custom { start, inc } => format!(
                "{} +{}",
                crate::beeplog::js_number(start),
                crate::beeplog::js_number(inc)
            ),
        }
    }
}

impl fmt::Display for Prog {
    /// The text form ([`Prog::text`]).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

/// Whether a watch app from before the live link (0.0.7) can run a test on
/// an `m` metre course with progression `p`: 15 or 20 m, on a preset.
pub fn is_classic(m: u32, p: Prog) -> bool {
    COURSES.contains(&m) && !p.is_custom()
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

/// The shuttles in each level for an `m` metre course and progression `p`,
/// level 1 first, as `lib.js` `shuttles(m, p)`: the published tables for
/// the standard progression on 20 or 15 m, and for everything else the
/// fewest shuttles that make a level last over a minute. A preset `lib.js`
/// hasn't got is the standard one.
pub fn shuttles(m: u32, p: Prog) -> [u32; LEVELS as usize] {
    let m = course(m);
    let standard = matches!(p, Prog::Preset(i) if i != 1 && i != 2);
    match m {
        20 if standard => SHUTTLES_20,
        15 if standard => SHUTTLES_15,
        _ => {
            let mut tab = [0; LEVELS as usize];
            for (l, n) in (1..).zip(tab.iter_mut()) {
                *n = (60.0 / shuttle_time(m, l, p)).floor() as u32 + 1;
            }
            tab
        }
    }
}

/// The running speed of `level` in progression `p`, km/h, as `lib.js`
/// `speed(l, p)`: for a preset the first speed at level 1, the second at
/// level 2, then 0.5 more a level (a preset it hasn't got is the standard
/// one: 8.0, 9.0, 9.5...); for custom speeds `start + inc * (level - 1)`.
pub fn speed(level: u32, p: Prog) -> f64 {
    match p {
        Prog::Preset(i) => {
            let s = PROGRESSIONS.get(i as usize).unwrap_or(&PROGRESSIONS[0]);
            if level == 1 {
                s[0]
            } else {
                s[1] + 0.5 * (f64::from(level) - 2.0)
            }
        }
        Prog::Custom { start, inc } => start + inc * (f64::from(level) - 1.0),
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

/// The first speeds of progression `p`: "8.0, 8.5, 9.0... km/h" (as the
/// watch's `fmtSpeeds` for the presets; custom speeds with two decimals
/// where they have them, "8.5, 8.75, 9.0... km/h"). What a result's card
/// and page say when it ran on speeds other than the standard ones.
pub fn speeds_text(p: Prog) -> String {
    let s: Vec<String> = (1..=3).map(|l| speed_text(speed(l, p))).collect();
    format!("{}... km/h", s.join(", "))
}

/// How long one shuttle of `level` takes on an `m` metre course in
/// progression `p`, seconds: `m * 3.6 / speed(level, p)`, as `lib.js`
/// `shuttleTime(m, l, p)`.
pub fn shuttle_time(m: u32, level: u32, p: Prog) -> f64 {
    f64::from(m) * 3.6 / speed(level, p)
}

/// When `level` starts, seconds after the start of the test on an `m` metre
/// course in progression `p`: 0 for level 1, the end of the last level for
/// one past the table.
pub fn level_start(m: u32, level: u32, p: Prog) -> f64 {
    // The same sums as `position`, a shuttle at a time.
    let m = course(m);
    let tab = shuttles(m, p);
    let mut at = 0.0;
    for l in 1..level.min(tab.len() as u32 + 1) {
        let d = shuttle_time(m, l, p);
        for _ in 0..tab[l as usize - 1] {
            at += d;
        }
    }
    at
}

/// Where a test is `t` seconds after its start: `lib.js` `position(m, t, p)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    /// The level being run (1 up; the last level once `done`).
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
}

/// Where an `m` metre test in progression `p` is `t` seconds after its
/// start, exactly as `lib.js` `position(m, t, p)` (the same floating point
/// sums, so a boundary falls on the same side). Before the start is the
/// start.
pub fn position(m: u32, t: f64, p: Prog) -> Position {
    let m = course(m);
    let tab = shuttles(m, p);
    let mut at = 0.0;
    let mut total = 0;
    for (l, &n) in (1..).zip(&tab) {
        let d = shuttle_time(m, l, p);
        for s in 0..n {
            if at + d > t {
                return Position {
                    level: l,
                    shuttle: s,
                    total,
                    shuttle_start: at,
                    next_at: at + d,
                    done: false,
                };
            }
            at += d;
            total += 1;
        }
    }
    Position {
        level: tab.len() as u32,
        shuttle: tab[tab.len() - 1],
        total,
        shuttle_start: at,
        next_at: at,
        done: true,
    }
}

/// When each shuttle of an `m` metre test in progression `p` starts, in
/// order, with the end of the test last: the times the cues go (`level` is
/// the level that shuttle is in, `first` whether it is the level's first;
/// the end has `level` 0). The same sums as [`position`].
pub fn boundaries(m: u32, p: Prog) -> Vec<Boundary> {
    let m = course(m);
    let tab = shuttles(m, p);
    let mut out = Vec::with_capacity(tab.iter().sum::<u32>() as usize + 1);
    let mut at = 0.0;
    for (l, &n) in (1..).zip(&tab) {
        let d = shuttle_time(m, l, p);
        for s in 0..n {
            out.push(Boundary {
                t: at,
                level: l,
                first: s == 0,
            });
            at += d;
        }
    }
    out.push(Boundary {
        t: at,
        level: 0,
        first: false,
    });
    out
}

/// A shuttle's start (or the test's end), from [`boundaries`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boundary {
    /// Seconds after the start.
    pub t: f64,
    /// The level the shuttle is in; 0 for the end of the test.
    pub level: u32,
    /// The first shuttle of its level.
    pub first: bool,
}

/// How long a whole test lasts, seconds: when the last level ends.
pub fn test_length(m: u32, p: Prog) -> f64 {
    level_start(m, LEVELS + 1, p)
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

/// The result scored at position `pos` on an `m` metre course in
/// progression `p`, as `lib.js` `result(m, pos, p)`: the last fully
/// completed shuttle (the end of the last level once `done`; the end of the
/// level before when none of this one is done yet).
pub fn result(m: u32, pos: &Position, p: Prog) -> Score {
    let tab = shuttles(m, p);
    if pos.done {
        Score {
            level: tab.len() as u32,
            shuttle: tab[tab.len() - 1],
        }
    } else if pos.shuttle > 0 {
        Score {
            level: pos.level,
            shuttle: pos.shuttle,
        }
    } else if pos.level > 1 {
        Score {
            level: pos.level - 1,
            shuttle: tab.get(pos.level as usize - 2).copied().unwrap_or(0),
        }
    } else {
        Score::default()
    }
}

/// Shuttles completed in all, for a result of `level.shuttle` on an `m`
/// metre course in progression `p`: every shuttle of the levels before,
/// plus `shuttle`. What the progress chart plots, for results on the same
/// course and progression.
pub fn total_shuttles(m: u32, level: u32, shuttle: u32, p: Prog) -> u32 {
    let tab = shuttles(m, p);
    let before = (level.saturating_sub(1) as usize).min(tab.len());
    tab[..before].iter().sum::<u32>().saturating_add(shuttle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(level: u32, shuttle: u32, total: u32, start: f64, next: f64, done: bool) -> Position {
        Position {
            level,
            shuttle,
            total,
            shuttle_start: start,
            next_at: next,
            done,
        }
    }

    fn pr(i: u32) -> Prog {
        Prog::Preset(i)
    }

    fn custom(start: f64, inc: f64) -> Prog {
        Prog::custom(start, inc).unwrap()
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
            (20, 0, 63.0, pos(2, 0, 7, 63.0, 71.0, false), (1, 7)),
            (20, 0, 200.5, pos(4, 1, 24, 194.8315789473683, 202.0315789473683, false), (4, 1)),
            (20, 0, 1e9, pos(21, 16, 247, 1321.1501661580282, 1321.1501661580282, true), (21, 16)),
            (15, 0, 6.75, pos(1, 1, 1, 6.75, 13.5, false), (1, 1)),
            (15, 0, 1234.5, pos(21, 0, 302, 1234.373306924307, 1237.2922258432259, false), (20, 20)),
            (15, 0, 1e9, pos(21, 21, 323, 1295.6706042216051, 1295.6706042216051, true), (21, 21)),
            // 8.0, 8.5, 9.0...
            (20, 1, 63.0, pos(2, 0, 7, 63.0, 71.47058823529412, false), (1, 7)),
            (20, 1, 200.5, pos(4, 0, 23, 194.76470588235293, 202.34365325077397, false), (3, 8)),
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
        assert_eq!(speeds(3), speeds(0));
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
        assert!(is_progression(2) && !is_progression(3));
        assert_eq!(speeds_text(pr(0)), "8.0, 9.0, 9.5... km/h");
        assert_eq!(speeds_text(pr(1)), "8.0, 8.5, 9.0... km/h");
        assert_eq!(speeds_text(pr(2)), "8.5, 9.5, 10.0... km/h");
        assert_eq!(speeds_text(custom(8.5, 0.25)), "8.5, 8.75, 9.0... km/h");
        assert_eq!(speeds_text(custom(10.0, 0.0)), "10.0, 10.0, 10.0... km/h");
        assert_eq!(speed_text(9.25), "9.25");
        assert_eq!(speed_text(12.0), "12.0");
    }

    #[test]
    fn progressions_as_text_and_json() {
        assert_eq!(Prog::default(), Prog::STANDARD);
        assert_eq!(Prog::preset(2), Some(pr(2)));
        assert_eq!(Prog::preset(3), None);
        for (p, text, json) in [
            (pr(0), "0", "0"),
            (pr(2), "2", "2"),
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
            "3",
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
            "3",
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
        assert!(!pr(3).is_valid());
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
        assert_eq!(custom(8.5, 0.25).short(), "8.5 +0.25");
        // Presets first, then custom ones in order.
        let mut all = vec![
            custom(9.0, 0.5),
            pr(2),
            custom(8.5, 1.0),
            pr(0),
            custom(8.5, 0.25),
        ];
        all.sort();
        assert_eq!(
            all,
            [
                pr(0),
                pr(2),
                custom(8.5, 0.25),
                custom(8.5, 1.0),
                custom(9.0, 0.5)
            ]
        );
        // What a watch without the live link can run.
        assert!(is_classic(20, pr(2)) && is_classic(15, pr(0)));
        assert!(!is_classic(18, pr(0)) && !is_classic(20, custom(8.0, 0.5)));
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
}
