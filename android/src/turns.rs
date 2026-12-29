//! Turn detection on the phone, for a test the phone runs alone: the
//! watch's (`lib.js`, "turn detection") done with the phone's own
//! sensors, when the phone is on the runner (a pocket, an armband, a
//! hand). Auto stop's setting is the same (`TestSettings::miss`): that many
//! beeps in a row reached late (or in the whole test, [`Turns::mt`]) stop
//! the test, scored to the last shuttle reached in time; or, warning only
//! ([`Turns::mw`]), a late beep is cued and the test goes on.
//!
//! **The heading.** Android fuses the gyro, the accelerometer (and, for
//! `ROTATION_VECTOR`, the compass) into the phone's orientation, a
//! quaternion ([`Motion::Turn`]). Turning round at the end of a shuttle
//! turns the body, and the phone on it, half a circle about the vertical:
//! the level (east and north) parts of each of the phone's three axes all
//! change sign. Those six numbers ([`heading`]) are the reading the watch's
//! compass is, so the rest is the watch's: readings put in blocks of
//! [`BLK`] s, [`WIN`] blocks averaged (over a stride's swing), the mean
//! "out" and "back" readings learnt mid-shuttle from the test's own
//! schedule, nothing counted until they're [`SURE`] apart for the spread,
//! and each beep checked [`LATE`] s after it by the middle of the average:
//! facing the next shuttle's way, and turned since the last check. There's
//! no motor to keep out, so no quiet after a cue.
//!
//! **On the runner?** ([`OnYou`]) The accelerometer's size swings with
//! every stride when the phone is carried (several m/s² running) and
//! hardly at all when it's put down. While it's still the phone can't see
//! turns, and no beep counts as missed: a phone left on the floor never
//! stops a test.

use crate::tables::{self, Boundary, Prog};

/// Seconds in a block of readings.
pub const BLK: f64 = 0.25;
/// Blocks averaged.
pub const WIN: usize = 4;
/// Seconds after a beep the runner must have turned by (at the middle of
/// the average: about 2 s really).
pub const LATE: f64 = 1.5;
/// (Half the gap between out and back)² over the spread needed to tell.
pub const SURE: f64 = 4.0;
/// A gap in the readings longer than this starts the average again, s.
const GAP_S: f64 = 3.0;
/// The accelerometer's spread, m/s² (standard deviation of its size over
/// [`STILL_S`]): below this the phone is still, above [`MOVING`] it's
/// being carried.
pub const STILL: f64 = 0.6;
pub const MOVING: f64 = 1.5;
/// How long the phone has to be still to count as put down, s: standing
/// at the line before the start isn't.
pub const STILL_S: f64 = 4.0;
/// The window the accelerometer's spread is taken over, s.
const ACC_S: f64 = 2.0;

/// A reading from the phone's sensors, at `t` (the test's monotonic clock,
/// `crate::run::Clock::mono`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    /// The phone's orientation, a unit quaternion `[x, y, z, w]` (Android's
    /// rotation vector, phone to world).
    Turn { t: f64, q: [f64; 4] },
    /// The accelerometer, m/s², gravity included.
    Accel { t: f64, a: [f64; 3] },
}

impl Motion {
    pub fn t(&self) -> f64 {
        match *self {
            Motion::Turn { t, .. } | Motion::Accel { t, .. } => t,
        }
    }
}

/// The level (east, north) parts of the phone's x, y and z axes, for the
/// orientation `q` (`[x, y, z, w]`, phone to world: the matrix's first two
/// rows, as `SensorManager.getRotationMatrixFromVector` has them).
pub fn heading(q: [f64; 4]) -> [f64; 6] {
    let [x, y, z, w] = q;
    [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y - z * w),
        2.0 * (x * z + y * w),
        2.0 * (x * y + z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z - x * w),
    ]
}

/// Whether the phone is on the runner, as far as the accelerometer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnYou {
    /// Not enough readings yet.
    #[default]
    Unknown,
    /// Swinging with the runner's strides.
    Yes,
    /// Still for [`STILL_S`]: put down. Turns can't be seen.
    No,
}

/// What a reading led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turned {
    /// Beep `k` (the shuttles done when it went) was missed: `x` that
    /// count ([`Turns::count`]).
    Miss { x: u8, k: u32 },
    /// That made `ms` in a row: stop, scored to `g` shuttles (the last beep
    /// reached in time).
    Stop { g: u32 },
}

/// The detector for one test.
#[derive(Debug, Clone)]
pub struct Turns {
    m: u32,
    p: Prog,
    /// Misses in a row that stop the test (1 to 5).
    pub ms: u8,
    /// Misses in the whole test stop it, in a row or not.
    pub mt: bool,
    /// Warnings only: a miss never stops the test.
    pub mw: bool,
    boundaries: Vec<Boundary>,
    /// The block being filled: sums, count, and when it started and ends
    /// (test s).
    cur: ([f64; 6], u32, f64, f64),
    /// The last [`WIN`] blocks: their mean, and when each started.
    win: Vec<([f64; 6], f64)>,
    /// When the last reading came (test s).
    last: Option<f64>,
    /// The mean reading going out (odd shuttles) and back, and how many
    /// each is from.
    a: [f64; 6],
    b: [f64; 6],
    na: u32,
    nb: u32,
    /// The readings' mean squared spread about those.
    v: f64,
    /// The side the runner is on: 1 out, -1 back, 0 can't tell.
    sd: i8,
    /// When they last turned, and when the last beep was checked (test s).
    fl: f64,
    pc: f64,
    /// The next beep to check (the shuttles done when it goes).
    k: u32,
    /// When the last averaged reading was (test s), and the last beep that
    /// went with no readings about it, so can't be told.
    seen: Option<f64>,
    unseen: u32,
    /// Beeps missed in a row.
    pub x: u8,
    /// Beeps missed in the whole test.
    pub n: u8,
    /// The last beep reached in time (shuttles done).
    pub g: u32,
    /// The accelerometer's sizes over the last [`ACC_S`]: (t, |a|).
    acc: Vec<(f64, f64)>,
    /// Since when the phone has been still (test s), while it is.
    still_since: Option<f64>,
    on_you: OnYou,
}

impl Turns {
    /// For a test of `m` metres and speeds `p` that `ms` misses in a row
    /// stop (1 to 5).
    pub fn new(m: u32, p: Prog, ms: u8) -> Turns {
        Turns {
            m,
            p,
            ms,
            mt: false,
            mw: false,
            boundaries: tables::boundaries(m, p),
            cur: ([0.0; 6], 0, 0.0, 0.0),
            win: Vec::with_capacity(WIN + 1),
            last: None,
            a: [0.0; 6],
            b: [0.0; 6],
            na: 0,
            nb: 0,
            v: 0.0,
            sd: 0,
            fl: -1.0,
            pc: 0.0,
            k: 1,
            seen: None,
            unseen: 0,
            x: 0,
            n: 0,
            g: 0,
            acc: Vec::new(),
            still_since: None,
            on_you: OnYou::Unknown,
        }
    }

    /// The misses that count: in the whole test with [`Turns::mt`], else
    /// in a row.
    pub fn count(&self) -> u8 {
        if self.mt { self.n } else { self.x }
    }

    pub fn on_you(&self) -> OnYou {
        self.on_you
    }

    /// It can tell the runner's turns: out and back are far enough apart,
    /// and the phone is on them.
    pub fn sure(&self) -> bool {
        self.sd != 0 && self.on_you != OnYou::No
    }

    /// When the beep after `g` shuttles went, test s.
    pub fn beep_at(&self, g: u32) -> f64 {
        self.boundaries
            .get(g as usize)
            .or(self.boundaries.last())
            .map_or(0.0, |b| b.t)
    }

    /// The test goes on at `t` after a pause: the runner may have turned any
    /// way in it, so the next beep can't be told.
    pub fn resumed(&mut self, t: f64) {
        self.unseen = tables::position(self.m, t, self.p).total + 1;
        self.sd = 0;
        self.last = None;
    }

    /// A reading, `t` s into the test (negative in the countdown).
    pub fn motion(&mut self, r: &Motion, t: f64) -> Option<Turned> {
        match *r {
            Motion::Accel { a, .. } => {
                self.accel(t, (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt());
                None
            }
            Motion::Turn { q, .. } => self.reading(heading(q), t),
        }
    }

    fn accel(&mut self, t: f64, size: f64) {
        self.acc.push((t, size));
        let from = self.acc.partition_point(|&(at, _)| at < t - ACC_S);
        self.acc.drain(..from);
        // Over most of the window, at least.
        if self.acc.len() < 10 || t - self.acc[0].0 < ACC_S * 0.75 {
            return;
        }
        let n = self.acc.len() as f64;
        let mean = self.acc.iter().map(|a| a.1).sum::<f64>() / n;
        let sd = (self.acc.iter().map(|a| (a.1 - mean).powi(2)).sum::<f64>() / n).sqrt();
        if sd > MOVING {
            self.on_you = OnYou::Yes;
            self.still_since = None;
        } else if sd < STILL {
            // (Before the start it's the line, not put down.)
            let since = *self.still_since.get_or_insert(t);
            if t >= 0.0 && t - since.max(0.0) >= STILL_S {
                self.on_you = OnYou::No;
            }
        } else {
            self.still_since = None;
        }
    }

    fn reading(&mut self, v: [f64; 6], t: f64) -> Option<Turned> {
        if self.last.is_none_or(|l| t - l > GAP_S || t < l) {
            self.win.clear();
            self.cur = ([0.0; 6], 0, t, t + BLK);
        }
        self.last = Some(t);
        let mut out = None;
        if t >= self.cur.3 {
            let (s, n, start, _) = self.cur;
            if n > 0 {
                self.win.push((s.map(|x| x / f64::from(n)), start));
                if self.win.len() > WIN {
                    self.win.remove(0);
                }
            }
            self.cur = ([0.0; 6], 0, t, t + BLK);
            if self.win.len() == WIN {
                let mut mean = [0.0; 6];
                for (m, _) in &self.win {
                    for i in 0..6 {
                        mean[i] += m[i] / WIN as f64;
                    }
                }
                // (At the middle of the time they're from.)
                out = self.turns(mean, (self.win[0].1 + t) / 2.0);
            }
        }
        for (s, x) in self.cur.0.iter_mut().zip(v) {
            *s += x;
        }
        self.cur.1 += 1;
        out
    }

    /// Out and back are far enough apart to tell: the gap between them
    /// squared, or 0.
    fn separation(&self) -> f64 {
        let d2: f64 = (0..6).map(|i| (self.a[i] - self.b[i]).powi(2)).sum();
        if self.na >= 4 && self.nb >= 4 && d2 / 4.0 > SURE * self.v {
            d2
        } else {
            0.0
        }
    }

    /// The averaged reading `v`, from `t` s into the test.
    fn turns(&mut self, v: [f64; 6], t: f64) -> Option<Turned> {
        let pos = tables::position(self.m, t, self.p);
        if t < 0.0 || pos.done {
            return None;
        }
        // No readings for a while: a turn each way in it looks like none
        // at all.
        if self.seen.is_some_and(|s| t - s > GAP_S) {
            self.unseen = tables::position(self.m, t + 1.0, self.p).total;
        }
        self.seen = Some(t);
        // (Still at all, if not for long yet: a beep isn't missed while
        // the phone is being put down.)
        let still = self.on_you == OnYou::No || self.still_since.is_some();
        let d2 = self.separation();
        if d2 == 0.0 || still {
            self.sd = 0;
        } else {
            // 1 out, -1 back; a turn once past 0.4 the other way.
            let q: f64 = (0..6)
                .map(|i| (v[i] - (self.a[i] + self.b[i]) / 2.0) * (self.a[i] - self.b[i]))
                .sum::<f64>()
                * 2.0
                / d2;
            if (q > 0.4 && self.sd != 1) || (q < -0.4 && self.sd != -1) {
                if self.sd != 0 {
                    self.fl = t;
                }
                self.sd = if q > 0.0 { 1 } else { -1 };
            }
        }
        // The middle of a shuttle, while the runner is keeping up (and has
        // the phone).
        if self.x == 0 && !still && t - pos.shuttle_start > 1.5 && pos.next_at - t > 0.5 {
            let out = pos.total.is_multiple_of(2);
            let n = if out {
                self.na += 1;
                self.na
            } else {
                self.nb += 1;
                self.nb
            };
            let c = if out { &mut self.a } else { &mut self.b };
            let n = f64::from(n.min(40));
            let mut e = 0.0;
            for i in 0..6 {
                c[i] += (v[i] - c[i]) / n;
                e += (v[i] - c[i]).powi(2);
            }
            self.v += (e - self.v) / f64::from((self.na + self.nb).min(40));
        }
        // Each beep LATE s on: turned since the last, and facing the next
        // shuttle's way?
        let done = tables::position(self.m, t - LATE, self.p).total;
        let mut out = None;
        while self.k <= done {
            let k = self.k;
            let facing = if k % 2 == 1 { -1 } else { 1 };
            if self.sd == 0 || k <= self.unseen || (self.sd == facing && self.fl > self.pc) {
                // Made (or can't tell: as made).
                self.x = 0;
                self.g = k;
            } else {
                self.x = self.x.saturating_add(1);
                self.n = self.n.saturating_add(1);
                if !self.mw && self.count() >= self.ms {
                    return Some(Turned::Stop { g: self.g });
                }
                out = Some(Turned::Miss { x: self.count(), k });
            }
            self.pc = t;
            self.k += 1;
        }
        out
    }
}

/// A pretend runner with the phone in a pocket, `t` s into a test of `m`
/// metres and speeds `p`: its readings at `mono` (the desktop's
/// `BEEP_PHONE_RUNNER`, for trying the Test page). `how`: `still`, the
/// phone left on the floor; `late`, the 6th beep turned for 2.5 s late;
/// `stop`, no more turns from the 6th beep; anything else, every turn 0.6 s
/// after its beep.
pub fn pretend(how: &str, m: u32, p: Prog, t: f64, mono: f64) -> [Motion; 2] {
    let lag = |k: usize| match (how, k) {
        ("late", 6) | ("twice", 6 | 10) => Some(2.5),
        ("stop", 6..) => None,
        _ => Some(0.6),
    };
    let mut side = 0;
    for (k, b) in tables::boundaries(m, p).iter().enumerate().skip(1) {
        match lag(k) {
            Some(l) if b.level != 0 && b.t + l <= t => side = k % 2,
            _ => break,
        }
    }
    let carried = how != "still" && t >= 0.0;
    let tau = std::f64::consts::TAU;
    let stride = if carried { (t * tau * 1.4).sin() } else { 0.0 };
    let (yaw, tilt) = (
        (40.0 + 180.0 * side as f64 + 20.0 * stride).to_radians() / 2.0,
        (70.0 + 10.0 * stride).to_radians() / 2.0,
    );
    let q = [
        yaw.cos() * tilt.sin(),
        yaw.sin() * tilt.sin(),
        yaw.sin() * tilt.cos(),
        yaw.cos() * tilt.cos(),
    ];
    let bounce = if carried {
        6.0 * (t * tau * 2.8).sin()
    } else {
        0.0
    };
    [
        Motion::Turn { t: mono, q },
        Motion::Accel {
            t: mono,
            a: [0.0, 0.0, 9.81 + bounce],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quaternion turning `deg` about the vertical, after tilting the
    /// phone `tilt` degrees about its x axis (as in a pocket).
    fn quat(deg: f64, tilt: f64) -> [f64; 4] {
        let (h, t) = (deg.to_radians() / 2.0, tilt.to_radians() / 2.0);
        // yaw (about z) * tilt (about x)
        let (yz, yw) = (h.sin(), h.cos());
        let (tx, tw) = (t.sin(), t.cos());
        [yw * tx, yz * tx, yz * tw, yw * tw]
    }

    #[test]
    fn the_heading_is_the_rotation_matrixs_level_rows_and_flips_with_half_a_turn() {
        let h = heading(quat(0.0, 0.0));
        let want = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        for i in 0..6 {
            assert!((h[i] - want[i]).abs() < 1e-9, "{h:?}");
        }
        let a = heading(quat(30.0, 70.0));
        let b = heading(quat(210.0, 70.0));
        for i in 0..6 {
            assert!((a[i] + b[i]).abs() < 1e-9, "{a:?} {b:?}");
        }
    }

    /// A runner `lag(k)` s late turning for each beep `k` (None: never
    /// turning again), facing `base` degrees going out, with the phone
    /// on them (or put down, `carried` false, from `put_down` s), stopped
    /// at `until`: what the detector said, and when.
    struct Run {
        lag: fn(u32) -> Option<f64>,
        carried: bool,
        put_down: f64,
        sway: f64,
        until: f64,
        /// No readings between these, s.
        gap: (f64, f64),
    }

    impl Default for Run {
        fn default() -> Run {
            Run {
                lag: |_| Some(0.6),
                carried: true,
                put_down: f64::INFINITY,
                sway: 20.0,
                until: 240.0,
                gap: (0.0, 0.0),
            }
        }
    }

    fn run(r: Run) -> Vec<(f64, Turned)> {
        run_with(r, false, false)
    }

    fn run_with(r: Run, mt: bool, mw: bool) -> Vec<(f64, Turned)> {
        let (m, p) = (20, Prog::STANDARD);
        let mut turns = Turns::new(m, p, 2);
        (turns.mt, turns.mw) = (mt, mw);
        let bs = tables::boundaries(m, p);
        let mut seed = 12345u64;
        let mut noise = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as f64 / f64::from(1u32 << 31)) * 2.0 - 1.0
        };
        let mut out = Vec::new();
        // the side faced at t: out (0) until the runner turns for beep 1...
        let facing = |t: f64| {
            let mut side = 0;
            for (k, b) in bs.iter().enumerate().skip(1) {
                if b.level == 0 {
                    break;
                }
                match (r.lag)(k as u32) {
                    Some(l) if b.t + l <= t => side = k % 2,
                    Some(_) => break,
                    None => break,
                }
            }
            side
        };
        let mut t = -3.0;
        while t < r.until {
            let carried = r.carried && t < r.put_down;
            let (deg, tilt) = if carried && t >= 0.0 {
                let stride = (t * 2.0 * std::f64::consts::PI * 1.4).sin();
                (
                    40.0 + 180.0 * facing(t) as f64 + r.sway * stride + 5.0 * noise(),
                    70.0 + 10.0 * stride,
                )
            } else {
                (40.0 + 180.0 * facing(t.min(r.put_down)) as f64, 0.0)
            };
            let q = quat(deg, tilt);
            if t > r.gap.0 && t < r.gap.1 {
                t += 0.02;
                continue;
            }
            if let Some(e) = turns.motion(&Motion::Turn { t, q }, t) {
                out.push((t, e));
                if matches!(e, Turned::Stop { .. }) {
                    break;
                }
            }
            let bounce = if carried && t >= 0.0 {
                6.0 * (t * 2.0 * std::f64::consts::PI * 2.8).sin() + noise()
            } else {
                0.05 * noise()
            };
            turns.motion(
                &Motion::Accel {
                    t,
                    a: [0.0, 0.0, 9.81 + bounce],
                },
                t,
            );
            t += 0.02;
        }
        out
    }

    #[test]
    fn a_runner_turning_in_time_is_never_stopped() {
        assert_eq!(run(Run::default()), []);
        // A second late at each end still counts: by the middle of the
        // average, 1.5 s.
        assert_eq!(
            run(Run {
                lag: |_| Some(1.0),
                ..Run::default()
            }),
            []
        );
    }

    #[test]
    fn two_late_in_a_row_stop_the_test_at_the_last_beep_made() {
        // Beeps 20 and 21 late by 2.5 s.
        let got = run(Run {
            lag: |k| Some(if (20..=21).contains(&k) { 2.5 } else { 0.6 }),
            ..Run::default()
        });
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].1, Turned::Miss { x: 1, k: 20 });
        assert_eq!(got[1].1, Turned::Stop { g: 19 });
    }

    #[test]
    fn beeps_with_no_readings_about_them_are_not_late() {
        // Gaps over one, two and three beeps, from every part of a shuttle.
        for len in [6.0, 9.0, 12.0, 15.0, 18.0, 22.0] {
            for from in 0..8 {
                let from = 100.0 + f64::from(from);
                let got = run(Run {
                    gap: (from, from + len),
                    ..Run::default()
                });
                assert!(got.is_empty(), "{len} s from {from}: {got:?}");
            }
        }
        // One who then drops out still stops the test.
        let got = run(Run {
            lag: |k| (k < 24).then_some(0.6),
            gap: (100.0, 112.0),
            ..Run::default()
        });
        assert!(
            matches!(got.last(), Some((_, Turned::Stop { g: 23 }))),
            "{got:?}"
        );
    }

    #[test]
    fn one_late_beep_is_a_miss_and_the_next_in_time_clears_it() {
        let got = run(Run {
            lag: |k| Some(if k == 20 { 2.5 } else { 0.6 }),
            ..Run::default()
        });
        assert_eq!(
            got.iter().map(|g| g.1).collect::<Vec<_>>(),
            [Turned::Miss { x: 1, k: 20 }]
        );
    }

    #[test]
    fn counting_in_the_whole_test_two_late_apart_stop_it() {
        let lag: fn(u32) -> Option<f64> = |k| Some(if k == 20 || k == 28 { 2.5 } else { 0.6 });
        // In a row: two warnings, never stopped.
        let got = run(Run {
            lag,
            ..Run::default()
        });
        assert_eq!(
            got.iter().map(|g| g.1).collect::<Vec<_>>(),
            [Turned::Miss { x: 1, k: 20 }, Turned::Miss { x: 1, k: 28 }]
        );
        // In the whole test: the second stops it, at the beep before.
        let got = run_with(
            Run {
                lag,
                ..Run::default()
            },
            true,
            false,
        );
        assert_eq!(
            got.iter().map(|g| g.1).collect::<Vec<_>>(),
            [Turned::Miss { x: 1, k: 20 }, Turned::Stop { g: 27 }]
        );
    }

    #[test]
    fn warnings_only_never_stop_the_test() {
        let got = run_with(
            Run {
                lag: |k| (k < 25).then_some(0.6),
                ..Run::default()
            },
            false,
            true,
        );
        assert!(got.len() >= 5, "{got:?}");
        assert!(
            got.iter().all(|g| matches!(g.1, Turned::Miss { .. })),
            "{got:?}"
        );
        assert_eq!(got[2].1, Turned::Miss { x: 3, k: 27 });
    }

    #[test]
    fn a_runner_who_stops_turning_is_stopped() {
        let got = run(Run {
            lag: |k| (k < 25).then_some(0.6),
            ..Run::default()
        });
        assert_eq!(
            got.last().map(|g| g.1),
            Some(Turned::Stop { g: 24 }),
            "{got:?}"
        );
    }

    #[test]
    fn a_phone_left_still_never_stops_a_test_and_says_so() {
        let r = Run {
            carried: false,
            lag: |_| None,
            ..Run::default()
        };
        assert_eq!(run(r), []);
        let (m, p) = (20, Prog::STANDARD);
        let mut turns = Turns::new(m, p, 2);
        let mut t = -3.0;
        while t < 10.0 {
            turns.motion(
                &Motion::Accel {
                    t,
                    a: [0.0, 0.0, 9.8],
                },
                t,
            );
            // Standing at the line isn't put down.
            if t < STILL_S {
                assert_eq!(turns.on_you(), OnYou::Unknown, "{t}");
            }
            t += 0.02;
        }
        assert_eq!(turns.on_you(), OnYou::No);
    }

    #[test]
    fn a_phone_put_down_mid_test_doesnt_stop_it() {
        assert_eq!(
            run(Run {
                put_down: 60.0,
                ..Run::default()
            }),
            []
        );
    }

    #[test]
    fn the_pretend_runner_is_stopped_only_when_it_stops_turning() {
        for (how, want) in [
            ("", None),
            ("late", None),
            ("still", None),
            ("stop", Some(5)),
        ] {
            let mut turns = Turns::new(20, Prog::STANDARD, 2);
            let mut t = -3.0;
            let mut got = None;
            let mut missed = 0;
            while t < 120.0 && got.is_none() {
                for r in pretend(how, 20, Prog::STANDARD, t, t) {
                    match turns.motion(&r, t) {
                        Some(Turned::Stop { g }) => got = Some(g),
                        Some(Turned::Miss { .. }) => missed += 1,
                        None => {}
                    }
                }
                t += 0.02;
            }
            assert_eq!(got, want, "{how}");
            assert_eq!(missed, u32::from(matches!(how, "late" | "stop")), "{how}");
        }
    }

    #[test]
    fn the_beep_times_are_the_tables() {
        let t = Turns::new(15, Prog::POLICE, 2);
        // Level 8 of the police test starts after 7+8+8+8+9+9+10 shuttles.
        assert!((t.beep_at(59) - 339.737).abs() < 0.01, "{}", t.beep_at(59));
    }
}
