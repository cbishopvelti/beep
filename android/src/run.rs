//! The phone's beep test: the test the Test page shows, run alone or in step
//! with the watch (the contract's "The live link" and "How the phone keeps
//! time"; `docs/DEVELOPMENT.md` has the lines and events).
//!
//! [`Run`] owns the test's state and, like the sync engine it lives in
//! (`crate::sync::Engine`, whose inputs feed it), is pure: it is given the
//! time, fed inputs (Start, Stop, Cancel, a `live` event with the time it
//! was received, a tick or a frame with the time now, the Test page showing
//! or not, the link up or down) and gives back lines to send the watch and
//! cues to play ([`Out`]), and [`Run::snapshot`] says what to draw. No JNI,
//! no threads, no clock of its own: the tests drive it with made-up times.
//!
//! **Time.** The phone never trusts wall clocks: every time here is the
//! phone's monotonic clock in seconds ([`Clock::mono`]), which
//! `crate::platform` gives as the seconds since the process started. A test
//! is a timeline: its start (`t` = 0) on that clock, counted down to from a
//! few seconds before ([`TestSettings::cd`]). Where the test is (level, shuttle,
//! time left in it, speed, distance) is worked out from the tables
//! (`crate::tables`) at each frame, and so are the cues: each shuttle's
//! start, each level's (two beeps), the end, each whole second of the
//! countdown, and the end of each shuttle that is a UK police role's
//! standard (a bell: [`Cue::Role`]; on other tests at the same level and
//! shuttle, as the rings' labels are), or the runner's own target, or the
//! personal best's on the test's type (the same bell), each
//! once, when the frame that passes it comes. One that comes more than [`LATE_S`] late (the app was
//! in the background) isn't played. With each level's cue (the first's as
//! the test starts) comes what there is to say of it ([`NewLevel`]: its number, its speed,
//! on a treadmill its incline, and the mean of the heart rates the watch
//! sent over the level just finished, which the test keeps for that, a sum by level), dropped with
//! its cue when that's late; [`NewLevel::words`] says it in Settings'
//! "Say at each new level". With each bell come the targets reached there
//! and whether it passes the personal best ([`Reached`]), said ahead of a new
//! level's words with Settings' "Say each target and new PB".
//!
//! **In step with the watch.** The phone sends `beeptest-live` while the
//! Test page shows or a test counts down or runs ([`Input::Page`], again
//! every [`LIVE_REPEAT_S`] while the app is on screen), and the watch
//! answers `live` events: while a test counts down or runs, one a
//! second with `t`, the seconds since its start when it was sent. The
//! phone puts the test's start at `received - t`, and keeps the earliest
//! such estimate for that test (its log's name `f`): the least delayed
//! message. The page's clock never jumps to a new estimate: it runs at
//! most [`SLEW`] faster or slower until it's there (a move over
//! [`SLEW_MAX_S`] is made at once). Heart rate and GPS speed are shown as last heard, and blank
//! after [`READING_S`] without one. No `live` for [`LOST_S`] is "lost the
//! watch": the phone carries on by its own timeline without heart rate,
//! and picks up again when the watch is heard.
//!
//! - **Starting from the phone**: Start begins the countdown at once (the
//!   start [`TestSettings::cd`] s from now) and sends `beeptest-start` to a watch
//!   whose last `state` had `live`. With a watch that takes
//!   `beeptest-shift` (`state`'s `shift`) the test keeps the phone's time,
//!   and the watch is asked to move its start to it ([`Align`]); if that
//!   can't be done the phone follows the watch after all. With an older
//!   watch app, the watch's first `live` for a test
//!   (while waiting, any) moves the start to the watch's (a shift of the
//!   link's delay, during the countdown, caught up with at [`SLEW`]). No `live` with a test in
//!   [`JOIN_WAIT_S`] (no watch, an older watch app, the link down): the
//!   phone runs the test alone, and sends `beeptest-stop` with `cancel`, so
//!   a `beeptest-start` that reaches the watch late doesn't leave a test
//!   running there; one that the watch does report then (its start near
//!   the phone's) is cancelled again and never followed. A watch without
//!   `live` gets nothing, and the test runs alone at once.
//! - **A test the watch reports** while the phone runs none (ready, or
//!   showing a result) is shown: the phone follows it. One the phone runs
//!   alone is never taken over.
//! - **Stopping**: Finish, or Cancel or Delete, on the phone ends the phone's test
//!   at once and, in step with the watch, sends `beeptest-stop` (a Stop
//!   before the start is a Cancel). A `live` saying the followed test ended
//!   (`st` `idle` with its `f`) ends it on the phone, and so does a `state`
//!   ([`Input::WatchRun`]) whose `run` isn't the followed test (stopped on
//!   the watch while the phone wasn't hearing `live`: the app in the
//!   background, the watch out of reach). A test the phone stopped isn't
//!   followed again (the watch's `live` sent before it heard the stop can
//!   still come) until the watch's `idle` for it: the watch's events come
//!   in order, so a `live` of that name after it is a new test.
//! - **Pausing** (Chris, 29 Dec): Pause stops the cues and turn detection
//!   and shows the test as it was then ([`Paused`]; the rings show where it
//!   would be by now too, [`Snapshot::by_now`]), but its clock runs on
//!   underneath, so that it can go on in either of two ways
//!   ([`Input::Resume`]): from where it was paused (the start moves later by
//!   as long as the pause was) or, `rejoin`, where it would be by now, as if
//!   it had never been paused. Finish while paused is a Stop as of the
//!   pause. The watch is told of each (`beeptest-pause`, to a watch whose
//!   `state` has `pause`), with the pause's number `n`, and says in each
//!   `live` how its own is (`ps`): one that doesn't agree after
//!   [`TELL_S`] is told again, one that resumed by itself (its menu) is
//!   followed, and a `live` sent before it heard says nothing of the
//!   time. A watch too old to pause runs on, so then only Rejoin can go on
//!   ([`Paused::can_resume`]). Paused for [`PAUSE_MAX_S`], the test ends.
//! - **Closing the app** ([`Input::Closed`]: swiped away in Recents) ends
//!   the test as Finish does, the watch's too, playing nothing: the
//!   watch, hearing nothing more, would otherwise run on alone.
//! - **An end the phone didn't hear**: a followed test the watch no longer
//!   has, with no `idle` saying how it ended, isn't given a score by the
//!   phone's clock. It's done "on the watch" ([`Finished::unheard`]) until a
//!   sync round ([`Input::Synced`]) brings its result (then the score is
//!   the watch's) or finishes without it (it was cancelled: ready again).
//! - **Results**: a test in step with the watch is saved by the watch, and
//!   reaches the phone through the sync; [`Finished::f`] names it. A test
//!   the phone ran alone is saved here ([`crate::store::Store::add_phone_result`]):
//!   a log in the watch's CSV format, a sample a second with no heart rate,
//!   named `beepphone.<start s>.csv`.
//!
//! The beeps play only while the app is on screen: the UI's frames drive
//! them ([`Input::Frame`] from `crate::ui::App::show` while a test is
//! active, and the sync's tick). Inputs that come without the UI (the
//! watch's `live` and `state`, the link) never play a cue themselves: one
//! they bring (the end, when the watch stops) waits for the next frame,
//! and is dropped if that's more than [`LATE_S`] later. In the background
//! the phone stops repeating `beeptest-live`, so the watch stops sending
//! `live` 15 s later. Coming back, the test is where it should be, the
//! cues missed meanwhile aren't played, and `beeptest-live` goes at once.

use crate::link::{self, Ended, Live, LiveRun};
use crate::store::{Entry, Say, Store, TestSettings, WatchState};
use crate::tables::{self, Boundary, Intervals, Point, Prog, Score};
use crate::turns::{Motion, OnYou, Turned, Turns};

/// How often `beeptest-live` goes again while the Test page shows, s.
pub const LIVE_REPEAT_S: f64 = 5.0;
/// How long a test started on the phone waits for the watch's `live`
/// before it runs alone, s.
pub const JOIN_WAIT_S: f64 = 3.0;
/// How long without a `live` before the watch counts as lost, s.
pub const LOST_S: f64 = 10.0;
/// How long a heart rate or GPS speed is shown after it was heard, s.
pub const READING_S: f64 = 5.0;
/// A cue later than this isn't played, s.
pub const LATE_S: f64 = 0.5;
/// The app counts as off screen this long after the UI's last input (its
/// tick comes every second while the app is drawn), s.
pub const UI_GONE_S: f64 = 3.0;
/// A test the watch reports that starts within this of the start of one
/// the phone asked it for and then ran alone is that one, s (its
/// `beeptest-start` came late: [`JOIN_WAIT_S`] or more).
const ASKED_WINDOW_S: (f64, f64) = (-2.0, JOIN_WAIT_S + 5.0);
/// How long the watch has to say it paused or resumed before it's told
/// again, s.
const TELL_S: f64 = 2.0;
/// A test paused this long is forgotten: it ends, as of the pause, s (the
/// watch's own, lib.js `PAUSE_MAX`, is as long).
pub const PAUSE_MAX_S: f64 = 3600.0;
/// The countdown before a test until one is chosen, s
/// ([`TestSettings::cd`]).
pub const COUNTDOWN_S: f64 = link::COUNTDOWN as f64;
/// How fast the page's clock catches up with a better idea of when the
/// test starts (the watch's answer to Start, a `live` that came quicker
/// than the ones before): it runs at most this much faster or slower than
/// real time until it's there, so the rings never jump (the countdown's
/// whole ring is only 3 s): seconds moved per second.
pub const SLEW: f64 = 0.5;
/// A move bigger than this is made at once, s (as when the phone was
/// asleep: the rings would take too long to catch up).
pub const SLEW_MAX_S: f64 = 1.5;
/// The phone keeps its own time for a test it started when the watch can
/// move its start ([`Align`]): it asks for a move when the middle of where
/// the watch's start can be is further than this from its own, s.
pub const SHIFT_NEAR_S: f64 = 0.03;
/// The most `beeptest-shift` a test sends.
pub const SHIFTS: u32 = 3;
/// None is sent later than this before the start, s (the watch moves
/// nothing once it has started).
pub const SHIFT_BEFORE_S: f64 = 0.5;
/// How long an answer to one is waited for, s.
pub const SHIFT_WAIT_S: f64 = 2.0;
/// Once no more is to be sent: with the middle of where the watch's start
/// can be still further than this from the phone's (a move it didn't make,
/// an answer that came too late for one), the phone follows the watch
/// after all, s.
pub const SHIFT_FAR_S: f64 = 0.1;
/// A `live`'s `t` has 2 decimals: it can be this far from what it was, s.
const T_ROUND_S: f64 = 0.005;
/// How many tests that ended here are remembered, so the watch's `live`
/// for one (sent before it heard the stop) doesn't bring it back.
const ENDED: usize = 8;

/// A sound the phone plays (`crate::platform::beep`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// Each whole second of the countdown.
    Tick,
    /// A shuttle's start: one beep.
    Shuttle,
    /// A level's start (and the test's): two beeps.
    Level,
    /// The end of the test: one long beep.
    End,
    /// A beep reached late (the phone's own turn detection, on a test it
    /// runs alone: [`crate::turns`]): two short, low beeps.
    Late,
    /// A shuttle that is a police role's standard completed
    /// (`crate::police`; on another test than the police test, the same
    /// level and shuttle, or the level's end for one past its shuttles): a
    /// bell, once a standard however many
    /// roles share it. It comes with that instant's shuttle or level cue,
    /// after it. With a shuttle's it's played in the beep's place, at once
    /// ([`Cue::Bell`], [`sounds`]); with a level's two beeps, after them.
    Role,
    /// A role's bell in a shuttle's beep's place, on the beat (not after
    /// the beep): what [`sounds`] makes of a [`Cue::Shuttle`] and the
    /// [`Cue::Role`] that comes with it, when the bell plays. Never in
    /// [`Out::cues`].
    Bell,
}

impl Cue {
    /// Whether the phone plays it with `settings`: a beep with Beep on the
    /// phone, the bell (a target completed, the personal best passed) with
    /// Bell at each target (whether the phone beeps or not: the watch may
    /// be doing the buzzing).
    pub fn plays(self, settings: &TestSettings) -> bool {
        match self {
            Cue::Role | Cue::Bell => settings.bell,
            // On a treadmill with its shuttle beeps off, each level's only.
            Cue::Shuttle => {
                settings.beep && !(settings.treadmill() && settings.tm & link::TM_QUIET != 0)
            }
            _ => settings.beep,
        }
    }
}

/// A level begun during a test (the first as the test starts), as the
/// phone says it (`crate::platform::say`), after the level's cue it
/// comes with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLevel {
    pub level: u32,
    /// A step back of alternating levels ([`tables::Alt`]), not a new level.
    pub back: bool,
    /// Its speed as the Test page shows it, km/h
    /// ([`tables::speed_text_for`]: "11.5", "9.0").
    pub speed: String,
    /// The mean of the heart rates heard from the watch over the level run
    /// before it, a sample each (the watch sends one a second), to the
    /// nearest bpm; `None` when none was (the phone alone, the watch lost,
    /// no reading), or at the test's start.
    pub bpm: Option<u32>,
    /// On a treadmill, its incline as the Test page shows it, without the
    /// percent sign ("4.2"; [`tables::incline`], with the setting's
    /// options); `None` off one.
    pub incline: Option<String>,
}

impl NewLevel {
    /// What the phone says, with Settings' "Say at each new level" `say`:
    /// the parts switched on, in order, as short sentences ("Level 6. 11.5
    /// kilometres an hour. Heart rate 152."), a whole-number speed without
    /// ".0", the heart rate left out when there's none. On a treadmill the
    /// incline goes with the speed ("11.5 kilometres an hour. Incline 4.1
    /// percent."). A step back is "Back to level 4.". `None` when nothing is
    /// left to say.
    pub fn words(&self, say: Say) -> Option<String> {
        let mut parts = Vec::new();
        if say.level {
            let words = if self.back { "Back to level" } else { "Level" };
            parts.push(format!("{words} {}.", self.level));
        }
        if say.speed {
            let speed = self.speed.strip_suffix(".0").unwrap_or(&self.speed);
            parts.push(format!("{speed} kilometres an hour."));
            if let Some(incline) = &self.incline {
                let incline = incline.strip_suffix(".0").unwrap_or(incline);
                parts.push(format!("Incline {incline} percent."));
            }
        }
        if say.bpm
            && let Some(bpm) = self.bpm
        {
            parts.push(format!("Heart rate {bpm}."));
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

/// Targets completed during a test, or the personal best passed, with
/// their bell ([`Cue::Role`]): the names of the targets there (the police
/// roles' short names, `crate::police::Role::short`, and the runner's
/// own), and whether the test just passed the runner's personal best on
/// its type (as its shuttle is completed: the ring's fill crosses the
/// PB line), as the phone says it
/// (`crate::platform::say`), before what's said of a level begun at the
/// same instant.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reached {
    pub roles: Vec<String>,
    pub pb: bool,
}

/// What the phone says as the test passes the personal best.
pub const PB_PASSED: &str = "Personal best passed.";

impl Reached {
    /// What the phone says with Settings' "Say each target reached" on:
    /// the roles, the last two joined by "and" ("PSU level achieved.",
    /// "Dog handler and Mounted level achieved."), then [`PB_PASSED`] when
    /// the personal best was passed.
    pub fn words(&self) -> String {
        let names = match self.roles.as_slice() {
            [] => None,
            [one] => Some(one.to_string()),
            [rest @ .., last] => Some(format!("{} and {last}", rest.join(", "))),
        };
        let roles = names.map(|n| format!("{n} level achieved."));
        let pb = self.pb.then(|| PB_PASSED.to_string());
        roles.into_iter().chain(pb).collect::<Vec<_>>().join(" ")
    }
}

/// The sounds the phone plays for `cues` (one instant's, in order), as
/// `settings` have them: each that [`Cue::plays`], except that a shuttle's
/// beep followed by a role's bell that plays is the bell alone, in the
/// beep's place ([`Cue::Bell`]), whether the phone beeps or not. A level's
/// two beeps keep the bell after them.
pub fn sounds(cues: &[Cue], settings: &TestSettings) -> Vec<Cue> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < cues.len() {
        if cues[i] == Cue::Shuttle
            && cues.get(i + 1) == Some(&Cue::Role)
            && Cue::Role.plays(settings)
        {
            out.push(Cue::Bell);
            i += 2;
            continue;
        }
        if cues[i].plays(settings) {
            out.push(cues[i]);
        }
        i += 1;
    }
    out
}

/// What the phone says at one instant of a test, as `settings` have it:
/// the targets just completed and a personal best passed (with Say each
/// target reached), then each level begun (Say at each new level), in one
/// line, as each line said cuts short the one before. `None` when there's
/// nothing to say.
pub fn words(reached: &[Reached], levels: &[NewLevel], settings: &TestSettings) -> Option<String> {
    let roles = reached
        .iter()
        .filter(|_| settings.says_reached())
        .map(Reached::words);
    let levels = levels.iter().filter_map(|l| l.words(settings.say));
    let text: Vec<String> = roles.chain(levels).collect();
    (!text.is_empty()).then(|| text.join(" "))
}

/// Interval training, as the phone says it ([`Out::coach`], with
/// Settings' "Spoken prompts" on): each part as it starts, and a word when
/// the heart rate is out of a hard part's range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coach {
    /// The warm-up before them begins, `secs` long, with the heart rate to
    /// get to (none with no maximum heart rate set).
    Warm { secs: u32, target: Option<u32> },
    /// A hard part begins: interval `n` of `of` planned (past them, an
    /// extra one), `secs` long, with the heart rate to get to (none with no
    /// maximum heart rate set).
    Hard {
        n: u32,
        of: u32,
        secs: u32,
        target: Option<(u32, u32)>,
    },
    /// Its recovery begins; the highest heart rate heard in the hard part,
    /// if any was.
    Recover {
        n: u32,
        of: u32,
        secs: u32,
        high: Option<u32>,
    },
    /// The heart rate is under the hard part's range.
    Faster,
    /// It's over it.
    Ease,
}

/// Seconds in words: "4 minutes", "1 minute 30 seconds".
fn spoken_time(secs: u32) -> String {
    let of = |n: u32, unit: &str| match n {
        0 => None,
        1 => Some(format!("1 {unit}")),
        n => Some(format!("{n} {unit}s")),
    };
    let parts = [of(secs / 60, "minute"), of(secs % 60, "second")];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" ")
}

impl Coach {
    pub fn words(&self) -> String {
        match *self {
            Coach::Warm { secs, target } => {
                let target =
                    target.map_or_else(String::new, |bpm| format!(" Heart rate about {bpm}."));
                format!("Warm up, {}.{target}", spoken_time(secs))
            }
            Coach::Hard {
                n,
                of,
                secs,
                target,
            } => {
                let which = if n > of {
                    format!("Extra interval {n}.")
                } else {
                    format!("Interval {n} of {of}.")
                };
                let target = target
                    .map_or_else(String::new, |(lo, hi)| format!(" Heart rate {lo} to {hi}."));
                format!("{which} Hard, {}.{target}", spoken_time(secs))
            }
            Coach::Recover { n, of, secs, high } => {
                let high = high.map_or_else(String::new, |h| format!(" Heart rate got to {h}."));
                let time = spoken_time(secs);
                if n == of {
                    return format!(
                        "That was the last one.{high} Press pause to finish, or recover, {time}, \
                         for an extra one."
                    );
                }
                format!("Recover, {time}.{high}")
            }
            Coach::Faster => "Go faster.".into(),
            Coach::Ease => "Ease off.".into(),
        }
    }
}

/// What the phone says of interval training at one instant, in one line;
/// `None` with the prompts off, or nothing to say.
pub fn prompts(coach: &[Coach], settings: &TestSettings) -> Option<String> {
    let text: Vec<String> = coach.iter().map(Coach::words).collect();
    (settings.say.coach && !text.is_empty()).then(|| text.join(" "))
}

/// The heart rate lags behind the effort: nothing is said of it in a hard
/// part's first two minutes (Chris, 2 Jan), s.
pub const COACH_AFTER_S: f64 = 120.0;
/// Nor in its last seconds, when there's nothing more to be had of it.
pub const COACH_UNTIL_S: f64 = 15.0;
/// It's the mean of what was heard over this long that's in the range or
/// out of it, s, with at least [`COACH_READINGS`] heard (the watch sends
/// one a second).
pub const COACH_OVER_S: f64 = 10.0;
pub const COACH_READINGS: usize = 5;
/// How long after one word of it the next can come, s.
pub const COACH_AGAIN_S: f64 = 30.0;

/// The time, as the engine is given it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    /// The phone's monotonic clock, seconds: every time the test keeps.
    pub mono: f64,
    /// The wall clock, Unix ms: only for naming and dating a test the
    /// phone ran alone.
    pub wall_ms: i64,
}

/// What the test is told (through `crate::sync::Input`).
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// Start pressed: a test of the phone's settings.
    Start,
    /// Finish (`cancel` false), or Cancel or Delete (true).
    Stop { cancel: bool },
    /// Pause, while a test runs.
    Pause,
    /// Go on from where it was paused, or (`rejoin`) from where it would be
    /// had it not been.
    Resume { rejoin: bool },
    /// "New test" on a finished one: back to ready.
    New,
    /// The Test page is showing (or not any more).
    Page(bool),
    /// A `live` event from the watch, received at the clock's time.
    Live(Live),
    /// The UI's frame, or the sync's tick: the cues, the waits, the end.
    Frame,
    /// The phone's sensors' readings since the last frame (the UI's, just
    /// before it): its turn detection, on a test it runs alone
    /// ([`Run::wants_motion`]).
    Motion(Vec<Motion>),
    /// The direct link to the watch connected (`true`) or dropped.
    Link(bool),
    /// The watch's `state` came: `run`, the test it's counting down or
    /// running (its log's name), or none.
    WatchRun(Option<String>),
    /// A sync round finished with the watch's history fetched: a result
    /// the phone waits for is here now, or isn't coming.
    Synced,
    /// The app is being closed (swiped away in Recents): the test ends as
    /// Finish ends it, the watch's with it, so the watch doesn't run
    /// on alone. Nothing is played: the app is going.
    Closed,
}

impl Input {
    /// Only the UI gives this input (so the app is on screen).
    fn is_ui(&self) -> bool {
        matches!(
            self,
            Input::Start
                | Input::Stop { .. }
                | Input::Pause
                | Input::Resume { .. }
                | Input::New
                | Input::Page(_)
                | Input::Frame
                | Input::Motion(_)
        )
    }
}

/// What the test says to do.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Out {
    /// Lines for the watch, in order.
    pub lines: Vec<String>,
    /// Cues to play now, in order.
    pub cues: Vec<Cue>,
    /// What to say now, after the cues: each level begun.
    pub say: Vec<NewLevel>,
    /// The targets completed and the personal best passed now, one with
    /// each [`Cue::Role`]: said before [`Out::say`].
    pub reached: Vec<Reached>,
    /// What to say of interval training now ([`prompts`]).
    pub coach: Vec<Coach>,
    /// The store changed (a result the phone ran alone was saved).
    pub changed: bool,
}

/// Where the test is, for the Test page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No test: Start.
    Ready,
    /// Counting down to the start.
    Countdown,
    Running,
    /// Over, with a result ([`Snapshot::result`]).
    Done,
}

/// What the Test page's line about the watch says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchLine {
    /// In step with the watch (ready: the watch is there and can).
    InStep,
    /// A test started here, waiting for the watch to answer.
    Joining,
    /// In step, but nothing heard for [`LOST_S`]: carrying on by the
    /// phone's clock, without heart rate.
    Lost,
    /// The watch is there but this test runs on the phone alone.
    Alone,
    /// No watch heard: the phone runs alone, with no heart rate.
    NotConnected,
    /// The watch's app is too old for the live link (no `live` in its
    /// `state`): it needs updating (the Watch page's update button).
    NeedsUpdate,
}

/// A test that's over, as the phone saw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    pub m: u32,
    pub p: Prog,
    pub score: Score,
    /// Metres: the shuttles completed.
    pub dist: u32,
    /// Seconds from the start to the end.
    pub dur: f64,
    /// Its result's log name: the watch's (its result comes through the
    /// sync: [`crate::store::Store::result`] has it once it's there), or the
    /// phone's own (`beepphone.<digits>.csv`, saved already). `None` when
    /// the phone ran it alone and couldn't save it.
    pub f: Option<String>,
    /// The phone ran it alone (no heart rate).
    pub on_phone: bool,
    /// It ran to the end of the last level.
    pub completed: bool,
    /// It ended on the watch and the phone didn't hear how (stopped while
    /// the app was in the background, or the watch out of reach): `score`,
    /// `dist` and `dur` are 0 until the watch's result comes with the
    /// sync, and then they're the watch's.
    pub unheard: bool,
    /// The phone's turn detection stopped it, after this many beeps in a
    /// row reached late (a test it ran alone).
    pub late: Option<u32>,
    /// The treadmill setting it ran on (0 off one), as the snapshot's
    /// `tm`: what Done says of it, whatever Settings has since.
    pub tm: u32,
}

impl Finished {
    /// How far it got: its score, and the shuttles run of a step back it
    /// was stopped in.
    pub fn point(&self) -> Point {
        Point::of(self.m, self.p, self.score, self.dist)
    }

    /// That in words, as Results has it (`store::Entry::score_text`).
    pub fn score_text(&self) -> String {
        if let Some(n) = self.intervals_done() {
            return format!("{n} interval{}", if n == 1 { "" } else { "s" });
        }
        self.point()
            .text(&tables::shuttles(self.m, self.p), self.p.alt())
    }
}

impl Finished {
    /// How many intervals were run to the end of their hard part, when it
    /// was interval training.
    pub fn intervals_done(&self) -> Option<u32> {
        self.p.intervals().map(|_| Intervals::done(self.score))
    }
}

/// Turn detection's count, as the Test page shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Late {
    /// The late beeps that count: in a row, or with `mt` in the whole test.
    pub x: u8,
    /// How many stop the test.
    pub of: u8,
    /// Counted in the whole test, not in a row.
    pub mt: bool,
    /// Warnings only: the test isn't stopped.
    pub mw: bool,
}

/// A paused test, for the Test page.
#[derive(Debug, Clone, PartialEq)]
pub struct Paused {
    /// Where its clock has got to, s since the start: where the test would
    /// be by now, had it not been paused ([`Snapshot::by_now`]).
    pub t: f64,
    /// The level and shuttle it would be in by now, for Rejoin; `None` when
    /// it would be over.
    pub now: Option<(u32, u32)>,
    /// It can go on from where it was paused: not with a watch that can't
    /// pause (its test went on).
    pub can_resume: bool,
}

/// Everything the Test page draws, at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub phase: Phase,
    /// Running, but paused: where it is (`t`, `level`...) is where it was
    /// then.
    pub paused: Option<Paused>,
    /// How much later its start is than it was, s: each Resume moves it by
    /// as long as the pause was, and Rejoin doesn't (so the seconds of the
    /// pause are the test's).
    pub moved: f64,
    pub watch: WatchLine,
    /// The test's course, speeds and GPS setting (ready: the phone's
    /// settings).
    pub m: u32,
    pub p: Prog,
    pub gps: bool,
    /// A test is running and its timeline is the watch's (its `live`
    /// events), not only the phone's.
    pub anchored: bool,
    /// It was started on this phone (not on the watch).
    pub from_phone: bool,
    /// Seconds since the start: negative in the countdown.
    pub t: f64,
    /// How long the countdown is, s (the ring drains over it).
    pub countdown: f64,
    /// The level being run (1 in the countdown).
    pub level: u32,
    /// Shuttles completed in it.
    pub shuttle: u32,
    /// Shuttles the level has (a step back's: those run in it).
    pub shuttles: u32,
    /// In a step back of alternating levels ([`tables::Alt`]): the level run
    /// before it, the highest reached.
    pub back_from: Option<u32>,
    /// While it runs: the level that comes after this one; `None` on the
    /// last.
    pub next: Option<u32>,
    /// Which of the levels run it's in, from 0, in the order they're run
    /// ([`tables::Position::stage`]: alternating levels' steps back count).
    pub stage: usize,
    /// Seconds left in the shuttle being run (in the countdown: to the
    /// start).
    pub left: f64,
    /// How long that shuttle is, s (in the countdown: the countdown).
    pub dur: f64,
    /// The level's speed, km/h.
    pub speed: f64,
    /// Metres run: the shuttles completed.
    pub dist: u32,
    /// Shuttles completed in all.
    pub total: u32,
    /// Heart rate as last heard from the watch, if in the last
    /// [`READING_S`].
    pub bpm: Option<u32>,
    /// GPS speed as last heard, km/h, when the test records it and there
    /// was a fix in the last [`READING_S`].
    pub gps_speed: Option<f64>,
    /// The watch's turn detection (Auto stop), while it can tell the
    /// runner's turns. On a test the phone runs alone, the phone's own.
    pub late: Option<Late>,
    /// A test the phone runs alone with Auto stop on, and the phone has
    /// been still a while: it isn't on the runner, and can't see turns.
    pub off_you: bool,
    /// Interval training: the heart rate is out of the hard part's range
    /// ([`Coach::Faster`] or [`Coach::Ease`]), as of now.
    pub coach: Option<Coach>,
    /// On a treadmill (ready: the phone's setting), the treadmill
    /// setting ([`link::TM_ON`] and its options; 0 off one): the page
    /// shows the level's incline ([`tables::incline`]), and the next
    /// level's on a level's last shuttle.
    pub tm: u32,
    /// When done.
    pub result: Option<Finished>,
    /// Ready, because the test followed was cancelled on the watch (or
    /// ended there and no result came of it).
    pub cancelled_on_watch: bool,
}

impl Snapshot {
    /// On a treadmill.
    pub fn treadmill(&self) -> bool {
        self.tm & link::TM_ON != 0
    }

    /// Counting down or running: the screen stays on, every frame is drawn
    /// and the cues play.
    pub fn active(&self) -> bool {
        matches!(self.phase, Phase::Countdown | Phase::Running)
    }

    /// Paused: the test as it would be by now, had it not been, which is
    /// where Rejoin goes; at its end once it would be over.
    pub fn by_now(&self) -> Option<Snapshot> {
        let t = self.paused.as_ref()?.t;
        let mut s = Snapshot {
            paused: None,
            ..self.clone()
        };
        s.put(t);
        Some(s)
    }

    /// Puts it at `t` s since the start of its test (`m`, `p`).
    fn put(&mut self, t: f64) {
        let pos = tables::position(self.m, t, self.p);
        self.t = t;
        self.level = pos.level;
        self.shuttle = pos.shuttle;
        self.shuttles = pos.of;
        self.back_from = pos.back_from;
        self.next = pos.next;
        self.stage = pos.stage;
        if t < 0.0 {
            self.left = -t;
            self.dur = self.countdown;
        } else {
            self.left = (pos.next_at - t).max(0.0);
            self.dur = pos.next_at - pos.shuttle_start;
        }
        self.speed = tables::speed(pos.level, self.p);
        self.total = pos.total;
        self.dist = metres(self.m, self.p, pos.total);
    }
}

/// Metres run in `total` shuttles: none in interval training, which has no
/// course.
fn metres(m: u32, p: Prog, total: u32) -> u32 {
    if p.intervals().is_some() {
        0
    } else {
        total * m
    }
}

/// Who the test is in step with.
#[derive(Debug, Clone, PartialEq)]
enum With {
    /// The phone alone.
    Alone,
    /// Started here; waiting for the watch's `live` since then (mono s).
    Joining { since: f64 },
    /// The watch's test, by its log's name.
    Following { f: String },
}

#[derive(Debug, Clone)]
struct Test {
    m: u32,
    p: Prog,
    gps: bool,
    /// When `t` is 0, mono s: the best idea of it so far. The page's
    /// clock may still be catching up with it ([`Test::retime`]).
    origin: f64,
    /// Catching up: the origin the clock had, and when (mono s) the origin
    /// moved from it.
    slew: Option<(f64, f64)>,
    /// The phone keeps its own time, and lines the watch up with it.
    /// `None`: it follows the watch's.
    align: Option<Align>,
    /// The next `live` says where the origin is (lining the watch up was
    /// given up).
    rejoin: bool,
    countdown: f64,
    with: With,
    from_phone: bool,
    /// The origin is the watch's.
    anchored: bool,
    /// The last `live` for this test, mono s.
    heard: Option<f64>,
    /// The heart rate and when it was heard.
    bpm: Option<(u32, f64)>,
    gs: Option<(f64, f64)>,
    /// The watch's turn detection, as its last `live` said (`None`: off,
    /// or it can't tell the runner's turns yet).
    late: Option<Late>,
    /// Auto stop's setting when it started (0 off, and on a treadmill),
    /// and how it counts (in the whole test, warnings only).
    ms: u8,
    mt: bool,
    mw: bool,
    /// On a treadmill, the treadmill setting (0 off one): no turns (so
    /// no turn detection), the incline shown with its options.
    tm: u32,
    /// The phone's own turn detection: running alone with Auto stop on.
    turns: Option<Turns>,
    /// It stopped it: scored to this `t` (just past the last beep reached
    /// in time), after this many late.
    scored_to: Option<(f64, u8)>,
    /// The cues up to this `t` are done.
    cue_t: f64,
    /// The wall clock at `t` 0, Unix ms (a test run alone is dated by it).
    wall_origin_ms: i64,
    boundaries: Vec<Boundary>,
    /// The heart rates heard from the watch, by level as run
    /// ([`tables::stages`], the first at 0):
    /// their sum and how many, for [`NewLevel::bpm`].
    rates: Vec<(u64, u32)>,
    /// Interval training's heart rate.
    pulse: Pulse,
    /// The boundary at which the test passes the personal best on its
    /// type ([`pb_boundary`]), worked out for that type (the course, speeds
    /// and treadmill setting can change as the watch's test is followed).
    pb: Option<(crate::store::Kind, Option<usize>)>,
    /// Paused.
    paused: Option<Pause>,
    /// The last pause's number, 0 before the first.
    pauses: u32,
    /// How much later pauses have made its start ([`Snapshot::moved`]).
    moved: f64,
    /// What the watch was last told of it, and when (mono s).
    told: Option<(String, f64)>,
}

/// What interval training keeps of the heart rate heard from the watch.
#[derive(Debug, Clone, Default)]
struct Pulse {
    /// The last [`COACH_OVER_S`]: when, s since the start, and bpm.
    recent: Vec<(f64, u32)>,
    /// The highest in the part (its [`tables::Position::total`]) last heard
    /// in, and in the one heard in before it.
    high: [Option<(u32, u32)>; 2],
    /// The hard parts' range, looked up once (the maximum in Settings).
    range: Option<Option<(u32, u32)>>,
    /// Out of the hard part's range now.
    now: Option<Coach>,
    /// The last word said of it, and when, s since the start.
    said: Option<(Coach, f64)>,
    /// Nothing's wrong with the heart rate until then, s since the start:
    /// it's climbing again after a pause ([`Pulse::rested`]).
    rested_to: f64,
}

/// A pause.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pause {
    /// Where the test was, s since its start.
    t: f64,
}

/// Lining the watch's test up with the phone's, for a test started on the
/// phone with a watch that takes `beeptest-shift`: the phone's clock is the
/// test's, and the watch moves its start to it.
///
/// The phone can't see the watch's clock, only when its messages come. A
/// message the watch answers bounds the watch's start both ways: the
/// answer's `t` was read after the phone sent and before the phone heard,
/// so the start is between `sent - t` and `heard - t`. (`beeptest-start`
/// is one: the watch starts its countdown when it comes, so no sooner than
/// the phone's.) Any other `live` bounds it above. The phone asks for a
/// move of the middle of that to its own start, the answer narrows it
/// again, and so on, at most [`SHIFTS`] times, until the middle is within
/// [`SHIFT_NEAR_S`] or the start is [`SHIFT_BEFORE_S`] away. That leaves
/// the two starts within half the difference between the link's delay one
/// way and the other, where following the watch is late by the whole delay
/// of its quickest message. If the middle is still [`SHIFT_FAR_S`] off
/// when no more can be asked, or an answer doesn't come in
/// [`SHIFT_WAIT_S`], the phone follows the watch instead
/// ([`Test::follow_watch`]).
#[derive(Debug, Clone, PartialEq)]
struct Align {
    /// The watch's start is no sooner than this, mono s (as of the last
    /// move it answered).
    lo: f64,
    /// And no later than this.
    hi: f64,
    /// The move asked for and not answered yet: its `n`, and when it went.
    asked: Option<(u32, f64)>,
    /// How many were asked for.
    sent: u32,
}

/// What the phone knows of a test that ended on the watch unheard
/// ([`Finished::unheard`]).
#[derive(Debug, Clone, Copy, Default)]
struct Unheard {
    /// A `state` came since it ended (it, or a later one, started the sync
    /// round that can settle it).
    state_seen: bool,
}

impl Test {
    fn new(m: u32, p: Prog, gps: bool, origin: f64, with: With, now: Clock) -> Test {
        Test {
            m,
            p,
            gps,
            origin,
            slew: None,
            align: None,
            rejoin: false,
            countdown: COUNTDOWN_S,
            with,
            from_phone: false,
            anchored: false,
            heard: None,
            bpm: None,
            gs: None,
            late: None,
            ms: 0,
            tm: 0,
            mt: false,
            mw: false,
            turns: None,
            scored_to: None,
            cue_t: now.mono - origin,
            wall_origin_ms: now.wall_ms + ((origin - now.mono) * 1000.0).round() as i64,
            boundaries: tables::boundaries(m, p),
            rates: Vec::new(),
            pulse: Pulse::default(),
            pb: None,
            paused: None,
            pauses: 0,
            moved: 0.0,
            told: None,
        }
    }

    /// Seconds into the test at `now` (mono s), negative counting down:
    /// by the origin the clock has reached ([`Test::shown_origin`]).
    fn t(&self, now: f64) -> f64 {
        now - self.shown_origin(now)
    }

    /// The origin the clock has at `now`: the origin, or on its way there
    /// at [`SLEW`], so `t` goes on at between half and one and a half
    /// times real time and never jumps.
    fn shown_origin(&self, now: f64) -> f64 {
        let Some((from, at)) = self.slew else {
            return self.origin;
        };
        let moved = SLEW * (now - at).max(0.0);
        if from > self.origin {
            (from - moved).max(self.origin)
        } else {
            (from + moved).min(self.origin)
        }
    }

    /// How far the test got by `now`, s since its start: its time, or where
    /// it was paused.
    fn reached(&self, now: f64) -> f64 {
        self.paused.map_or_else(|| self.t(now), |p| p.t)
    }

    /// Goes on after a pause, from `d` s before where the clock has got to.
    fn resume(&mut self, d: f64, now: f64) {
        let Some(p) = self.paused.take() else {
            return;
        };
        let rest = self.t(now) - p.t;
        self.origin += d;
        self.moved += d;
        if let Some((from, _)) = &mut self.slew {
            *from += d;
        }
        self.wall_origin_ms += (d * 1000.0).round() as i64;
        // (No cue for what went by meanwhile.)
        self.cue_t = if d > 0.0 { p.t } else { self.t(now) };
        let t = self.t(now);
        self.pulse.rested(t, rest);
        if let Some(turns) = &mut self.turns {
            turns.resumed(t);
        }
    }

    /// Tells the watch, if it's in step and can pause.
    fn tell(&mut self, line: String, watch: &WatchState, now: f64, out: &mut Out) {
        if self.following().is_some() && can_live(watch) && watch.pause {
            out.lines.push(line.clone());
            self.told = Some((line, now));
        }
    }

    /// What a `live` says of the watch's pause ([`LiveRun::ps`]) beside the
    /// phone's: whether they agree, so that its time means something. One
    /// that hasn't heard is told again; one that paused before the phone
    /// followed it, or resumed by itself, is taken after.
    fn agree(&mut self, r: &LiveRun, now: f64, out: &mut Out) -> bool {
        let ps = r.ps.unwrap_or_default();
        let on = ps.at.is_some();
        if ps.n > self.pauses {
            // From before this app started.
            self.pauses = ps.n;
            self.paused = ps.at.map(|t| Pause { t });
            self.told = None;
            return true;
        }
        if ps.n == self.pauses {
            if on == self.paused.is_some() {
                self.told = None;
                return true;
            }
            if !on {
                // Resumed on the watch, either way: its time says which.
                log::info!("test: resumed on the watch (t {})", r.t);
                let d = self.t(now) - r.t;
                self.resume(0.0, now);
                self.moved += d;
                self.origin = now - r.t;
                self.slew = None;
                self.wall_origin_ms += (d * 1000.0).round() as i64;
                self.cue_t = r.t;
                return true;
            }
        }
        if let Some((line, at)) = &mut self.told
            && now - *at >= TELL_S
        {
            log::info!("test: the watch hasn't heard: told again");
            *at = now;
            out.lines.push(line.clone());
        }
        false
    }

    /// A better idea of the origin, at `now`: the clock catches up with it
    /// ([`Test::shown_origin`]), unless it's more than [`SLEW_MAX_S`] off.
    fn retime(&mut self, origin: f64, now: f64) {
        let shown = self.shown_origin(now);
        self.slew = ((origin - shown).abs() <= SLEW_MAX_S).then_some((shown, now));
        self.origin = origin;
    }

    /// A `live` for the test while the phone keeps its own time
    /// ([`Align`]): narrows where the watch's start is, and asks the watch
    /// to move it when that's worth it; or gives it up
    /// ([`Test::follow_watch`]).
    fn line_up(&mut self, r: &LiveRun, now: f64, out: &mut Out) {
        let Some(a) = &mut self.align else {
            return;
        };
        match (r.sh, a.asked) {
            (Some((n, moved)), Some((asked, at))) if n == asked => {
                a.lo = (a.lo + moved).max(at - r.t - T_ROUND_S);
                a.hi = (a.hi + moved).min(now - r.t + T_ROUND_S);
                a.asked = None;
            }
            // A move the phone didn't ask for: where the start is now,
            // it can't say.
            (Some(_), _) => return self.follow_watch("a move it didn't ask for"),
            // (One sent before a move asked for was made, if one is.)
            (None, _) => a.hi = a.hi.min(now - r.t + T_ROUND_S),
        }
        if a.lo > a.hi {
            return self.follow_watch("its times don't agree");
        }
        if a.asked.is_some() {
            return;
        }
        // How late the watch's start is, as far as can be told.
        let late = (a.lo + a.hi) / 2.0 - self.origin;
        if late.abs() > SHIFT_NEAR_S && a.sent < SHIFTS && now - self.origin < -SHIFT_BEFORE_S {
            a.sent += 1;
            a.asked = Some((a.sent, now));
            let d = ((-late * 100.0).round() / 100.0).clamp(-link::MAX_SHIFT_S, link::MAX_SHIFT_S);
            log::info!("test: the watch's start is about {late:.2} s late: moving it");
            out.lines.push(link::shift_line(d, a.sent));
        } else if late.abs() > SHIFT_FAR_S {
            self.follow_watch("its start can't be moved now");
        }
    }

    /// Gives up lining the watch up with the phone (`why`, for the log):
    /// the phone follows the watch's time from its next `live`.
    fn follow_watch(&mut self, why: &str) {
        log::info!("test: not lining the watch up ({why}): following it");
        self.align = None;
        self.rejoin = true;
    }

    fn following(&self) -> Option<&str> {
        match &self.with {
            With::Following { f } => Some(f),
            _ => None,
        }
    }

    /// Takes in the watch's course and speeds (they're the watch's test).
    fn set_course(&mut self, m: u32, p: Prog, gps: bool) {
        if (m, p) != (self.m, self.p) {
            self.boundaries = tables::boundaries(m, p);
            self.rates.clear();
            self.pulse = Pulse::default();
        }
        (self.m, self.p, self.gps) = (m, p, gps);
    }

    /// The cues from the last frame's `t` to `t` now, each once, and with
    /// each level's what to say of it, and each target of
    /// `settings` completed; those more than [`LATE_S`] late are passed
    /// over.
    fn cues(&mut self, now: f64, store: &Store, settings: &TestSettings, out: &mut Out) {
        let t = self.t(now);
        let from = self.cue_t;
        if t <= from {
            return;
        }
        let kind = (self.m, self.p, link::tm_kind(self.tm));
        let due = |at: f64| at > from && at <= t && t - at <= LATE_S;
        for k in (1..=link::MAX_COUNTDOWN).rev() {
            if due(-f64::from(k)) {
                out.cues.push(Cue::Tick);
            }
        }
        for (i, b) in self.boundaries.iter().enumerate() {
            if b.t > t {
                break;
            }
            if !due(b.t) {
                continue;
            }
            let cue = match b {
                b if b.is_end() => Cue::End,
                Boundary { first: true, .. } => Cue::Level,
                _ => Cue::Shuttle,
            };
            out.cues.push(cue);
            // (No levels, targets or personal best in interval training.)
            if let Some(iv) = self.p.intervals() {
                if !b.is_end() {
                    out.coach.push(self.pulse.part(iv, b, i as u32, store));
                }
                continue;
            }
            // (Worked out only at a beep: the targets can change while the
            // test runs.)
            let roles = settings
                .has_targets()
                .then(|| {
                    role_boundaries(self.m, self.p, &settings.labels())
                        .into_iter()
                        .find(|(at, _)| *at == i)
                })
                .flatten()
                .map(|(_, roles)| roles)
                .unwrap_or_default();
            // (And the personal best looked up at the first beep of a
            // test of its type.)
            let pb = match self.pb {
                Some((k, at)) if k == kind => at,
                _ => {
                    let at = store
                        .personal_best(kind)
                        .and_then(|pb| pb_boundary(self.m, self.p, pb));
                    self.pb = Some((kind, at));
                    at
                }
            } == Some(i);
            if !roles.is_empty() || pb {
                out.cues.push(Cue::Role);
                out.reached.push(Reached { roles, pb });
            }
            if cue == Cue::Level {
                out.say.push(self.new_level(b));
            }
        }
        self.cue_t = t;
        if let Some(iv) = self.p.intervals() {
            out.coach.extend(self.pulse.coach(iv, t, store));
        }
    }

    /// What there is to say of the level that begins at `b`: the first has
    /// no level before it to have a heart rate over.
    fn new_level(&self, b: &Boundary) -> NewLevel {
        let level = b.level;
        let before = b.stage.checked_sub(1).and_then(|i| self.rates.get(i));
        let bpm = match before {
            Some(&(sum, n)) if n > 0 => Some(((sum + u64::from(n) / 2) / u64::from(n)) as u32),
            _ => None,
        };
        NewLevel {
            level,
            back: b.back,
            speed: tables::speed_text_for(tables::speed(level, self.p), self.p),
            bpm,
            incline: (self.tm != 0)
                .then(|| tables::incline(self.m, level, self.p, self.tm))
                // None to say when no slope can give it.
                .filter(|v| v.is_finite())
                .map(|v| format!("{v:.1}")),
        }
    }

    /// A heart rate the watch sent `t` s into its test (by its own clock):
    /// counted in the level it was in, as run. None (0), or one from the countdown
    /// or past the end, isn't.
    fn heard_rate(&mut self, bpm: u32, t: f64) {
        if bpm == 0 || !(0.0..tables::test_length(self.m, self.p)).contains(&t) {
            return;
        }
        let pos = tables::position(self.m, t, self.p);
        if self.p.intervals().is_some() {
            self.pulse.heard(bpm, t, pos.total);
        }
        let i = pos.stage;
        if self.rates.len() <= i {
            self.rates.resize(i + 1, (0, 0));
        }
        self.rates[i].0 += u64::from(bpm);
        self.rates[i].1 += 1;
    }

    /// The result at `t`.
    fn finish(&self, t: f64, completed: bool, f: Option<String>, on_phone: bool) -> Finished {
        let (t, pos) = if completed {
            let pos = tables::position(self.m, 1e9, self.p);
            (pos.next_at, pos)
        } else {
            let at = self.scored_to.map_or(t, |s| s.0.min(t));
            (t, tables::position(self.m, at, self.p))
        };
        Finished {
            m: self.m,
            p: self.p,
            score: tables::result(self.m, &pos, self.p),
            dist: metres(self.m, self.p, pos.total),
            dur: t,
            f,
            on_phone,
            completed,
            unheard: false,
            late: self
                .scored_to
                .filter(|_| !completed)
                .map(|s| u32::from(s.1)),
            tm: self.tm,
        }
    }

    /// The phone runs it alone: its own turn detection, with Auto stop on.
    fn detect(&mut self) {
        if self.ms > 0 && self.turns.is_none() && matches!(self.with, With::Alone) {
            let mut turns = Turns::new(self.m, self.p, self.ms);
            (turns.mt, turns.mw) = (self.mt, self.mw);
            self.turns = Some(turns);
        }
    }
}

impl Pulse {
    /// A heart rate heard `t` s in, in part `part`.
    fn heard(&mut self, bpm: u32, t: f64, part: u32) {
        self.recent
            .retain(|&(at, _)| at <= t && t - at < COACH_OVER_S);
        self.recent.push((t, bpm));
        match &mut self.high[0] {
            Some((p, high)) if *p == part => *high = (*high).max(bpm),
            now => self.high[1] = now.replace((part, bpm)),
        }
    }

    /// On again at `t` after a pause of `rest` s: the heart rate came down
    /// meanwhile, so it has as long to climb again, up to the
    /// [`COACH_AFTER_S`] it has as a hard part starts.
    fn rested(&mut self, t: f64, rest: f64) {
        self.rested_to = t + rest.clamp(0.0, COACH_AFTER_S);
        self.recent.clear();
        self.now = None;
    }

    /// The hard parts' range, from the maximum heart rate set.
    fn range(&mut self, store: &Store) -> Option<(u32, u32)> {
        *self
            .range
            .get_or_insert_with(|| crate::heart::load(store).hard())
    }

    /// What's said as the part begins that starts at boundary `b`, the
    /// `part`th.
    fn part(&mut self, iv: Intervals, b: &Boundary, part: u32, store: &Store) -> Coach {
        let (n, of) = (b.level, u32::from(iv.sets));
        if n == 0 {
            Coach::Warm {
                secs: iv.warm.into(),
                target: crate::heart::load(store).recovery(),
            }
        } else if b.first {
            Coach::Hard {
                n,
                of,
                secs: iv.work.into(),
                target: self.range(store),
            }
        } else {
            // (The recovery's own first reading may have come already.)
            let before = self.high.into_iter().flatten().find(|h| h.0 + 1 == part);
            Coach::Recover {
                n,
                of,
                secs: iv.rest.into(),
                high: before.map(|(_, high)| high),
            }
        }
    }

    /// At `t`: whether the heart rate is out of the hard part's range
    /// ([`Pulse::now`]), and that to say, when it hasn't been said for
    /// [`COACH_AGAIN_S`].
    fn coach(&mut self, iv: Intervals, t: f64, store: &Store) -> Option<Coach> {
        self.now = self.out_of_range(iv, t, store);
        let now = self.now?;
        if self
            .said
            .is_some_and(|(_, at)| (0.0..COACH_AGAIN_S).contains(&(t - at)))
        {
            return None;
        }
        self.said = Some((now, t));
        Some(now)
    }

    fn out_of_range(&mut self, iv: Intervals, t: f64, store: &Store) -> Option<Coach> {
        // How far into its hard part the interval is.
        let t0 = t - f64::from(iv.warm);
        if t0 < 0.0 || t < self.rested_to {
            return None;
        }
        let into = t0 % f64::from(iv.each());
        if into < COACH_AFTER_S || f64::from(iv.work) - into < COACH_UNTIL_S {
            return None;
        }
        let recent = self
            .recent
            .iter()
            .filter(|&&(at, _)| (0.0..COACH_OVER_S).contains(&(t - at)));
        let (sum, n) = recent.fold((0, 0), |(sum, n), &(_, bpm)| (sum + bpm, n + 1));
        if n < COACH_READINGS {
            return None;
        }
        let (lo, hi) = self.range(store)?;
        let mean = f64::from(sum) / n as f64;
        if mean < f64::from(lo) {
            Some(Coach::Faster)
        } else if mean > f64::from(hi) {
            Some(Coach::Ease)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Default)]
enum State {
    #[default]
    Ready,
    Test(Box<Test>),
    Done(Finished),
}

/// The phone's test: see the module's docs.
#[derive(Debug, Default)]
pub struct Run {
    state: State,
    /// The Test page is showing.
    showing: bool,
    /// When `beeptest-live` last went (on), mono s.
    live_sent: Option<f64>,
    /// When the watch last sent a `live` of any kind, mono s.
    heard: Option<f64>,
    /// The watch's tests that ended here, newest last, until the watch's
    /// `idle` for each.
    ended: Vec<String>,
    /// When the UI last gave an input ([`Input::is_ui`]), mono s.
    ui_at: Option<f64>,
    /// Cues that came with an input from outside the UI, and when: they
    /// play on the next frame, unless that's more than [`LATE_S`] later.
    held: Vec<(f64, Cue)>,
    /// The origin of the last test the phone asked the watch for and then
    /// ran alone, mono s.
    asked: Option<f64>,
    /// The watch's test that is that one, if it reported it (and hasn't
    /// said it's over): cancelled on the watch, never followed.
    phantom: Option<String>,
    /// While [`State::Done`] is [`Finished::unheard`].
    unheard: Unheard,
    /// [`Snapshot::cancelled_on_watch`].
    cancelled_on_watch: bool,
}

/// Whether the phone may send the live link's lines to the watch: its last
/// `state` said `live`.
fn can_live(watch: &WatchState) -> bool {
    watch.live
}

impl Run {
    pub fn new() -> Run {
        Run::default()
    }

    /// Counting down or running.
    pub fn active(&self) -> bool {
        matches!(self.state, State::Test(_))
    }

    /// Runs `input` at `now`. `watch` is what the watch last said (whether
    /// it can do the live link), `settings` the phone's (what Start runs).
    /// `store` keeps a test the phone ran alone.
    pub fn handle(
        &mut self,
        store: &Store,
        input: Input,
        watch: &WatchState,
        settings: &TestSettings,
        now: Clock,
    ) -> Out {
        let mut out = Out::default();
        let ui = input.is_ui();
        if ui {
            self.ui_at = Some(now.mono);
        }
        match input {
            Input::Start => self.start(watch, settings, now, &mut out),
            Input::Stop { cancel } => self.stop(store, cancel, watch, now, &mut out),
            Input::Pause => self.pause(watch, now, &mut out),
            Input::Resume { rejoin } => self.resume(rejoin, watch, now, &mut out),
            Input::Closed => {
                if self.active() {
                    log::info!("test: the app is closing: stop");
                }
                self.stop(store, false, watch, now, &mut out);
            }
            Input::New => {
                self.cancelled_on_watch = false;
                if matches!(self.state, State::Done(_)) {
                    self.state = State::Ready;
                }
            }
            Input::Page(on) => {
                self.showing = on;
                // Leaving a finished test is done with it: Test is a new
                // one next (Chris, 29 Dec).
                if !on && matches!(self.state, State::Done(_)) {
                    self.state = State::Ready;
                }
                // (Off goes from the frame, once no test is active.)
                if on && can_live(watch) {
                    out.lines.push(link::live_line(true));
                    self.live_sent = Some(now.mono);
                }
            }
            Input::Live(live) => {
                self.heard = Some(now.mono);
                self.live(store, live, watch, now, &mut out);
            }
            Input::WatchRun(run) => self.watch_run(store, run, now, &mut out),
            Input::Synced => self.synced(store),
            Input::Frame => {}
            Input::Motion(readings) => self.motion(store, &readings, now, &mut out),
            Input::Link(up) => {
                if up {
                    // The watch forgot the live link when the link
                    // dropped: say it now.
                    if self.wants_live(now.mono) && can_live(watch) {
                        out.lines.push(link::live_line(true));
                        self.live_sent = Some(now.mono);
                    }
                } else {
                    // Nothing more will come: lost now, not in 10 s.
                    self.heard = None;
                    if let State::Test(test) = &mut self.state {
                        test.heard = test.heard.map(|h| h.min(now.mono - LOST_S));
                    }
                }
            }
        }
        self.frame(store, watch, settings, now, ui, &mut out);
        if ui {
            // What came meanwhile from outside the UI, unless too late.
            let held: Vec<Cue> = std::mem::take(&mut self.held)
                .into_iter()
                .filter(|&(at, _)| (0.0..=LATE_S).contains(&(now.mono - at)))
                .map(|(_, c)| c)
                .collect();
            out.cues.splice(0..0, held);
        } else {
            self.held.extend(out.cues.drain(..).map(|c| (now.mono, c)));
        }
        out
    }

    /// The phone's own turn detection wants its sensors' readings
    /// ([`Input::Motion`]).
    pub fn wants_motion(&self) -> bool {
        matches!(&self.state, State::Test(t) if t.turns.is_some())
    }

    /// The sensors' readings: a beep reached late is cued, and Auto stop's
    /// number of them in a row ends the test, scored to the last beep
    /// reached in time (its time and log run to now, as the watch's).
    fn motion(&mut self, store: &Store, readings: &[Motion], now: Clock, out: &mut Out) {
        let State::Test(test) = &mut self.state else {
            return;
        };
        if test.paused.is_some() {
            return;
        }
        let at: Vec<f64> = readings.iter().map(|r| test.t(r.t())).collect();
        let Some(turns) = test.turns.as_mut() else {
            return;
        };
        let mut stop = None;
        for (r, t) in readings.iter().zip(at) {
            match turns.motion(r, t) {
                Some(Turned::Miss { x, k }) => {
                    log::info!("test: late for beep {k} ({x} counted)");
                    out.cues.push(Cue::Late);
                }
                Some(Turned::Stop { g }) => {
                    stop = Some((turns.beep_at(g) + 0.001, turns.count()));
                    break;
                }
                None => {}
            }
        }
        if let Some(to) = stop {
            log::info!("test: Auto stop, {} late", to.1);
            test.scored_to = Some(to);
            test.turns = None;
            let t = test.t(now.mono);
            self.end(store, t, false, out);
        }
    }

    /// The app is on screen: the UI gave an input in the last
    /// [`UI_GONE_S`].
    fn on_screen(&self, now: f64) -> bool {
        self.ui_at
            .is_some_and(|u| (0.0..UI_GONE_S).contains(&(now - u)))
    }

    /// Whether the watch should be sending `live`: the Test page shows, or
    /// a test counts down or runs (to hear it stop on the watch), with the
    /// app on screen.
    fn wants_live(&self, now: f64) -> bool {
        (self.showing || self.active()) && self.on_screen(now)
    }

    /// Every input ends here: the waits, and with the UI's (`ui`) the cues
    /// and the end of the test; the repeat of `beeptest-live`, and its off
    /// once nothing needs it.
    fn frame(
        &mut self,
        store: &Store,
        watch: &WatchState,
        settings: &TestSettings,
        now: Clock,
        ui: bool,
        out: &mut Out,
    ) {
        if let State::Test(test) = &mut self.state {
            let mut alone = None;
            if let With::Joining { since } = test.with
                && now.mono - since >= JOIN_WAIT_S
            {
                log::info!("test: no answer from the watch: running alone");
                test.with = With::Alone;
                test.align = None;
                test.detect();
                alone = Some(test.origin);
            }
            if let Some((_, at)) = test.align.as_ref().and_then(|a| a.asked)
                && now.mono - at >= SHIFT_WAIT_S
            {
                test.follow_watch("no answer to a move");
            }
            let ended = (ui && test.paused.is_none()).then(|| {
                test.cues(now.mono, store, settings, out);
                test.t(now.mono)
            });
            let length = tables::test_length(test.m, test.p);
            if let Some(origin) = alone {
                // A `beeptest-start` that reaches the watch late mustn't
                // leave a test running there: this goes after it.
                self.asked = Some(origin);
                if can_live(watch) {
                    out.lines.push(link::stop_line(true));
                    self.live_sent.get_or_insert(now.mono);
                }
            }
            if let Some(t) = ended
                && t >= length
            {
                self.end(store, t, true, out);
            } else if let State::Test(test) = &self.state
                && let Some(p) = test.paused
                && test.t(now.mono) - p.t >= PAUSE_MAX_S
            {
                log::info!("test: paused too long: stop");
                self.stop(store, false, watch, now, out);
            }
        }
        if can_live(watch)
            && self.wants_live(now.mono)
            && self
                .live_sent
                .is_none_or(|at| now.mono - at >= LIVE_REPEAT_S || now.mono < at)
        {
            out.lines.push(link::live_line(true));
            self.live_sent = Some(now.mono);
        }
        if !self.showing && !self.active() && self.live_sent.take().is_some() {
            out.lines.push(link::live_line(false));
        }
    }

    fn start(&mut self, watch: &WatchState, settings: &TestSettings, now: Clock, out: &mut Out) {
        if self.active() {
            return;
        }
        let (p, gps) = (settings.p, settings.gps);
        let m = tables::course_for(settings.m, p);
        let mut cd = settings.cd;
        // (A watch whose app hasn't got these, the police test on 0.0.7
        // say, isn't asked: its test wouldn't be this one.)
        let with = if can_live(watch) && watch.takes(m, p) {
            // (The watch turns the live link on with it, as with `-stop`:
            // the repeats keep their time, if they're going.)
            // (A watch app without the setting takes no longer a countdown:
            // the phone's is that then too, so they start together.)
            if watch.cd.is_none() {
                cd = cd.min(link::OLD_MAX_COUNTDOWN);
            }
            out.lines.push(link::start_line(m, p, gps, cd));
            self.live_sent.get_or_insert(now.mono);
            With::Joining { since: now.mono }
        } else {
            With::Alone
        };
        let mut test = Test::new(m, p, gps, now.mono + f64::from(cd), with, now);
        test.countdown = f64::from(cd);
        test.from_phone = true;
        // On a treadmill there are no turns to see, and in interval
        // training neither turns nor inclines.
        let intervals = p.intervals().is_some();
        test.tm = if settings.treadmill() && !intervals {
            settings.tm
        } else {
            0
        };
        test.ms = if settings.treadmill() || intervals {
            0
        } else {
            settings.miss.min(link::MAX_MISS)
        };
        (test.mt, test.mw) = (settings.mt, settings.mw);
        test.detect();
        // The phone's clock is the test's when the watch can move its
        // start to it: the watch starts no sooner than the phone.
        if watch.shift && matches!(test.with, With::Joining { .. }) {
            test.align = Some(Align {
                lo: test.origin,
                hi: f64::INFINITY,
                asked: None,
                sent: 0,
            });
        }
        self.cancelled_on_watch = false;
        // The first second of the countdown plays now.
        test.cue_t -= 1e-6;
        log::info!("test: start {m} m {p} ({:?})", test.with);
        self.state = State::Test(Box::new(test));
    }

    fn pause(&mut self, watch: &WatchState, now: Clock, out: &mut Out) {
        let State::Test(test) = &mut self.state else {
            return;
        };
        let t = test.t(now.mono);
        if test.paused.is_some() || t < 0.0 {
            return;
        }
        // (As the watch is told it, so that both have the same.)
        let t = (t * 100.0).floor() / 100.0;
        log::info!("test: paused at {t:.2} s");
        test.paused = Some(Pause { t });
        test.pauses += 1;
        test.tell(link::pause_line(test.pauses, t), watch, now.mono, out);
    }

    fn resume(&mut self, rejoin: bool, watch: &WatchState, now: Clock, out: &mut Out) {
        let State::Test(test) = &mut self.state else {
            return;
        };
        let Some(p) = test.paused else {
            return;
        };
        if !rejoin && test.following().is_some() && !watch.pause {
            return; // the watch's test went on
        }
        let d = if rejoin {
            0.0
        } else {
            ((test.t(now.mono) - p.t) * 100.0).round() / 100.0
        };
        log::info!("test: resumed, {d:.2} s later");
        test.resume(d, now.mono);
        test.tell(link::resume_line(test.pauses, d), watch, now.mono, out);
    }

    fn stop(&mut self, store: &Store, cancel: bool, watch: &WatchState, now: Clock, out: &mut Out) {
        let State::Test(test) = &self.state else {
            return;
        };
        let t = test.reached(now.mono);
        let sent = out.lines.len();
        match &test.with {
            With::Following { f } => {
                if can_live(watch) {
                    out.lines.push(link::stop_line(cancel || t < 0.0));
                }
                let f = f.clone();
                self.remember(&f);
            }
            With::Joining { .. } => {
                // The watch may have started it: it mustn't go on.
                if can_live(watch) {
                    out.lines.push(link::stop_line(true));
                }
            }
            With::Alone => {
                // The test it asked for, that the watch started late.
                if self.phantom.is_some() && can_live(watch) {
                    out.lines.push(link::stop_line(true));
                }
            }
        }
        if out.lines.len() > sent {
            // The watch turns the live link on with it: off again from
            // the frame, unless the page shows.
            self.live_sent.get_or_insert(now.mono);
        }
        if cancel || t < 0.0 {
            log::info!("test: cancelled at {t:.1} s");
            self.state = State::Ready;
        } else {
            self.end(store, t, false, out);
        }
    }

    /// The test ends at `t` (`completed`: run to the end): the end's cue
    /// (unless the frame played it), the result kept if the phone ran it
    /// alone, done.
    fn end(&mut self, store: &Store, t: f64, completed: bool, out: &mut Out) {
        let State::Test(test) = &self.state else {
            return;
        };
        if !completed {
            out.cues.push(Cue::End);
        }
        let finished = match &test.with {
            With::Following { f } => {
                let f = f.clone();
                self.remember(&f);
                let State::Test(test) = &self.state else {
                    return;
                };
                test.finish(t, completed, Some(f), false)
            }
            // Waiting for the watch is alone, as far as the result goes.
            With::Alone | With::Joining { .. } => {
                let mut done = test.finish(t, completed, None, true);
                done.f = save_alone(store, test, &done);
                out.changed |= done.f.is_some();
                done
            }
        };
        log::info!(
            "test: done, {} at {:.1} s{}",
            finished.score.text(),
            finished.dur,
            if finished.on_phone { " (phone)" } else { "" }
        );
        self.state = State::Done(finished);
    }

    fn remember(&mut self, f: &str) {
        if !self.ended.iter().any(|e| e == f) {
            if self.ended.len() >= ENDED {
                self.ended.remove(0);
            }
            self.ended.push(f.to_string());
        }
    }

    fn live(&mut self, store: &Store, live: Live, watch: &WatchState, now: Clock, out: &mut Out) {
        match live {
            Live::Run(r) => self.live_run(r, watch, now, out),
            Live::Idle { f, end } => {
                // The watch's word that `f` is over (or that it has no
                // test): its events come in order, so nothing sent before
                // it can come after, and a `live` of that name from now on
                // is a new test (one started again within the second).
                if let Some(f) = &f {
                    self.ended.retain(|e| e != f);
                }
                if f.is_none() || f == self.phantom {
                    self.phantom = None;
                }
                let State::Test(test) = &self.state else {
                    return;
                };
                let Some(followed) = test.following() else {
                    // Ours, alone or not yet answered: the watch's idle
                    // says nothing about it.
                    return;
                };
                if f.as_deref().is_some_and(|f| f != followed) {
                    return;
                }
                let followed = followed.to_string();
                let t = test.reached(now.mono);
                let completed = t >= tables::test_length(test.m, test.p);
                match end {
                    Some(Ended::Saved) => {
                        self.end(store, t, completed, out);
                        self.ended.retain(|e| *e != followed);
                    }
                    Some(Ended::Cancelled) => {
                        log::info!("test: cancelled on the watch");
                        self.state = State::Ready;
                        self.cancelled_on_watch = true;
                    }
                    // No test on the watch: it ended unheard.
                    None => self.ended_unheard(store, t, completed, out),
                }
            }
        }
    }

    /// The watch's `state`: a followed test it no longer runs ended there,
    /// unheard (`live` was off: the app in the background, the watch out
    /// of reach). One being joined is left alone: a `state` the watch sent
    /// before it heard `beeptest-start` can still come.
    fn watch_run(&mut self, store: &Store, run: Option<String>, now: Clock, out: &mut Out) {
        match &self.state {
            State::Test(test) => {
                let Some(f) = test.following() else {
                    return;
                };
                if run.as_deref() == Some(f) {
                    return;
                }
                let t = test.reached(now.mono);
                let completed = t >= tables::test_length(test.m, test.p);
                self.ended_unheard(store, t, completed, out);
                self.unheard.state_seen = true;
            }
            State::Done(done) if done.unheard && run.as_deref() != done.f.as_deref() => {
                self.unheard.state_seen = true;
            }
            _ => {}
        }
    }

    /// The followed test is no longer on the watch, and the phone didn't
    /// hear how it ended: run to its end (the watch saved it), cancelled in
    /// its countdown (nothing to save), or ended on the watch, its result
    /// (if it was saved) to come with the sync. No score by the phone's
    /// clock, and no cue.
    fn ended_unheard(&mut self, store: &Store, t: f64, completed: bool, out: &mut Out) {
        let State::Test(test) = &self.state else {
            return;
        };
        let Some(f) = test.following().map(str::to_string) else {
            return;
        };
        if completed {
            return self.end(store, t, true, out);
        }
        let mut done = test.finish(0.0, false, Some(f.clone()), false);
        self.remember(&f);
        if t < 0.0 {
            log::info!("test: {f} is gone from the watch in its countdown");
            self.state = State::Ready;
            self.cancelled_on_watch = true;
            return;
        }
        log::info!("test: {f} ended on the watch, unheard, at about {t:.1} s");
        (done.score, done.dist, done.dur, done.unheard) = (Score::default(), 0, 0.0, true);
        self.state = State::Done(done);
        self.unheard = Unheard::default();
        self.synced_result(store);
    }

    /// A sync round finished: the result of a test that ended unheard is
    /// here (its score is the watch's), or, once a `state` has come since
    /// it ended, it isn't coming (it was cancelled).
    fn synced(&mut self, store: &Store) {
        if self.synced_result(store) {
            return;
        }
        if let State::Done(done) = &self.state
            && done.unheard
            && self.unheard.state_seen
        {
            log::info!("test: no result for {:?}: cancelled on the watch", done.f);
            self.state = State::Ready;
            self.cancelled_on_watch = true;
        }
    }

    /// Fills in an unheard end from the watch's result, if the store has
    /// it: whether it did.
    fn synced_result(&mut self, store: &Store) -> bool {
        let State::Done(done) = &mut self.state else {
            return false;
        };
        if !done.unheard {
            return false;
        }
        let Some(r) = done.f.as_deref().and_then(|f| store.result(f)) else {
            return false;
        };
        let e = &r.entry;
        let last = tables::shuttles(e.m, e.p);
        done.score = Score {
            level: e.l,
            shuttle: e.s,
        };
        (done.m, done.p, done.dist, done.dur) = (e.m, e.p, e.d, f64::from(e.dur));
        done.completed = e.l as usize == last.len() && last.last() == Some(&e.s);
        done.unheard = false;
        true
    }

    fn live_run(&mut self, r: LiveRun, watch: &WatchState, now: Clock, out: &mut Out) {
        if self.ended.contains(&r.f) {
            return;
        }
        let estimate = now.mono - r.t;
        // Whether the watch is paused, or not, as the phone is: until it
        // is, its time is of before it heard.
        let agree = match &mut self.state {
            State::Test(test)
                if test.following() == Some(&r.f) && can_live(watch) && watch.pause =>
            {
                test.agree(&r, now.mono, out)
            }
            _ => true,
        };
        // The test the phone asked for and then ran alone, that the watch
        // started late: cancelled there, never followed.
        let free = match &self.state {
            State::Test(test) => test.with == With::Alone,
            State::Ready | State::Done(_) => true,
        };
        let (lo, hi) = ASKED_WINDOW_S;
        if free
            && self
                .asked
                .is_some_and(|o| (lo..=hi).contains(&(estimate - o)))
        {
            log::info!("test: {} is the test asked for late: cancelled", r.f);
            self.remember(&r.f);
            self.phantom = Some(r.f);
            if can_live(watch) {
                out.lines.push(link::stop_line(true));
                self.live_sent.get_or_insert(now.mono);
            }
            return;
        }
        let follow = match &mut self.state {
            State::Test(test) => match &test.with {
                // Never taken over.
                With::Alone => return,
                With::Following { f } if *f == r.f => {
                    // (Not while the phone keeps its own time.)
                    if agree && test.align.is_none() && (test.rejoin || estimate < test.origin) {
                        test.rejoin = false;
                        test.retime(estimate, now.mono);
                    }
                    false
                }
                With::Joining { .. } => {
                    // The watch's answer to Start: its timeline from now,
                    // unless the watch is to move to the phone's.
                    log::info!("test: in step with the watch's {} (t {})", r.f, r.t);
                    if test.align.is_none() {
                        test.retime(estimate, now.mono);
                    }
                    test.anchored = true;
                    test.with = With::Following { f: r.f.clone() };
                    false
                }
                // Another test on the watch: that's the one to show.
                With::Following { .. } => true,
            },
            State::Ready | State::Done(_) => true,
        };
        if follow {
            log::info!("test: following the watch's {} (t {})", r.f, r.t);
            self.cancelled_on_watch = false;
            let mut test = Test::new(
                r.m,
                r.p,
                r.gps,
                estimate,
                With::Following { f: r.f.clone() },
                now,
            );
            test.anchored = true;
            test.countdown = f64::from(watch.cd.unwrap_or(link::COUNTDOWN)).max(-r.t);
            if let Some(ps) = r.ps {
                test.pauses = ps.n;
                test.paused = ps.at.map(|t| Pause { t });
            }
            self.state = State::Test(Box::new(test));
        }
        let State::Test(test) = &mut self.state else {
            return;
        };
        test.set_course(r.m, r.p, r.gps);
        if can_live(watch) {
            test.line_up(&r, now.mono, out);
        } else if test.align.is_some() {
            test.follow_watch("the watch app changed");
        }
        // Given up with this one: the watch's time from it.
        if test.rejoin && agree {
            test.rejoin = false;
            test.retime(estimate, now.mono);
        }
        test.heard = Some(now.mono);
        if agree && test.paused.is_none() {
            test.heard_rate(r.bpm, r.t);
        }
        test.bpm = Some((r.bpm, now.mono));
        test.gs = r.gs.map(|g| (g, now.mono));
        test.late = r.miss.zip(r.late).map(|(of, x)| Late {
            x,
            of,
            mt: r.mt,
            mw: r.mw,
        });
        // The watch's treadmill mode, from one that has it.
        if watch.tm.is_some() {
            test.tm = r.tm;
        }
    }

    /// What the Test page draws at `now` (mono s). `watch` and `settings`
    /// as for [`Run::handle`].
    pub fn snapshot(&self, now: f64, watch: &WatchState, settings: &TestSettings) -> Snapshot {
        let heard = self.heard.is_some_and(|h| now - h < LOST_S);
        // Too old for the live link, or for this test (the police test
        // came after it).
        let needs_update =
            watch.version.is_some() && (!watch.live || !watch.takes(settings.m, settings.p));
        let idle_line = |alone: WatchLine| {
            if needs_update {
                WatchLine::NeedsUpdate
            } else if heard {
                alone
            } else {
                WatchLine::NotConnected
            }
        };
        let mut s = Snapshot {
            phase: Phase::Ready,
            paused: None,
            moved: 0.0,
            watch: idle_line(WatchLine::InStep),
            m: settings.m,
            p: settings.p,
            gps: settings.gps,
            anchored: false,
            from_phone: false,
            t: 0.0,
            countdown: f64::from(settings.cd),
            level: 1,
            shuttle: 0,
            shuttles: tables::shuttles(settings.m, settings.p)[0],
            back_from: None,
            next: None,
            stage: 0,
            left: tables::shuttle_time(settings.m, 1, settings.p),
            dur: tables::shuttle_time(settings.m, 1, settings.p),
            speed: tables::speed(1, settings.p),
            dist: 0,
            total: 0,
            bpm: None,
            gps_speed: None,
            late: None,
            off_you: false,
            tm: if settings.treadmill() && settings.p.intervals().is_none() {
                settings.tm
            } else {
                0
            },
            coach: None,
            result: None,
            cancelled_on_watch: false,
        };
        match &self.state {
            State::Ready => Snapshot {
                cancelled_on_watch: self.cancelled_on_watch,
                ..s
            },
            State::Done(done) => {
                let tab = tables::shuttles(done.m, done.p);
                let level = done.score.level.max(1);
                Snapshot {
                    phase: Phase::Done,
                    m: done.m,
                    p: done.p,
                    t: done.dur,
                    level: done.score.level,
                    shuttle: done.score.shuttle,
                    shuttles: tab[(level as usize - 1).min(tab.len() - 1)],
                    left: 0.0,
                    speed: tables::speed(level, done.p),
                    dist: done.dist,
                    total: done.dist / done.m.max(1),
                    tm: done.tm,
                    result: Some(done.clone()),
                    ..s
                }
            }
            State::Test(test) => {
                let t = test.reached(now);
                s.moved = test.moved;
                s.paused = test.paused.map(|_| {
                    let t = test.t(now);
                    let by_now = tables::position(test.m, t, test.p);
                    Paused {
                        t,
                        now: (!by_now.done).then(|| (by_now.level, by_now.shuttle + 1)),
                        can_resume: test.following().is_none() || watch.pause,
                    }
                });
                let recent = |at: f64| now - at < READING_S && now >= at;
                s.phase = if t < 0.0 {
                    Phase::Countdown
                } else {
                    Phase::Running
                };
                s.watch = match &test.with {
                    With::Following { .. } if test.heard.is_some_and(|h| now - h < LOST_S) => {
                        WatchLine::InStep
                    }
                    With::Following { .. } => WatchLine::Lost,
                    With::Joining { .. } => WatchLine::Joining,
                    With::Alone => idle_line(WatchLine::Alone),
                };
                (s.m, s.p, s.gps) = (test.m, test.p, test.gps);
                s.tm = test.tm;
                s.anchored = test.anchored;
                s.from_phone = test.from_phone;
                s.countdown = test.countdown;
                s.put(t);
                let live = test.following().is_some();
                s.bpm = test
                    .bpm
                    .filter(|&(b, at)| live && b > 0 && recent(at))
                    .map(|(b, _)| b);
                s.gps_speed = test
                    .gs
                    .filter(|&(_, at)| live && test.gps && recent(at))
                    .map(|(g, _)| g);
                s.coach = test
                    .pulse
                    .now
                    .filter(|_| s.bpm.is_some() && s.paused.is_none());
                s.late = test.late.filter(|_| live);
                if let Some(turns) = test.turns.as_ref().filter(|_| !live && t >= 0.0) {
                    s.late = turns.sure().then_some(Late {
                        x: turns.count(),
                        of: turns.ms,
                        mt: turns.mt,
                        mw: turns.mw,
                    });
                    s.off_you = turns.on_you() == OnYou::No;
                }
                s
            }
        }
    }
}

/// Which of [`tables::boundaries`] of a test on `m` m with speeds `p` end
/// a shuttle that is a target (`labels`, a point of the test each:
/// `crate::targets::labels`), with any speeds: the same level and shuttle
/// of its table (the level's end for one past its shuttles), as the Test
/// page's labels. Each with the names of the targets there, in order:
/// those of points that fall on the same boundary together.
fn role_boundaries(m: u32, p: Prog, labels: &[crate::targets::Label]) -> Vec<(usize, Vec<String>)> {
    let tab = tables::shuttles(tables::course_for(m, p), p);
    let mut out: Vec<(usize, Vec<String>)> = Vec::new();
    for l in labels
        .iter()
        .filter(|l| l.level >= 1 && l.level as usize <= tab.len())
    {
        let shuttle = l.shuttle.min(tab[l.level as usize - 1]);
        let at = tables::total_shuttles(m, l.level, shuttle, p) as usize;
        match out.last_mut() {
            Some((last, names)) if *last == at => names.extend(l.names.iter().cloned()),
            _ => out.push((at, l.names.clone())),
        }
    }
    out
}

/// The boundary of an `m` metre test at speeds `p` at which it passes
/// personal best `pb`: its own shuttle's end, where the ring's fill
/// crosses the PB line (a 9.4 as 9.4 is completed; a 7.0, as level 6
/// ends; a 6.10+2, two shuttles into the step back after it). `None` for a best of the whole test (nothing past it), or none
/// (0.0).
fn pb_boundary(m: u32, p: Prog, pb: Point) -> Option<usize> {
    let Point { score, back } = pb;
    let tab = tables::shuttles(tables::course_for(m, p), p);
    let i = (score.level as usize).checked_sub(1)?;
    let of = *tab.get(i)?;
    let done = tables::total_shuttles(m, score.level, score.shuttle.min(of), p) + back;
    let last = tab.len() as u32;
    let total = tables::total_shuttles(m, last, *tab.last()?, p);
    (done > 0 && done < total).then_some(done as usize)
}

/// The name of the log of a test the phone ran alone that started at
/// `wall_ms`: `beepphone.<Unix s>.csv`.
pub fn phone_log_name(wall_ms: i64) -> String {
    format!("beepphone.{}.csv", wall_ms.div_euclid(1000).max(0))
}

/// The log of a test the phone ran alone, in the watch's CSV format
/// (`lib.js`): the start line (`start`, the start in Unix ms, the time
/// zone as `getTimezoneOffset`, the course, the progression's text form), a
/// sample a second from 0 to `done.dur` with no heart rate (and one on each
/// level's start, steps back too, as the watch writes, so exported laps
/// line up), the
/// last at the end, and the end line. Its history entry beside it.
pub fn phone_log(
    m: u32,
    p: Prog,
    wall_origin_ms: i64,
    tz_offset_min: i32,
    done: &Finished,
) -> (String, Entry) {
    use crate::beeplog::to_fixed;
    let mut s = format!("start,{wall_origin_ms},{tz_offset_min},{m},{}\n", p.text());
    let sample = |s: &mut String, t: f64| {
        let pos = tables::position(m, t, p);
        let span = pos.next_at - pos.shuttle_start;
        let mut f = if span > 0.0 {
            (t - pos.shuttle_start) / span
        } else {
            0.0
        };
        if f.is_nan() || f <= 0.0 {
            f = 0.0;
        }
        if f > 1.0 {
            f = 1.0;
        }
        let dist = if p.intervals().is_some() {
            0.0
        } else {
            (f64::from(pos.total) + f) * f64::from(m)
        };
        s.push_str(&format!(
            "{},0,0,{},{},{}\n",
            to_fixed(t, 1),
            pos.level,
            pos.shuttle,
            to_fixed(dist, 1)
        ));
    };
    let end = done.dur.max(0.0);
    let levels: Vec<f64> = tables::boundaries(m, p)
        .iter()
        // (A recovery's start is a lap's too.)
        .filter(|b| (b.first || p.intervals().is_some()) && b.t > 0.0 && !b.is_end() && b.t < end)
        .map(|b| b.t)
        .collect();
    let mut next_level = levels.iter().peekable();
    let mut second = 0.0;
    while second <= end {
        while let Some(&&at) = next_level.peek() {
            if at >= second {
                break;
            }
            sample(&mut s, at);
            next_level.next();
        }
        sample(&mut s, second);
        second += 1.0;
    }
    for &at in next_level {
        sample(&mut s, at);
    }
    sample(&mut s, end);
    s.push_str(&format!(
        "end,{},{},{},{},0,0\n",
        to_fixed(end, 1),
        done.score.level,
        done.score.shuttle,
        done.dist
    ));
    let entry = Entry {
        f: phone_log_name(wall_origin_ms),
        t: wall_origin_ms,
        m,
        p,
        l: done.score.level,
        s: done.score.shuttle,
        d: done.dist,
        dur: end.round() as u32,
        max: 0,
        avg: 0,
        late: done.late,
        tm: 0,
    };
    (s, entry)
}

/// Keeps a test the phone ran alone; its log's name, or `None` if it
/// couldn't be written (logged).
fn save_alone(store: &Store, test: &Test, done: &Finished) -> Option<String> {
    let tz = -crate::watch_ble::utc_offset(test.wall_origin_ms.div_euclid(1000)) / 60;
    let (log, mut entry) = phone_log(test.m, test.p, test.wall_origin_ms, tz, done);
    entry.tm = test.tm;
    match store.add_phone_result(&entry, &log) {
        Ok(()) => Some(entry.f),
        Err(e) => {
            log::error!("test: can't keep {}: {e}", entry.f);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Live;

    const F: &str = "beeptest.1781344800.csv";

    struct T {
        _dir: tempfile::TempDir,
        store: Store,
        run: Run,
        watch: WatchState,
        settings: TestSettings,
        now: f64,
    }

    impl T {
        fn new(live: bool) -> T {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::open(dir.path()).unwrap();
            T {
                _dir: dir,
                store,
                run: Run::new(),
                watch: WatchState {
                    version: Some("0.0.7".into()),
                    live,
                    ..WatchState::default()
                },
                // The police roles on the rings: their bell's cues.
                settings: TestSettings {
                    roles: true,
                    ..TestSettings::default()
                },
                now: 1000.0,
            }
        }

        fn clock(&self) -> Clock {
            Clock {
                mono: self.now,
                wall_ms: 1_781_344_800_000 + ((self.now - 1000.0) * 1000.0) as i64,
            }
        }

        fn go(&mut self, input: Input) -> Out {
            let now = self.clock();
            self.run
                .handle(&self.store, input, &self.watch, &self.settings, now)
        }

        /// Frames every `step` s until `until`: the cues played.
        fn frames(&mut self, until: f64, step: f64) -> Vec<(f64, Cue)> {
            let mut cues = Vec::new();
            while self.now < until {
                self.now = (self.now + step).min(until);
                for c in self.go(Input::Frame).cues {
                    cues.push((self.now, c));
                }
            }
            cues
        }

        fn snap(&self) -> Snapshot {
            self.run.snapshot(self.now, &self.watch, &self.settings)
        }
    }

    fn run_event(t: f64, bpm: u32) -> Input {
        live_of(F, t, bpm)
    }

    /// A `live` for the watch's test `f`, `t` s in.
    fn live_of(f: &str, t: f64, bpm: u32) -> Input {
        Input::Live(Live::Run(LiveRun {
            mt: false,
            mw: false,
            f: f.into(),
            m: 20,
            p: Prog::STANDARD,
            gps: false,
            t,
            bpm,
            gs: None,
            sh: None,
            ps: None,
            miss: None,
            late: None,
            tm: 0,
        }))
    }

    /// Interval training `iv` on the watch, followed from its start, with a
    /// maximum heart rate of 200: hard parts at 180 to 190.
    fn intervals(iv: &str) -> T {
        let mut t = T::new(true);
        t.watch.iv = true;
        t.settings.p = Prog::parse_text(iv).unwrap();
        let heart = crate::heart::Heart {
            max: Some(200),
            ..Default::default()
        };
        crate::heart::save(&t.store, heart).unwrap();
        // (Heard of in its countdown.)
        t.now = 998.0;
        t
    }

    /// Runs on `to` s into the test started at mono 1000, the watch saying
    /// `bpm` each second: what the phone says, and when.
    fn coached(t: &mut T, to: i32, bpm: u32) -> Vec<(i32, String)> {
        let mut said = Vec::new();
        let mut at = (t.now - 1000.0).round() as i32;
        while at <= to {
            t.now = 1000.0 + f64::from(at);
            let Input::Live(Live::Run(run)) = run_event(f64::from(at), bpm) else {
                unreachable!()
            };
            let p = t.settings.p;
            let mut out = t.go(Input::Live(Live::Run(LiveRun { p, ..run })));
            out.coach.extend(t.go(Input::Frame).coach);
            if let Some(words) = prompts(&out.coach, &t.settings) {
                said.push((at, words));
            }
            at += 1;
        }
        said
    }

    #[test]
    fn intervals_are_said_and_the_heart_rate_coached() {
        let mut t = intervals("i2x240x60");
        let own = |s: &[(i32, &str)]| -> Vec<(i32, String)> {
            s.iter().map(|&(at, w)| (at, w.to_string())).collect()
        };
        // Nothing of a low heart rate until two minutes in, as it takes
        // that long to climb; then every half a minute while it's low.
        assert_eq!(
            coached(&mut t, 170, 150),
            own(&[
                (
                    0,
                    "Interval 1 of 2. Hard, 4 minutes. Heart rate 180 to 190."
                ),
                (120, "Go faster."),
                (150, "Go faster."),
            ])
        );
        assert_eq!(t.snap().coach, Some(Coach::Faster));
        // In the range, it's left alone.
        assert_eq!(coached(&mut t, 200, 185), own(&[]));
        assert_eq!(t.snap().coach, None);
        // Over it, to ease off: but not in the last seconds of it.
        assert_eq!(coached(&mut t, 222, 196), own(&[(205, "Ease off.")]));
        assert_eq!(t.snap().coach, Some(Coach::Ease));
        // The recovery, with the highest the hard part got to. Nothing is
        // wrong with a heart rate there.
        assert_eq!(
            coached(&mut t, 299, 196),
            own(&[(240, "Recover, 1 minute. Heart rate got to 196.")])
        );
        assert_eq!(
            coached(&mut t, 400, 130),
            own(&[(
                300,
                "Interval 2 of 2. Hard, 4 minutes. Heart rate 180 to 190."
            )])
        );
        // The last one planned, and then another by itself, to run until
        // it's paused.
        assert_eq!(
            coached(&mut t, 600, 185),
            own(&[
                (
                    540,
                    "That was the last one. Heart rate got to 185. Press pause to finish, or \
                     recover, 1 minute, for an extra one."
                ),
                (
                    600,
                    "Extra interval 3. Hard, 4 minutes. Heart rate 180 to 190."
                ),
            ])
        );
        let s = t.snap();
        assert_eq!((s.level, s.shuttle, s.dist, s.dur), (3, 0, 0, 240.0));
    }

    #[test]
    fn intervals_say_nothing_with_spoken_prompts_off_and_no_targets_without_a_maximum() {
        let mut t = intervals("i2x240x60");
        t.settings.say.coach = false;
        assert_eq!(coached(&mut t, 245, 150), Vec::new());
        // (What to do still shows.)
        assert_eq!(coached(&mut t, 421, 150), Vec::new());
        assert_eq!(t.snap().coach, Some(Coach::Faster));

        let mut t = intervals("i2x240x60");
        crate::heart::save(&t.store, crate::heart::Heart::default()).unwrap();
        assert_eq!(
            coached(&mut t, 200, 150),
            [(0, "Interval 1 of 2. Hard, 4 minutes.".to_string())]
        );
    }

    /// After a pause the heart rate has as long to climb again as it had to
    /// come down, two minutes at the most, before it's Go faster.
    #[test]
    fn a_pause_in_a_hard_part_gives_the_heart_rate_time_to_climb_again() {
        let t = intervals("i2x480x60");
        let iv = t.settings.p.intervals().unwrap();
        let mut pulse = Pulse::default();
        let at = |pulse: &mut Pulse, s: i32| {
            pulse.heard(140, f64::from(s), 0);
            pulse.coach(iv, f64::from(s), &t.store)
        };
        // (From, to, s: when it's first told to go faster.)
        let first = |pulse: &mut Pulse, from, to| (from..to).find(|&s| at(pulse, s).is_some());
        assert_eq!(first(&mut pulse, 0, 130), Some(120));
        pulse.rested(130.0, 45.0);
        assert_eq!(first(&mut pulse, 130, 200), Some(175));
        pulse.rested(200.0, 1800.0);
        assert_eq!(first(&mut pulse, 200, 400), Some(320));
    }

    /// Paused and finished early: in the warm-up, a hard part or a recovery.
    #[test]
    fn intervals_finished_early_count_the_hard_parts_run_to_their_end() {
        for (at, text, secs) in [
            (40.0, "0 intervals", 40),
            (75.0, "0 intervals", 75),
            (100.0, "1 interval", 100),
            (135.0, "1 interval", 135),
        ] {
            let mut t = T::new(false);
            t.settings.p = Prog::parse_text("i4x30x30x60").unwrap();
            t.go(Input::Start);
            let start = 1000.0 + f64::from(t.settings.cd);
            t.frames(start + at, 0.5);
            t.go(Input::Pause);
            // (Long enough for what was left of it and more.)
            t.frames(t.now + 90.0, 0.5);
            t.go(Input::Stop { cancel: false });
            assert_eq!(t.snap().result.unwrap().score_text(), text, "{at}");
            let e = &t.store.results()[0].entry;
            assert_eq!(e.dur, secs, "{at}");
            let done = text.split(' ').next().unwrap();
            assert_eq!(e.levels_done().to_string(), done, "{at}");
        }
    }

    #[test]
    fn intervals_on_the_phone_alone_go_on_until_stopped_and_have_no_score() {
        let mut t = T::new(false);
        t.settings.p = Prog::parse_text("i2x30x30").unwrap();
        // (Auto stop and the treadmill are a beep test's.)
        t.settings.tm = link::TM_ON | link::DEFAULT_TM;
        t.go(Input::Start);
        let cd = f64::from(t.settings.cd);
        t.frames(1000.0 + cd + 135.0, 0.5);
        let s = t.snap();
        assert_eq!((s.level, s.shuttle, s.tm), (3, 0, 0));
        assert!(s.active());
        t.go(Input::Pause);
        t.frames(t.now + 20.0, 0.5);
        t.go(Input::Stop { cancel: false });
        let done = t.snap().result.unwrap();
        assert_eq!((done.score_text().as_str(), done.dist), ("2 intervals", 0));
        let results = t.store.results();
        let e = &results[0].entry;
        assert_eq!((e.l, e.s, e.d, e.dur), (3, 0, 0, 135));
        assert_eq!(e.kind(), crate::store::INTERVALS);
        assert!(t.store.bests().is_empty());
        let log = t.store.log(&e.f).unwrap();
        let rows = crate::beeplog::level_rows(&log, 0.0);
        let rows: Vec<_> = rows
            .iter()
            .map(|r| (r.level, r.recovery, r.start_s, r.end_s))
            .collect();
        assert_eq!(
            rows,
            [
                (1, Some(false), 0.0, 30.0),
                (1, Some(true), 30.0, 60.0),
                (2, Some(false), 60.0, 90.0),
                (2, Some(true), 90.0, 120.0),
                (3, Some(false), 120.0, 135.0),
            ]
        );
    }

    /// Technical settings' Countdown: the phone's ticks, the watch's start and the
    /// ring all go by it; a watch app without it takes 10 s at most, and a
    /// test started on the watch has the watch's.
    #[test]
    fn the_countdown_is_the_settings() {
        // (the watch's `cd`, the setting, what it comes to; no watch)
        for (watch, live, set, want) in [
            (Some(3), true, 1, 1),
            (Some(3), true, 25, 25),
            (None, true, 25, 10),
            (None, true, 7, 7),
            (None, false, 60, 60),
        ] {
            let mut t = T::new(live);
            t.watch.cd = watch;
            t.settings.cd = set;
            assert_eq!(t.snap().countdown, f64::from(set), "ready");
            let out = t.go(Input::Start);
            if live {
                let line = link::start_line(20, Prog::STANDARD, false, want);
                assert_eq!(out.lines[0], line);
            }
            let s = t.snap();
            assert_eq!(
                (s.t, s.countdown, s.dur),
                (-f64::from(want), f64::from(want), f64::from(want))
            );
            let mut cues = out.cues;
            let end = t.now + f64::from(want) + 0.05;
            cues.extend(t.frames(end, 0.05).into_iter().map(|(_, c)| c));
            assert_eq!(cues.len(), want as usize + 1, "{cues:?}");
            assert_eq!(cues.pop(), Some(Cue::Level));
            assert!(cues.iter().all(|c| *c == Cue::Tick), "{cues:?}");
        }
        let mut t = T::new(true);
        t.watch.cd = Some(20);
        t.go(run_event(-12.0, 0));
        let s = t.snap();
        assert_eq!((s.t, s.countdown), (-12.0, 20.0));
    }

    #[test]
    fn starting_from_the_phone_adopts_the_watchs_timeline() {
        let mut t = T::new(true);
        let out = t.go(Input::Start);
        assert_eq!(out.lines, [link::start_line(20, Prog::STANDARD, false, 3)]);
        // The countdown's first second, at once.
        assert_eq!(out.cues, [Cue::Tick]);
        let s = t.snap();
        assert_eq!(
            (s.phase, s.watch, s.t),
            (Phase::Countdown, WatchLine::Joining, -3.0)
        );
        assert!(s.active() && s.from_phone && !s.anchored);
        // The watch's live 0.4 s later: its test started 2.9 s from its
        // sending (the message took 0.3 s): the start moves 0.3 s later.
        // The page's clock doesn't jump back there: it runs at half speed
        // until it's caught up, 0.6 s on.
        t.now += 0.4;
        t.go(run_event(-2.9, 0));
        let s = t.snap();
        assert!(s.anchored);
        assert_eq!(s.watch, WatchLine::InStep);
        assert!((s.t - -2.6).abs() < 1e-9, "{}", s.t);
        t.now += 0.3;
        assert!((t.snap().t - -2.45).abs() < 1e-9, "{}", t.snap().t);
        t.now += 0.3;
        assert!((t.snap().t - -2.3).abs() < 1e-9, "{}", t.snap().t);
        // Later messages that took longer don't move it; one that took
        // less does (the clock catching up at one and a half times).
        t.now += 0.4;
        t.go(run_event(-2.5, 0));
        assert!((t.snap().t - -1.9).abs() < 1e-9);
        t.now += 1.0;
        t.go(run_event(-0.85, 0));
        assert!((t.snap().t - -0.9).abs() < 1e-9);
        t.now += 0.1;
        assert!((t.snap().t - -0.75).abs() < 1e-9);
        t.now += 0.1;
        assert!((t.snap().t - -0.65).abs() < 1e-9);
        // Long after the join wait: still in step, not alone.
        t.frames(1005.0, 0.25);
        assert_eq!(t.snap().watch, WatchLine::InStep);
        assert_eq!(t.snap().phase, Phase::Running);
    }

    /// The countdown's ring drains its whole circle in 3 s: the watch's
    /// answer and its `live` every second, each taking its own time to
    /// come, never make it jump, either way.
    #[test]
    fn the_countdown_never_jumps() {
        let mut t = T::new(true);
        t.go(Input::Start);
        // The start line takes 0.35 s to reach the watch; its `live` every
        // second (on its clock), each taking from 0.05 s to 0.8 s.
        let watch_origin = 1000.35 + 3.0;
        let delays = [0.8, 0.3, 0.05, 0.6, 0.1, 0.4];
        let mut sent = (0..delays.len()).map(|k| (1000.45 + k as f64, delays[k]));
        let mut next = sent.next();
        let step = 1.0 / 60.0;
        let mut last = t.snap().t;
        while t.now < 1006.0 {
            t.now += step;
            while let Some((at, delay)) = next
                && at + delay <= t.now
            {
                t.go(run_event(at - watch_origin, 0));
                next = sent.next();
            }
            t.go(Input::Frame);
            let now = t.snap().t;
            let moved = now - last;
            assert!(
                moved >= step * (1.0 - SLEW) - 1e-9 && moved <= step * (1.0 + SLEW) + 1e-9,
                "at {:.3}: {last:.3} to {now:.3}",
                t.now
            );
            last = now;
        }
        // In step with the quickest message by then (0.05 s late, heard
        // at the next frame).
        let late = t.now - t.snap().t - watch_origin;
        assert!((0.05..=0.05 + step).contains(&late), "{late}");
    }

    /// A move too big to catch up with is made at once.
    #[test]
    fn a_big_move_is_made_at_once() {
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.5;
        t.go(run_event(-0.5, 0));
        // 2 s later than the phone's own start: at once.
        assert!((t.snap().t - -0.5).abs() < 1e-9);
    }

    /// A `live` for the watch's test that answers `beeptest-shift` `n`:
    /// it moved its start by `moved`.
    fn shifted_event(t: f64, n: u32, moved: f64) -> Input {
        Input::Live(Live::Run(LiveRun {
            mt: false,
            mw: false,
            f: F.into(),
            m: 20,
            p: Prog::STANDARD,
            gps: false,
            t,
            bpm: 0,
            gs: None,
            sh: Some((n, moved)),
            ps: None,
            miss: None,
            late: None,
            tm: 0,
        }))
    }

    /// The phone with a watch that moves its start when asked (0.0.14).
    fn shifting() -> T {
        let mut t = T::new(true);
        t.watch.shift = true;
        t
    }

    /// With a watch that takes `beeptest-shift`, a test started on the
    /// phone keeps the phone's time: the watch's `live` never moves it,
    /// and the watch is asked to move its start to the phone's.
    #[test]
    fn a_test_started_on_the_phone_keeps_its_time_and_moves_the_watchs() {
        let mut t = shifting();
        let out = t.go(Input::Start);
        assert_eq!(out.lines, [link::start_line(20, Prog::STANDARD, false, 3)]);
        // The watch got the start 0.10 s on (its own start 3 s from
        // then), and its live takes 0.05 s: its start is somewhere in the
        // 0.155 s after the phone's (its `t` is rounded), so 0.08 s
        // sooner puts it nearest.
        t.now += 0.15;
        let out = t.go(run_event(-3.0, 0));
        assert_eq!(out.lines, [link::shift_line(-0.08, 1)]);
        let s = t.snap();
        assert!(s.anchored && s.from_phone);
        assert_eq!(s.watch, WatchLine::InStep);
        assert!((s.t - -2.85).abs() < 1e-9, "the phone's own: {}", s.t);
        // The watch moved it (0.10 s after that was sent: 2.77 s to its
        // start then), and that's near enough: nothing more is asked.
        t.now += 0.15;
        assert!(t.go(shifted_event(-2.77, 1, -0.08)).lines.is_empty());
        assert!((t.snap().t - -2.7).abs() < 1e-9);
        // Its live every second, late by whatever: the phone's time still.
        for (at, late) in [(-2.0, 0.3), (-1.0, 0.02), (0.0, 0.2), (1.0, 0.01)] {
            t.now = 1003.02 + at + late;
            assert!(t.go(run_event(at, 70)).lines.is_empty());
            let s = t.snap();
            assert!((s.t - (t.now - 1003.0)).abs() < 1e-9, "{}", s.t);
            assert_eq!((s.watch, s.bpm), (WatchLine::InStep, Some(70)));
        }
        assert_eq!(t.snap().phase, Phase::Running);
    }

    /// The watch, for the lining up: the phone's lines take `to` s to
    /// reach it and its events `from` s to come back (each in turn, round
    /// and round). It starts and moves its start as `sync.js` does, and
    /// says `live` every second.
    struct Watch {
        to: Vec<f64>,
        from: Vec<f64>,
        sent: usize,
        said: usize,
        origin: Option<f64>,
        tick: f64,
        inbox: Vec<(f64, String)>,
        outbox: Vec<(f64, Input)>,
    }

    impl Watch {
        fn new(to: &[f64], from: &[f64]) -> Watch {
            Watch {
                to: to.to_vec(),
                from: from.to_vec(),
                sent: 0,
                said: 0,
                origin: None,
                tick: f64::INFINITY,
                inbox: Vec::new(),
                outbox: Vec::new(),
            }
        }

        /// The phone sent `line` at `now`.
        fn hear(&mut self, now: f64, line: &str) {
            let delay = self.to[self.sent % self.to.len()];
            self.sent += 1;
            self.inbox.push((now + delay, line.to_string()));
        }

        fn say(&mut self, at: f64, sh: Option<(u32, f64)>) {
            let Some(origin) = self.origin else {
                return;
            };
            let t = ((at - origin) * 100.0).round() / 100.0;
            let delay = self.from[self.said % self.from.len()];
            self.said += 1;
            let event = match sh {
                Some((n, moved)) => shifted_event(t, n, moved),
                None => run_event(t, 0),
            };
            self.outbox.push((at + delay, event));
        }

        /// What the watch does up to `now`; its events that have reached
        /// the phone by then, in the order it sent them.
        fn run(&mut self, now: f64) -> Vec<Input> {
            loop {
                let line = self
                    .inbox
                    .iter()
                    .position(|(at, _)| *at <= now && *at <= self.tick);
                if let Some(i) = line {
                    let (at, line) = self.inbox.remove(i);
                    let json = line.trim().trim_start_matches("\u{10}GB(");
                    let v: serde_json::Value =
                        serde_json::from_str(json.trim_end_matches(')')).unwrap();
                    match v["t"].as_str().unwrap() {
                        "beeptest-start" => {
                            self.origin = Some(at + v["cd"].as_f64().unwrap());
                            self.say(at, None);
                        }
                        "beeptest-shift" => {
                            let (d, n) = (v["d"].as_f64().unwrap(), v["n"].as_u64().unwrap());
                            let t = at - self.origin.unwrap();
                            let moved = if t < 0.0 && t - d < -0.05 { d } else { 0.0 };
                            self.origin = Some(self.origin.unwrap() + moved);
                            self.say(at, Some((n as u32, moved)));
                        }
                        _ => continue,
                    }
                    self.tick = at + 1.0;
                } else if self.tick <= now {
                    let at = self.tick;
                    self.say(at, None);
                    self.tick = at + 1.0;
                } else {
                    break;
                }
            }
            let mut heard = Vec::new();
            while let Some((at, _)) = self.outbox.first()
                && *at <= now
            {
                heard.push(self.outbox.remove(0).1);
            }
            heard
        }
    }

    /// The phone and that watch, a frame every 60th of a second for 6 s
    /// from Start: where the watch's start ended up, and how many moves
    /// were asked for. The phone's time is its own all through.
    fn lined_up(to: &[f64], from: &[f64]) -> (f64, usize) {
        let mut t = shifting();
        let mut watch = Watch::new(to, from);
        let mut moves = 0;
        let mut lines = t.go(Input::Start).lines;
        while t.now < 1006.0 {
            for line in lines.drain(..) {
                moves += usize::from(line.contains("beeptest-shift"));
                watch.hear(t.now, &line);
            }
            t.now += 1.0 / 60.0;
            for event in watch.run(t.now) {
                lines.extend(t.go(event).lines);
            }
            lines.extend(t.go(Input::Frame).lines);
            let s = t.snap();
            assert!((s.t - (t.now - 1003.0)).abs() < 1e-9, "{}", s.t);
            assert_ne!(s.watch, WatchLine::Alone);
        }
        (watch.origin.unwrap() - 1003.0, moves)
    }

    #[test]
    fn the_watch_ends_up_within_half_the_links_difference() {
        // The same delay both ways: one move, and the two start together
        // (to the hundredth of a second a move has, and the frame the
        // phone hears the watch in).
        let (off, moves) = lined_up(&[0.1], &[0.1]);
        assert!(off.abs() <= 0.02 && moves == 1, "{off} {moves}");
        let (off, moves) = lined_up(&[0.4], &[0.4]);
        assert!(off.abs() <= 0.02 && moves == 1, "{off} {moves}");
        // Slower one way than the other: off by half the difference, as
        // the phone can't tell which way is the slow one.
        let (off, moves) = lined_up(&[0.3], &[0.05]);
        assert!((off - 0.125).abs() <= 0.02 && moves == 1, "{off} {moves}");
        let (off, moves) = lined_up(&[0.05], &[0.3]);
        assert!((off + 0.125).abs() <= 0.02 && moves == 1, "{off} {moves}");
        // Delays that vary: each answer narrows it, and another move
        // follows when that shows the first was off.
        let (off, moves) = lined_up(&[0.35, 0.05, 0.1], &[0.05, 0.3, 0.02]);
        assert!(
            off.abs() <= 0.06 && (1..=3).contains(&moves),
            "{off} {moves}"
        );
        let (off, moves) = lined_up(&[0.05, 0.3, 0.2], &[0.4, 0.05, 0.05]);
        assert!(
            off.abs() <= 0.06 && (1..=3).contains(&moves),
            "{off} {moves}"
        );
        // Hardly any delay: nothing to move.
        let (off, moves) = lined_up(&[0.02], &[0.02]);
        assert!(off.abs() <= 0.03 && moves == 0, "{off} {moves}");
    }

    /// A move the watch doesn't answer in 2 s: the phone can't know when
    /// the watch starts, so it follows the watch's time after all.
    #[test]
    fn with_no_answer_to_a_move_the_phone_follows_the_watch() {
        let mut t = shifting();
        t.go(Input::Start);
        t.now += 0.4;
        assert_eq!(t.go(run_event(-3.0, 0)).lines, [link::shift_line(-0.2, 1)]);
        // Its live go on as they were (it never got the move).
        t.now = 1001.5;
        assert!(t.go(run_event(-1.9, 0)).lines.is_empty());
        assert!((t.snap().t - -1.5).abs() < 1e-9, "the phone's still");
        t.frames(1002.5, 0.1);
        t.now = 1002.5;
        assert!(t.go(run_event(-0.9, 0)).lines.is_empty());
        // The watch's start is 0.4 s after the phone's: the clock makes
        // for it at half speed, and is there 0.8 s on.
        assert!((t.snap().t - -0.5).abs() < 1e-9, "{}", t.snap().t);
        t.now += 0.8;
        assert!((t.snap().t - -0.1).abs() < 1e-9, "{}", t.snap().t);
        // And from then a quicker live moves it, as with an older watch.
        t.now = 1004.3;
        t.go(run_event(1.0, 0));
        t.now += 0.2;
        assert!((t.snap().t - 1.2).abs() < 1e-9, "{}", t.snap().t);
    }

    /// A link too slow to line the watch up over (its answer to Start
    /// took most of the countdown): the phone follows the watch at once.
    #[test]
    fn over_a_slow_link_the_phone_follows_the_watch() {
        let mut t = shifting();
        t.go(Input::Start);
        t.now += 2.7;
        assert!(t.go(run_event(-2.0, 0)).lines.is_empty());
        // (More than `SLEW_MAX_S` off: at once.)
        assert!((t.snap().t - -2.0).abs() < 1e-9, "{}", t.snap().t);
        assert_eq!(t.snap().watch, WatchLine::InStep);
    }

    /// The watch says it moved nothing (its test had started): where its
    /// start is, is as it was, and with that too far off to leave, the
    /// phone follows it.
    #[test]
    fn a_move_the_watch_refuses_leaves_it_where_it_was() {
        let mut t = shifting();
        t.go(Input::Start);
        t.now += 1.2;
        assert_eq!(t.go(run_event(-3.0, 0)).lines, [link::shift_line(-0.6, 1)]);
        t.now += 1.4;
        // Too late for another (0.4 s to the phone's start), and the
        // watch's start is some 0.6 s off: the phone follows it, its
        // clock at half speed until it's there.
        assert!(t.go(shifted_event(-1.8, 1, 0.0)).lines.is_empty());
        assert!((t.snap().t - -0.4).abs() < 1e-9, "{}", t.snap().t);
        t.now += 1.0;
        assert!((t.snap().t - 0.1).abs() < 1e-9, "{}", t.snap().t);
    }

    /// An answer to a move the phone never asked for (another phone's,
    /// say): the phone can't say where the watch's start is, and follows.
    #[test]
    fn a_move_not_asked_for_ends_the_lining_up() {
        let mut t = shifting();
        t.go(Input::Start);
        t.now += 0.04;
        assert!(t.go(run_event(-3.0, 0)).lines.is_empty(), "near enough");
        t.now += 0.5;
        assert!(t.go(shifted_event(-2.0, 7, 0.4)).lines.is_empty());
        // Its start is 0.54 s sooner than the phone's: the clock catches
        // up at one and a half times.
        t.now += 0.2;
        assert!((t.snap().t - -2.16).abs() < 1e-9, "{}", t.snap().t);
    }

    #[test]
    fn with_no_answer_it_goes_alone_and_isnt_taken_over() {
        let mut t = T::new(true);
        t.go(Input::Start);
        t.frames(1002.9, 0.1);
        assert_eq!(t.snap().watch, WatchLine::Joining);
        t.frames(1003.1, 0.1);
        let s = t.snap();
        assert_eq!(s.phase, Phase::Running);
        // Heard nothing at all: not connected.
        assert_eq!(s.watch, WatchLine::NotConnected);
        // A test that appears on the watch later doesn't take it over.
        t.now += 1.0;
        t.go(run_event(5.0, 120));
        let s = t.snap();
        assert!(!s.anchored && s.bpm.is_none());
        assert!((s.t - 1.1).abs() < 1e-6, "{}", s.t);
        assert_eq!(s.watch, WatchLine::Alone);
    }

    #[test]
    fn a_watch_without_live_gets_nothing_and_the_phone_runs_alone() {
        let mut t = T::new(false);
        assert_eq!(t.snap().watch, WatchLine::NeedsUpdate);
        assert!(t.go(Input::Page(true)).lines.is_empty());
        let out = t.go(Input::Start);
        assert!(out.lines.is_empty());
        assert_eq!(t.snap().watch, WatchLine::NeedsUpdate);
        t.now += 5.0;
        assert!(t.go(Input::Stop { cancel: false }).lines.is_empty());
        // A watch never heard from: not connected.
        let mut t = T::new(false);
        t.watch = WatchState::default();
        assert_eq!(t.snap().watch, WatchLine::NotConnected);
    }

    #[test]
    fn the_cues_come_each_once_and_late_ones_are_dropped() {
        let mut t = T::new(false);
        let mut cues: Vec<(f64, Cue)> = t
            .go(Input::Start)
            .cues
            .iter()
            .map(|&c| (1000.0, c))
            .collect();
        cues.extend(t.frames(1030.0, 1.0 / 60.0));
        let kinds: Vec<Cue> = cues.iter().map(|c| c.1).collect();
        // Three seconds of countdown, the start (a level), then shuttles
        // every 9 s on 20 m.
        assert_eq!(
            kinds,
            [
                Cue::Tick,
                Cue::Tick,
                Cue::Tick,
                Cue::Level,
                Cue::Shuttle,
                Cue::Shuttle,
                Cue::Shuttle
            ]
        );
        for (&(at, _), want) in cues
            .iter()
            .zip([1000.0, 1001.0, 1002.0, 1003.0, 1012.0, 1021.0, 1030.0])
        {
            assert!(at >= want - 1e-9 && at - want < 0.02, "{at} for {want}");
        }
        // The app in the background for a while: what was missed isn't
        // played; the next one is, once.
        t.now += 40.0;
        assert!(t.go(Input::Frame).cues.is_empty());
        let cues = t.frames(1100.0, 1.0 / 60.0);
        // 71, 79, 87 and 95 s.
        assert_eq!(cues.len(), 4, "{cues:?}");
        // A level's start: two beeps' cue. (Level 2 at 63 s.)
        let mut t = T::new(false);
        t.go(Input::Start);
        let cues = t.frames(1003.0 + 63.2, 0.1);
        assert_eq!(cues.last().unwrap().1, Cue::Level);
        assert!(cues.iter().filter(|c| c.1 == Cue::Level).count() == 2);
    }

    #[test]
    fn a_test_run_alone_is_kept_as_a_result() {
        let mut t = T::new(false);
        t.settings.m = 18;
        t.settings.p = Prog::custom(8.5, 0.25).unwrap();
        t.go(Input::Start);
        t.frames(1003.0 + 100.4, 0.5);
        let out = t.go(Input::Stop { cancel: false });
        assert!(out.changed);
        assert_eq!(out.cues, [Cue::End]);
        let s = t.snap();
        assert_eq!(s.phase, Phase::Done);
        let done = s.result.unwrap();
        assert!(done.on_phone && !done.completed);
        let f = done.f.clone().unwrap();
        assert!(link::is_phone_log_name(&f), "{f}");
        let r = t.store.result(&f).unwrap();
        assert!(r.entry.on_phone());
        assert_eq!(
            (
                r.entry.m,
                r.entry.p,
                r.entry.l,
                r.entry.s,
                r.entry.d,
                r.entry.max
            ),
            (
                18,
                t.settings.p,
                done.score.level,
                done.score.shuttle,
                done.dist,
                0
            )
        );
        assert_eq!(r.entry.dur, 100);
        // Its log reads as the watch's do.
        let log = t.store.log(&f).unwrap();
        assert_eq!((log.course, log.progression), (18.0, t.settings.p));
        assert_eq!(log.samples.first().unwrap().t, 0.0);
        assert!(log.samples.len() >= 101);
        assert!(log.samples.iter().all(|s| s.bpm == 0.0));
        let end = log.end.unwrap();
        assert_eq!(
            (end.level, end.shuttle, end.dist),
            (
                f64::from(done.score.level),
                f64::from(done.score.shuttle),
                f64::from(done.dist)
            )
        );
        assert!(crate::beeplog::to_tcx(&log, 0.0).is_ok());
        // New test: ready again.
        t.go(Input::New);
        assert_eq!(t.snap().phase, Phase::Ready);
        // Cancelled, or stopped in the countdown: nothing kept.
        let mut t = T::new(false);
        t.go(Input::Start);
        t.now += 1.0;
        let out = t.go(Input::Stop { cancel: false });
        assert!(!out.changed && out.cues.is_empty());
        assert_eq!(t.snap().phase, Phase::Ready);
        t.go(Input::Start);
        t.now += 30.0;
        t.go(Input::Stop { cancel: true });
        assert_eq!(t.snap().phase, Phase::Ready);
        assert!(t.store.results().is_empty());
    }

    /// Frames every 0.1 s until `until`, each after the readings of a
    /// runner (`crate::turns::pretend`'s `how`) since the last: the cues
    /// played.
    fn frames_carried(t: &mut T, how: &str, until: f64) -> Vec<(f64, Cue)> {
        let mut cues = Vec::new();
        while t.now < until && t.run.active() {
            let from = t.now;
            t.now = (t.now + 0.1).min(until);
            if t.run.wants_motion() {
                let snap = t.snap();
                let mut readings = Vec::new();
                let mut at = from + 0.02;
                while at <= t.now + 1e-9 {
                    readings.extend(crate::turns::pretend(
                        how,
                        snap.m,
                        snap.p,
                        snap.t - (t.now - at),
                        at,
                    ));
                    at += 0.02;
                }
                for c in t.go(Input::Motion(readings)).cues {
                    cues.push((t.now, c));
                }
            }
            for c in t.go(Input::Frame).cues {
                cues.push((t.now, c));
            }
        }
        cues
    }

    /// Auto stop on the phone alone: its sensors only while it runs a test
    /// alone with Auto stop on; a runner late for a beep gets the late
    /// cue, and one late for two in a row is stopped, scored to the last
    /// beep made, kept with how many late; one turning in time, or a phone
    /// left still (which the page says), is never stopped.
    #[test]
    fn the_phone_alone_stops_a_test_turned_late_for_twice() {
        let mut t = T::new(false);
        assert!(!t.run.wants_motion());
        t.go(Input::Start);
        assert!(t.run.wants_motion());
        let cues = frames_carried(&mut t, "stop", 1003.0 + 120.0);
        let late: Vec<f64> = cues
            .iter()
            .filter(|c| c.1 == Cue::Late)
            .map(|c| c.0 - 1003.0)
            .collect();
        // Beep 6 (54 s: shuttles of 9 s at 8 km/h on 20 m) missed: one late
        // cue, about 2 s after it; beep 7 (the level's, 63 s) stops it.
        assert_eq!(late.len(), 1, "{cues:?}");
        assert!((55.0..57.0).contains(&late[0]), "{late:?} {cues:?}");
        assert_eq!(cues.last().unwrap().1, Cue::End);
        let s = t.snap();
        assert_eq!(s.phase, Phase::Done);
        assert!(!t.run.wants_motion());
        let done = s.result.unwrap();
        assert_eq!(
            (done.score.text(), done.dist, done.late),
            ("1.5".to_string(), 100, Some(2))
        );
        // (Its time is to when it stopped.)
        assert!((64.0..66.0).contains(&done.dur), "{}", done.dur);
        let r = t.store.result(done.f.as_deref().unwrap()).unwrap();
        assert_eq!((r.entry.l, r.entry.s, r.entry.late), (1, 5, Some(2)));

        // In time: no late cue, no stop, and the page shows it turning in time.
        let mut t = T::new(false);
        t.go(Input::Start);
        let cues = frames_carried(&mut t, "", 1003.0 + 120.0);
        assert!(
            cues.iter().all(|c| c.1 != Cue::Late && c.1 != Cue::End),
            "{cues:?}"
        );
        let s = t.snap();
        assert_eq!(
            (s.phase, s.late, s.off_you),
            (
                Phase::Running,
                Some(Late {
                    x: 0,
                    of: 2,
                    mt: false,
                    mw: false
                }),
                false
            )
        );

        // Still: never stopped, and it says the phone isn't on the runner.
        let mut t = T::new(false);
        t.go(Input::Start);
        let cues = frames_carried(&mut t, "still", 1003.0 + 120.0);
        assert!(
            cues.iter().all(|c| c.1 != Cue::Late && c.1 != Cue::End),
            "{cues:?}"
        );
        let s = t.snap();
        assert_eq!((s.phase, s.late, s.off_you), (Phase::Running, None, true));

        // Auto stop off: no sensors.
        let mut t = T::new(false);
        t.settings.miss = 0;
        t.go(Input::Start);
        assert!(!t.run.wants_motion());
        // With the watch: its detection, not the phone's.
        let mut t = T::new(true);
        t.go(Input::Start);
        assert!(!t.run.wants_motion());
    }

    /// Counting late beeps in the whole test on the phone alone: two late
    /// apart stop it, and it's kept with two late, not the one in a row.
    #[test]
    fn the_phone_alone_counting_in_the_whole_test_keeps_how_many() {
        let mut t = T::new(false);
        t.settings.mt = true;
        t.go(Input::Start);
        let cues = frames_carried(&mut t, "twice", 1003.0 + 150.0);
        let late = cues.iter().filter(|c| c.1 == Cue::Late).count();
        assert_eq!(late, 1, "the second stops it: {cues:?}");
        assert_eq!(cues.last().unwrap().1, Cue::End);
        let done = t.snap().result.unwrap();
        assert_eq!(done.late, Some(2));
        let r = t.store.result(done.f.as_deref().unwrap()).unwrap();
        assert_eq!(r.entry.late, Some(2));
    }

    /// Auto stop's counting on the phone alone: warnings only never stop
    /// it (a late cue each beep), and the page says so; and a watch's
    /// `live` with `mt` shows counted in the whole test.
    #[test]
    fn the_phone_alone_warns_only_and_shows_the_watchs_counting() {
        let mut t = T::new(false);
        t.settings.mw = true;
        t.go(Input::Start);
        let cues = frames_carried(&mut t, "stop", 1003.0 + 120.0);
        let late = cues.iter().filter(|c| c.1 == Cue::Late).count();
        assert!(late >= 5, "a warning each beep: {cues:?}");
        assert!(cues.iter().all(|c| c.1 != Cue::End), "never stopped");
        let s = t.snap();
        assert_eq!(s.phase, Phase::Running);
        let l = s.late.unwrap();
        assert!(l.mw && !l.mt && l.x as usize == late, "{l:?}");

        // A test on the watch, counting in the whole test.
        let mut t = T::new(true);
        let Input::Live(Live::Run(r)) = live_of(F, 30.0, 120) else {
            unreachable!()
        };
        t.go(Input::Live(Live::Run(LiveRun {
            miss: Some(2),
            late: Some(1),
            mt: true,
            ..r
        })));
        assert_eq!(
            t.snap().late,
            Some(Late {
                x: 1,
                of: 2,
                mt: true,
                mw: false
            })
        );
    }

    /// Treadmill mode: no turns, so no turn detection (the phone's
    /// sensors stay off whatever Auto stop says); the page shows it, each
    /// new level says its incline with its speed, and the result is kept
    /// as run on a treadmill. A watch's test is one when its `live` says so.
    #[test]
    fn treadmill_mode_turns_auto_stop_off_and_says_the_incline() {
        let mut t = T::new(false);
        t.settings.tm = link::TM_ON | link::DEFAULT_TM;
        assert!(t.snap().treadmill(), "ready: the setting");
        t.go(Input::Start);
        assert!(!t.run.wants_motion(), "Auto stop is 2, but no turns");
        assert!(t.snap().treadmill());
        // Level 2 begins at 7 shuttles of 9 s, 63 s in (3 s of countdown).
        let mut said = Vec::new();
        while t.now < 1000.0 + 3.0 + 63.5 {
            t.now += 0.1;
            said.extend(t.go(Input::Frame).say);
        }
        assert_eq!(said.len(), 2, "{said:?}");
        // The first as the test starts, to set the treadmill to.
        assert_eq!(
            said[0].words(Say::default()).as_deref(),
            Some("Level 1. 8 kilometres an hour. Incline 2.7 percent.")
        );
        assert_eq!(said[1].incline.as_deref(), Some("3.4"));
        assert_eq!(
            said[1].words(Say::default()).as_deref(),
            Some("Level 2. 9 kilometres an hour. Incline 3.4 percent.")
        );
        t.now += 10.0;
        t.go(Input::Stop { cancel: false });
        let kept = t.store.results();
        assert_eq!(kept.len(), 1);
        assert_eq!(
            kept[0].entry.tm,
            link::TM_ON | link::DEFAULT_TM,
            "kept with its options"
        );
        // Off one: no incline said, and the sensors on as ever.
        let mut t = T::new(false);
        t.go(Input::Start);
        assert!(t.run.wants_motion());
        assert!(!t.snap().treadmill());
        // The watch's test, from a watch app with treadmill mode: its live
        // says.
        let mut t = T::new(true);
        t.watch.tm = Some(link::DEFAULT_TM);
        t.go(Input::Live(Live::Run(LiveRun {
            tm: 7,
            ..match live_of(F, 5.0, 120) {
                Input::Live(Live::Run(r)) => r,
                _ => unreachable!(),
            }
        })));
        assert!(t.snap().treadmill());
    }

    /// The UK police test on the phone alone (a 0.0.7 watch hasn't got it:
    /// it isn't asked, and the page says it needs updating): its table's
    /// levels, shuttles and speeds, every cue on the table's times, the end
    /// by itself after level 17, and the result kept as 17.14 on 15 m.
    #[test]
    fn the_police_test_runs_alone_by_its_table_to_its_end() {
        let mut t = T::new(true);
        t.settings.m = 15;
        t.settings.p = Prog::POLICE;
        // 0.0.7: the live link, not the police test.
        assert_eq!(t.snap().watch, WatchLine::NeedsUpdate);
        let ready = t.snap();
        assert_eq!(
            (ready.m, ready.p, ready.level, ready.shuttles, ready.dur),
            (15, Prog::POLICE, 1, 7, 6.826)
        );
        let out = t.go(Input::Start);
        assert!(
            out.lines.iter().all(|l| !l.contains("beeptest-start")),
            "{:?}",
            out.lines
        );
        // A watch with it would have been asked.
        let mut w = T::new(true);
        w.watch.presets = 4;
        w.settings = t.settings.clone();
        assert_eq!(
            w.snap().watch,
            WatchLine::NotConnected,
            "not heard yet: not too old"
        );
        assert_eq!(
            w.go(Input::Start).lines,
            [link::start_line(15, Prog::POLICE, false, 3)]
        );
        // Level 5, shuttle 5 of 9: 3 s past 5.4 (215.71 s).
        let start = 1003.0;
        let mut cues = t.frames(start + 218.71, 0.05);
        let s = t.snap();
        assert_eq!(
            (s.phase, s.level, s.shuttle, s.shuttles, s.total, s.dist),
            (Phase::Running, 5, 4, 9, 35, 525)
        );
        assert_eq!(tables::speed_text_for(s.speed, s.p), "9.9");
        assert!(
            (s.dur - 5.47).abs() < 1e-9 && (s.left - 2.47).abs() < 1e-6,
            "{}",
            s.left
        );
        // To the end, by itself: 813.19 s.
        cues.extend(t.frames(start + 820.0, 0.05));
        let s = t.snap();
        assert_eq!(s.phase, Phase::Done);
        let done = s.result.unwrap();
        assert!(done.on_phone && done.completed);
        assert_eq!((done.score.text(), done.dist), ("17.14".to_string(), 2670));
        // Every cue once, on the table's times: 17 levels, 178 shuttles.
        let count = |c: Cue| cues.iter().filter(|(_, x)| *x == c).count();
        assert_eq!(count(Cue::Level), 17);
        assert_eq!(count(Cue::Shuttle), 178 - 17);
        assert_eq!(count(Cue::End), 1);
        let levels: Vec<f64> = cues
            .iter()
            .filter(|(_, c)| *c == Cue::Level)
            .map(|(at, _)| at - start)
            .collect();
        for (l, at) in (1..).zip(&levels) {
            let want = tables::level_start(15, l, Prog::POLICE);
            assert!((at - want).abs() < 0.06, "level {l} at {at}, not {want}");
        }
        let (end_at, _) = cues.iter().find(|(_, c)| *c == Cue::End).unwrap();
        assert!((end_at - start - 813.193).abs() < 0.06, "{end_at}");
        // Kept, as a police test on 15 m, with a log the watch's format.
        let f = done.f.unwrap();
        let r = t.store.result(&f).unwrap();
        let e = &r.entry;
        assert_eq!(
            (e.m, e.p, e.l, e.s, e.d, e.dur),
            (15, Prog::POLICE, 17, 14, 2670, 813)
        );
        let log = t.store.log(&f).unwrap();
        assert_eq!((log.course, log.progression), (15.0, Prog::POLICE));
        let text = std::fs::read_to_string(t.store.log_path(&f)).unwrap();
        assert!(text.starts_with("start,") && text.lines().next().unwrap().ends_with(",15,3"));
        let levels_logged: std::collections::BTreeSet<u32> =
            log.samples.iter().map(|x| x.level as u32).collect();
        assert_eq!(levels_logged, (1..=17).collect());
        assert_eq!(e.total_shuttles(), 178);
    }

    /// A police test's live for the watch's test `f`, `t` s in.
    fn police_live(f: &str, t: f64) -> Input {
        Input::Live(Live::Run(LiveRun {
            mt: false,
            mw: false,
            f: f.into(),
            m: 15,
            p: Prog::POLICE,
            gps: false,
            t,
            bpm: 150,
            gs: None,
            sh: None,
            ps: None,
            miss: None,
            late: None,
            tm: 0,
        }))
    }

    /// When each standard is completed on the police test, s into it.
    fn standards() -> Vec<f64> {
        crate::police::labels()
            .iter()
            .map(|l| {
                tables::level_start(15, l.level, Prog::POLICE)
                    + f64::from(l.shuttle) * tables::shuttle_time(15, l.level, Prog::POLICE)
            })
            .collect()
    }

    /// The bell at each role's standard, run on the phone alone: once a
    /// standard (ten, for fourteen roles), at the end of its shuttle and
    /// not the shuttle before, after that instant's beep.
    #[test]
    fn the_police_test_rings_the_bell_at_each_standard_once() {
        let mut t = T::new(false);
        t.settings.m = 15;
        t.settings.p = Prog::POLICE;
        t.go(Input::Start);
        let start = 1003.0;
        // 5.4 is completed at 215.71 s: nothing up to just before it.
        let before = t.frames(start + 215.66, 0.05);
        assert!(before.iter().all(|c| c.1 != Cue::Role), "{before:?}");
        let mut cues = before;
        cues.extend(t.frames(start + 820.0, 0.05));
        let at: Vec<f64> = cues
            .iter()
            .filter(|c| c.1 == Cue::Role)
            .map(|c| c.0 - start)
            .collect();
        let want = standards();
        assert_eq!(want.len(), 10);
        assert!((want[0] - 215.71).abs() < 1e-9, "{}", want[0]);
        assert_eq!(at.len(), want.len(), "{at:?}");
        for (got, want) in at.iter().zip(&want) {
            assert!(got >= want && got - want < 0.06, "{got} for {want}");
        }
        // Each just after the shuttle's beep of the same instant (none is a
        // level's last shuttle).
        for (i, c) in cues.iter().enumerate().filter(|(_, c)| c.1 == Cue::Role) {
            assert_eq!(cues[i - 1], (c.0, Cue::Shuttle), "{c:?}");
        }
        // The shuttles' and levels' beeps are as they were.
        let count = |c: Cue| cues.iter().filter(|(_, x)| *x == c).count();
        assert_eq!((count(Cue::Level), count(Cue::Shuttle)), (17, 178 - 17));
    }

    /// The roles said with each bell, run on the phone alone: one
    /// [`Reached`] with each [`Cue::Role`], in the same frame, naming the
    /// roles of that standard in order; nothing else.
    #[test]
    fn each_bell_comes_with_the_roles_it_is_for() {
        let mut t = T::new(false);
        t.settings.m = 15;
        t.settings.p = Prog::POLICE;
        t.go(Input::Start);
        let mut reached = Vec::new();
        while t.now < 1003.0 + 820.0 {
            t.now += 0.05;
            let out = t.go(Input::Frame);
            let bells = out.cues.iter().filter(|c| **c == Cue::Role).count();
            assert_eq!(bells, out.reached.len(), "{out:?}");
            reached.extend(out.reached.into_iter().map(|r| r.roles));
        }
        let want: Vec<Vec<&str>> = vec![
            vec!["Officer", "Marine unit", "CBRN", "Method of entry"],
            vec!["Dog handler", "Mounted"],
            vec!["Cyclist"],
            vec!["PSU"],
            vec!["Air support"],
            vec!["Diver"],
            vec!["Marine tactical"],
            vec!["AFO"],
            vec!["ARV"],
            vec!["DI AFO"],
        ];
        assert_eq!(reached, want);
    }

    /// On a table whose levels are shorter than the standards' shuttles,
    /// the standards past a level's end fall on its last shuttle, the next
    /// level's start: one bell for them all, said before the new level.
    #[test]
    fn standards_past_a_levels_end_are_said_with_the_next_level() {
        let p =
            Prog::parse_text("t8x7;8.5x7;9x7;9.5x7;10x3;10.5x4;11x8;11.5x8;12x8;12.5x8").unwrap();
        let mut t = T::new(false);
        (t.settings.m, t.settings.p) = (20, p);
        t.go(Input::Start);
        let mut at_levels = Vec::new();
        let mut alone = Vec::new();
        while t.now < 1003.0 + tables::test_length(20, p) + 0.5 {
            t.now += 0.05;
            let out = t.go(Input::Frame);
            for r in out.reached.iter().map(|r| r.words()) {
                match out.say.first() {
                    Some(l) => at_levels.push((r, l.level)),
                    None => alone.push(r),
                }
            }
        }
        assert_eq!(
            at_levels,
            [
                (
                    "Officer, Marine unit, CBRN, Method of entry, Dog handler, Mounted and \
                     Cyclist level achieved."
                        .to_string(),
                    6
                ),
                ("Air support and Diver level achieved.".to_string(), 7),
            ]
        );
        assert_eq!(
            alone,
            [
                "PSU level achieved.",
                "Marine tactical level achieved.",
                "AFO level achieved.",
                "ARV level achieved.",
                "DI AFO level achieved."
            ]
        );
    }

    /// What's said at an instant: the roles with Say each target and new
    /// PB, then the level as Say at each new level has
    /// it, in one line.
    #[test]
    fn the_roles_reached_are_said_before_the_new_level() {
        let psu = Reached {
            roles: vec!["PSU".into()],
            pb: false,
        };
        let two = Reached {
            roles: vec!["Dog handler".into(), "Mounted".into()],
            pb: false,
        };
        assert_eq!(psu.words(), "PSU level achieved.");
        assert_eq!(two.words(), "Dog handler and Mounted level achieved.");
        let pb = |roles: Vec<String>| Reached { roles, pb: true };
        assert_eq!(pb(vec![]).words(), "Personal best passed.");
        assert_eq!(
            pb(vec!["PSU".into()]).words(),
            "PSU level achieved. Personal best passed."
        );
        let seven = NewLevel {
            level: 7,
            back: false,
            speed: "12.0".into(),
            bpm: None,
            incline: None,
        };
        let on = TestSettings {
            roles: true,
            ..TestSettings::default()
        };
        assert_eq!(
            super::words(
                std::slice::from_ref(&psu),
                std::slice::from_ref(&seven),
                &on
            )
            .as_deref(),
            Some("PSU level achieved. Level 7. 12 kilometres an hour.")
        );
        assert_eq!(
            super::words(std::slice::from_ref(&psu), &[], &on).as_deref(),
            Some("PSU level achieved.")
        );
        // Say each target reached off: the level alone.
        let quiet = TestSettings {
            say: Say {
                role: false,
                ..Say::default()
            },
            ..on.clone()
        };
        assert_eq!(
            super::words(
                std::slice::from_ref(&psu),
                std::slice::from_ref(&seven),
                &quiet
            )
            .as_deref(),
            Some("Level 7. 12 kilometres an hour.")
        );
        assert_eq!(super::words(std::slice::from_ref(&psu), &[], &quiet), None);
        // And the role alone with the new level's words all off.
        let roles_only = TestSettings {
            say: Say {
                level: false,
                speed: false,
                bpm: false,
                role: true,
                coach: false,
            },
            ..on
        };
        assert_eq!(
            super::words(&[two], &[seven], &roles_only).as_deref(),
            Some("Dog handler and Mounted level achieved.")
        );
        // (With the roles off the rings too: a personal best is said.)
        assert!(
            roles_only.speaks()
                && TestSettings {
                    roles: false,
                    ..roles_only.clone()
                }
                .speaks()
                && !TestSettings {
                    say: Say {
                        role: false,
                        ..roles_only.say
                    },
                    ..roles_only
                }
                .speaks()
        );
    }

    /// The runner's own targets ring the bell and are said as the police
    /// roles' are, with any test, beside the roles at a point they share;
    /// with no targets, no bell.
    #[test]
    fn the_runners_own_targets_ring_and_are_said() {
        let own = |l, s, n| crate::targets::Target::new(l, s, n).unwrap();
        let mut t = T::new(false);
        t.settings.roles = false;
        t.settings.targets = vec![own(2, 3, "Warm up"), own(5, 4, "Mine")];
        t.go(Input::Start);
        let mut reached = Vec::new();
        while t.now < 1003.0 + tables::level_start(20, 6, Prog::STANDARD) {
            t.now += 0.05;
            let out = t.go(Input::Frame);
            if out.cues.contains(&Cue::Role) {
                reached.extend(out.reached.iter().map(Reached::words));
            }
        }
        assert_eq!(reached, ["Warm up level achieved.", "Mine level achieved."]);
        // At 2.3, on the beat: its shuttle's.
        let at = tables::level_start(20, 2, Prog::STANDARD)
            + 3.0 * tables::shuttle_time(20, 2, Prog::STANDARD);
        let mut t = T::new(false);
        t.settings.targets = vec![own(2, 3, "Warm up")];
        t.settings.roles = false;
        t.go(Input::Start);
        t.frames(1003.0 + at - 0.5, 0.05);
        t.now = 1003.0 + at + 0.01;
        assert_eq!(t.go(Input::Frame).cues, [Cue::Shuttle, Cue::Role]);
        // With the police roles: one bell at 5.4, both said.
        let mut t = T::new(false);
        (t.settings.m, t.settings.p) = (15, Prog::POLICE);
        t.settings.targets = vec![own(5, 4, "Mine")];
        t.go(Input::Start);
        let mut words = Vec::new();
        while t.now < 1003.0 + 216.0 {
            t.now += 0.05;
            words.extend(t.go(Input::Frame).reached.iter().map(Reached::words));
        }
        assert_eq!(
            words,
            ["Officer, Marine unit, CBRN, Method of entry and Mine level achieved."]
        );
        // No targets: no bell, nothing said.
        let mut t = T::new(false);
        (t.settings.m, t.settings.p, t.settings.roles) = (15, Prog::POLICE, false);
        t.go(Input::Start);
        let cues = t.frames(1003.0 + 300.0, 0.05);
        assert!(!cues.iter().any(|c| c.1 == Cue::Role));
        // (The bell and the voice are for a personal best too.)
        let s = &t.settings;
        assert!(Cue::Role.plays(s) && s.says_reached());
        let off = TestSettings {
            bell: false,
            ..s.clone()
        };
        assert!(!Cue::Role.plays(&off));
    }

    /// Passing the personal best on the test's type (as its shuttle is
    /// completed, where the ring crosses the PB line) rings the bell and says so, roles on the rings or not,
    /// once; a best on another type, or none, doesn't.
    #[test]
    fn passing_the_personal_best_rings_and_is_said() {
        let p = Prog::STANDARD;
        // A first test run alone to 3.2, saved: the best.
        let mut t = T::new(false);
        t.settings.roles = false;
        t.go(Input::Start);
        let after = |l, s| {
            1003.0 + tables::level_start(20, l, p) + f64::from(s) * tables::shuttle_time(20, l, p)
        };
        let words = |t: &mut T, until: f64| {
            let mut out = Vec::new();
            while t.now < until {
                t.now += 0.05;
                let o = t.go(Input::Frame);
                let bells = o.cues.iter().filter(|c| **c == Cue::Role).count();
                assert_eq!(bells, o.reached.len(), "{o:?}");
                out.extend(o.reached.iter().map(|r| (r.words(), t.now)));
            }
            out
        };
        assert!(words(&mut t, after(3, 2) + 0.5).is_empty(), "no best yet");
        t.go(Input::Stop { cancel: false });
        assert_eq!(
            t.store.results()[0].score(),
            Score {
                level: 3,
                shuttle: 2
            }
        );
        assert_eq!(
            t.store.personal_best((20, p, 0)),
            Some(Point::from(Score {
                level: 3,
                shuttle: 2
            }))
        );
        // The next: the bell as 3.2 is completed, not before.
        let dir = t._dir;
        let store = Store::open(dir.path()).unwrap();
        let mut t = T::new(false);
        (t._dir, t.store) = (dir, store);
        t.settings.roles = false;
        t.go(Input::Start);
        let said = words(&mut t, after(5, 0));
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].0, PB_PASSED);
        assert!(
            said[0].1 >= after(3, 2) && said[0].1 < after(3, 2) + 0.06,
            "{said:?}"
        );
        // With a target at the same point: one bell, both said.
        let dir = t._dir;
        let store = Store::open(dir.path()).unwrap();
        let mut t = T::new(false);
        (t._dir, t.store) = (dir, store);
        t.settings.roles = false;
        t.settings.targets = vec![crate::targets::Target::new(3, 2, "Mine").unwrap()];
        t.go(Input::Start);
        let said = words(&mut t, after(4, 0));
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].0, "Mine level achieved. Personal best passed.");
        // On another course: no best of its own, no bell.
        let dir = t._dir;
        let store = Store::open(dir.path()).unwrap();
        let mut t = T::new(false);
        (t._dir, t.store) = (dir, store);
        (t.settings.m, t.settings.roles) = (15, false);
        t.go(Input::Start);
        let cues = t.frames(1003.0 + 300.0, 0.05);
        assert!(!cues.iter().any(|c| c.1 == Cue::Role));
    }

    /// Where a test passes a personal best: its shuttle's end, a level's
    /// end for the next level's 0; none for the whole test, or no best.
    #[test]
    fn a_personal_best_is_passed_a_shuttle_after_it() {
        let p = Prog::STANDARD;
        let tab = tables::shuttles(20, p);
        let before = |l: usize| tab[..l - 1].iter().sum::<u32>() as usize;
        let at = |level, shuttle| pb_boundary(20, p, Score { level, shuttle }.into());
        assert_eq!(at(9, 4), Some(before(9) + 4));
        assert_eq!(at(7, 0), Some(before(7)));
        assert_eq!(at(1, 1), Some(1));
        assert_eq!(at(0, 0), None);
        let last = tab.len() as u32;
        assert_eq!(at(last, tab[tab.len() - 1]), None);
        assert_eq!(at(last + 1, 0), None);
    }

    #[test]
    fn the_bell_is_dropped_when_late_and_never_on_other_tests() {
        // Back on screen 0.6 s after 5.4 was completed: dropped, with its
        // beep; 0.4 s after: played.
        for (late, played) in [(0.6, false), (0.4, true)] {
            let mut t = T::new(false);
            t.settings.m = 15;
            t.settings.p = Prog::POLICE;
            t.go(Input::Start);
            t.frames(1003.0 + 214.0, 0.05);
            t.now = 1003.0 + 215.71 + late;
            let cues = t.go(Input::Frame).cues;
            let want: &[Cue] = if played {
                &[Cue::Shuttle, Cue::Role]
            } else {
                &[]
            };
            assert_eq!(cues, want, "{late} s late");
            // The rest, each once, to 7.2 (299 s).
            let rest = t.frames(1003.0 + 300.0, 0.05);
            let want = standards()
                .iter()
                .filter(|&&w| w > 216.0 && w < 300.0)
                .count();
            assert_eq!(want, 6);
            assert_eq!(rest.iter().filter(|c| c.1 == Cue::Role).count(), want);
        }
        // The same following the watch's test, by its timeline: its start
        // at 800, its lives a second apart, the frames stopping short of
        // 5.4 and back 0.6 s or 0.4 s after it.
        for (late, played) in [(0.6, false), (0.4, true)] {
            let mut t = T::new(true);
            t.watch.presets = 4;
            t.go(Input::Page(true));
            t.go(police_live(F, 200.0));
            let origin = 800.0;
            while t.now < origin + 214.0 {
                let until = t.now + 1.0;
                t.frames(until, 1.0 / 60.0);
                t.go(police_live(F, t.now - origin - 0.1));
            }
            t.now = origin + 215.71 + late;
            let cues = t.go(Input::Frame).cues;
            let want: &[Cue] = if played {
                &[Cue::Shuttle, Cue::Role]
            } else {
                &[]
            };
            assert_eq!(cues, want, "{late} s late, following");
            // The rest, each once, to 7.2.
            let mut rest = Vec::new();
            while t.now < origin + 300.0 {
                t.go(police_live(F, t.now - origin - 0.1));
                let until = t.now + 1.0;
                rest.extend(t.frames(until, 1.0 / 60.0));
            }
            let roles = rest.iter().filter(|c| c.1 == Cue::Role).count();
            assert_eq!(roles, 6, "{late} s late, following");
        }
        // The standard test, custom speeds and a table of your own: at the
        // same levels and shuttles (in the levels they have).
        for (m, p) in [
            (20, Prog::STANDARD),
            (15, Prog::STANDARD),
            (15, Prog::Preset(4)),
            (15, Prog::custom(8.5, 0.5).unwrap()),
            (20, Prog::parse_text("t8.5x7;9x8;9.5x8").unwrap()),
        ] {
            let mut t = T::new(false);
            (t.settings.m, t.settings.p) = (m, p);
            t.go(Input::Start);
            let len = tables::test_length(m, p);
            let cues = t.frames(1003.0 + len + 0.5, 0.1);
            assert_eq!(cues.last().unwrap().1, Cue::End, "{m} {p:?}");
            let bells = cues.iter().filter(|c| c.1 == Cue::Role).count();
            let want = if tables::levels(p) >= 10 { 10 } else { 0 };
            assert_eq!(bells, want, "{m} {p:?}");
        }
    }

    /// The watch's police test, followed: the bell by the watch's timeline,
    /// once a standard; and the phone's start that the watch joins.
    #[test]
    fn the_bell_rings_with_the_watchs_test() {
        let mut t = T::new(true);
        t.watch.presets = 4;
        t.go(Input::Page(true));
        // 200 s in: its start at 800.
        t.go(police_live(F, 200.0));
        let mut cues = Vec::new();
        while t.now < 1100.0 {
            let until = t.now + 1.0;
            cues.extend(t.frames(until, 1.0 / 60.0));
            // Its live a second, the message 0.1 s late.
            t.go(police_live(F, t.now - 800.0 - 0.1));
        }
        let at: Vec<f64> = cues
            .iter()
            .filter(|c| c.1 == Cue::Role)
            .map(|c| c.0 - 800.0)
            .collect();
        let want: Vec<f64> = standards()
            .into_iter()
            .filter(|&w| w > 200.0 && w < 300.0)
            .collect();
        assert_eq!(want.len(), 7, "5.4 to 7.2");
        assert_eq!(at.len(), want.len(), "{at:?}");
        for (got, want) in at.iter().zip(&want) {
            assert!(got >= want && got - want < 0.02, "{got} for {want}");
        }
        // Started on the phone, the watch in step: the first at 5.4.
        let mut t = T::new(true);
        t.watch.presets = 4;
        t.settings.m = 15;
        t.settings.p = Prog::POLICE;
        t.go(Input::Start);
        t.now += 0.3;
        t.go(police_live(F, -2.8));
        assert!(t.snap().anchored);
        // Its start is at 1003.1 now.
        let cues = t.frames(1003.1 + 216.0, 0.05);
        let roles: Vec<f64> = cues
            .iter()
            .filter(|c| c.1 == Cue::Role)
            .map(|c| c.0)
            .collect();
        assert_eq!(roles.len(), 1, "{roles:?}");
        assert!((roles[0] - 1003.1 - 215.71).abs() < 0.06, "{roles:?}");
    }

    /// The bell plays with its switch on, roles on the rings or not (it
    /// comes for the runner's own targets and a personal best too).
    #[test]
    fn the_bell_plays_with_its_switch_on() {
        let set = |beep, roles, bell| TestSettings {
            beep,
            roles,
            bell,
            ..TestSettings::default()
        };
        for beep in [false, true] {
            for roles in [false, true] {
                for bell in [false, true] {
                    let s = set(beep, roles, bell);
                    assert_eq!(Cue::Role.plays(&s), bell, "{s:?}");
                    for c in [Cue::Tick, Cue::Shuttle, Cue::Level, Cue::End] {
                        assert_eq!(c.plays(&s), beep, "{c:?} {s:?}");
                    }
                }
            }
        }
        // On at first.
        assert!(Cue::Role.plays(&TestSettings::default()));
    }

    /// A role's bell takes a shuttle's beep's place, on the beat, when it
    /// plays (whether the phone beeps or not); a level's two beeps keep it
    /// after them; without the bell, the beeps as they are.
    #[test]
    fn the_bell_rings_in_the_shuttles_beeps_place() {
        let set = |beep, roles, bell| TestSettings {
            beep,
            roles,
            bell,
            ..TestSettings::default()
        };
        use Cue::*;
        for beep in [false, true] {
            let on = set(beep, true, true);
            assert_eq!(sounds(&[Shuttle, Role], &on), [Bell], "{beep}");
            let level: &[Cue] = if beep { &[Level, Role] } else { &[Role] };
            assert_eq!(sounds(&[Level, Role], &on), level, "{beep}");
            assert_eq!(
                sounds(&[Shuttle], &on),
                if beep { &[Shuttle][..] } else { &[] }
            );
            for off in [set(beep, false, false), set(beep, true, false)] {
                let want: &[Cue] = if beep { &[Shuttle] } else { &[] };
                assert_eq!(sounds(&[Shuttle, Role], &off), want, "{off:?}");
            }
        }
        // The countdown's last tick and the start, the end: as they are.
        let on = set(true, true, true);
        assert_eq!(sounds(&[Tick, Level], &on), [Tick, Level]);
        assert_eq!(sounds(&[End], &on), [End]);
        // A treadmill with its shuttle beeps off: no shuttle's beep, the
        // level's beeps and the bells as ever; off a treadmill the bit does
        // nothing.
        let quiet = TestSettings {
            tm: link::TM_ON | link::TM_QUIET,
            ..on.clone()
        };
        assert_eq!(sounds(&[Shuttle], &quiet), []);
        assert_eq!(sounds(&[Shuttle, Role], &quiet), [Bell]);
        assert_eq!(sounds(&[Level, Role], &quiet), [Level, Role]);
        assert_eq!(sounds(&[Tick, Level], &quiet), [Tick, Level]);
        let off = TestSettings {
            tm: link::TM_QUIET,
            ..on
        };
        assert_eq!(sounds(&[Shuttle], &off), [Shuttle]);
    }

    #[test]
    fn the_phones_log_is_the_watchs_format() {
        let done = Finished {
            late: None,
            tm: 0,
            m: 20,
            p: Prog::STANDARD,
            score: Score {
                level: 1,
                shuttle: 7,
            },
            dist: 140,
            dur: 64.5,
            f: None,
            on_phone: true,
            completed: false,
            unheard: false,
        };
        let (log, entry) = phone_log(20, Prog::STANDARD, 1_781_344_800_250, -60, &done);
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines[0], "start,1781344800250,-60,20,0");
        assert_eq!(lines[1], "0.0,0,0,1,0,0.0");
        assert_eq!(lines[2], "1.0,0,0,1,0,2.2");
        assert_eq!(lines[10], "9.0,0,0,1,1,20.0");
        // The level's start, exactly, between 63 and 64.
        assert_eq!(lines[64], "63.0,0,0,2,0,140.0");
        assert_eq!(lines[65], "63.0,0,0,2,0,140.0");
        assert_eq!(lines[66], "64.0,0,0,2,0,142.5");
        assert_eq!(lines[67], "64.5,0,0,2,0,143.8");
        assert_eq!(lines[68], "end,64.5,1,7,140,0,0");
        assert_eq!(lines.len(), 69);
        assert_eq!(
            (entry.f.as_str(), entry.t, entry.dur, entry.d),
            ("beepphone.1781344800.csv", 1_781_344_800_250, 65, 140)
        );
    }

    #[test]
    fn a_test_on_the_watch_is_followed_and_ended_by_it() {
        let mut t = T::new(true);
        assert_eq!(t.go(Input::Page(true)).lines, [link::live_line(true)]);
        assert_eq!(t.snap().watch, WatchLine::NotConnected);
        t.go(Input::Live(Live::Idle { f: None, end: None }));
        assert_eq!(t.snap().watch, WatchLine::InStep);
        // The page repeats beeptest-live every 5 s.
        t.now = 1004.9;
        assert!(t.go(Input::Frame).lines.is_empty());
        t.now = 1005.0;
        assert_eq!(t.go(Input::Frame).lines, [link::live_line(true)]);
        // A test started on the watch, 83 s in, with a heart rate.
        t.now += 1.0;
        t.go(run_event(83.07, 151));
        let s = t.snap();
        assert_eq!(
            (s.phase, s.watch, s.from_phone),
            (Phase::Running, WatchLine::InStep, false)
        );
        assert_eq!((s.level, s.shuttle, s.bpm), (2, 2, Some(151)));
        // The heart rate goes blank after 5 s without one.
        t.now += 5.0;
        assert_eq!(t.snap().bpm, None);
        // Lost after 10 s: it carries on by the phone's clock.
        t.now += 5.0;
        let s = t.snap();
        assert_eq!(s.watch, WatchLine::Lost);
        assert!((s.t - 93.07).abs() < 1e-9);
        // Picked up again when heard.
        t.now += 1.0;
        t.go(run_event(94.0, 160));
        assert_eq!(t.snap().watch, WatchLine::InStep);
        // A message that took longer than the first doesn't move the start.
        assert!((t.snap().t - 94.07).abs() < 1e-6);
        // The watch says it was saved: done here, the result to come.
        t.now += 2.0;
        t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Saved),
        }));
        let s = t.snap();
        assert_eq!(s.phase, Phase::Done);
        let done = s.result.unwrap();
        assert_eq!(done.f.as_deref(), Some(F));
        assert!(!done.on_phone);
        assert!(t.store.results().is_empty(), "the watch saves it");
        // Its name again after the watch's idle is a new test (one started
        // again within the second): the watch's events come in order, so
        // nothing of the old one comes after its idle.
        t.now += 1.0;
        t.go(run_event(-2.9, 0));
        assert_eq!(t.snap().phase, Phase::Countdown);
        t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Cancelled),
        }));
        let s = t.snap();
        assert!(s.phase == Phase::Ready && s.cancelled_on_watch);
        // The page goes: beeptest-live off.
        assert_eq!(t.go(Input::Page(false)).lines, [link::live_line(false)]);
        t.now += 10.0;
        assert!(t.go(Input::Frame).lines.is_empty());
    }

    /// Closing the app (swiped away in Recents) ends the test as Stop &
    /// save does, the watch's too, and plays nothing: the app is going.
    #[test]
    fn closing_the_app_stops_the_test_on_the_watch() {
        // Running in step with the watch: Stop & save there.
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.3;
        t.go(run_event(-2.8, 0));
        t.now += 20.0;
        t.go(Input::Frame);
        let out = t.go(Input::Closed);
        assert_eq!(out.lines, [link::stop_line(false), link::live_line(false)]);
        assert!(out.cues.is_empty() && out.say.is_empty());
        assert_eq!(t.snap().phase, Phase::Done);
        // Closed again (the activity and the service both say so): nothing.
        assert!(t.go(Input::Closed).lines.is_empty());

        // A test started on the watch and followed here: stopped too.
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(42.0, 150));
        assert_eq!(t.snap().phase, Phase::Running);
        assert_eq!(t.go(Input::Closed).lines[0], link::stop_line(false));

        // In the countdown: cancelled there, as Stop is then.
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.3;
        t.go(run_event(-2.8, 0));
        assert_eq!(t.go(Input::Closed).lines[0], link::stop_line(true));
        assert_eq!(t.snap().phase, Phase::Ready);

        // Still waiting for the watch to join: cancelled there.
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 1.0;
        assert_eq!(t.go(Input::Closed).lines[0], link::stop_line(true));

        // Run on the phone alone: kept as its result, nothing sent.
        let mut t = T::new(false);
        t.go(Input::Start);
        t.now += 40.0;
        t.go(Input::Frame);
        let out = t.go(Input::Closed);
        assert!(out.lines.is_empty() && out.cues.is_empty() && out.changed);
        assert_eq!(t.store.results().len(), 1);

        // No test: nothing.
        let mut t = T::new(true);
        assert!(t.go(Input::Closed).lines.is_empty());
    }

    #[test]
    fn stopping_from_the_phone_tells_the_watch() {
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.3;
        t.go(run_event(-2.8, 0));
        t.now += 20.0;
        let out = t.go(Input::Stop { cancel: false });
        // (The Test page isn't showing: the live link that the start and
        // the stop turned on goes off.)
        assert_eq!(out.lines, [link::stop_line(false), link::live_line(false)]);
        assert_eq!(out.cues, [Cue::End]);
        let done = t.snap().result.unwrap();
        assert_eq!((done.f.as_deref(), done.on_phone), (Some(F), false));
        assert_eq!(
            done.score,
            Score {
                level: 1,
                shuttle: 1
            }
        );
        // The watch's live sent before it heard the stop: ignored.
        t.go(run_event(17.5, 0));
        assert_eq!(t.snap().phase, Phase::Done);
        // Cancel: cancel.
        let mut t = T::new(true);
        t.go(Input::Start);
        t.go(run_event(-3.0, 0));
        t.now += 10.0;
        assert_eq!(
            t.go(Input::Stop { cancel: true }).lines,
            [link::stop_line(true), link::live_line(false)]
        );
        assert_eq!(t.snap().phase, Phase::Ready);
        // Stop before the start, still waiting for the watch: a cancel.
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 1.0;
        assert_eq!(
            t.go(Input::Stop { cancel: false }).lines,
            [link::stop_line(true), link::live_line(false)]
        );
        assert_eq!(t.snap().phase, Phase::Ready);
        // Cancelled on the watch: ready here.
        let mut t = T::new(true);
        t.go(run_event(30.0, 0));
        t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Cancelled),
        }));
        assert_eq!(t.snap().phase, Phase::Ready);
    }

    #[test]
    fn a_dropped_link_is_lost_at_once_and_says_live_again_when_up() {
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(10.0, 100));
        t.now += 1.0;
        t.go(Input::Link(false));
        assert_eq!(t.snap().watch, WatchLine::Lost);
        t.now += 1.0;
        assert_eq!(t.go(Input::Link(true)).lines, [link::live_line(true)]);
    }

    #[test]
    fn a_test_runs_to_its_end() {
        let mut t = T::new(false);
        t.settings.m = 40;
        t.settings.p = Prog::custom(25.0, 5.0).unwrap();
        t.go(Input::Start);
        let len = tables::test_length(40, t.settings.p);
        let cues = t.frames(1003.0 + len + 0.5, 0.05);
        assert_eq!(cues.last().unwrap().1, Cue::End);
        assert_eq!(cues.iter().filter(|c| c.1 == Cue::End).count(), 1);
        let done = t.snap().result.unwrap();
        assert!(done.completed);
        assert_eq!(done.score.level, 21);
        assert!(t.store.result(done.f.as_deref().unwrap()).is_some());
    }

    /// A custom table, run on the phone alone to its end after its last
    /// level: a cue a level, the result its last shuttle, kept with the
    /// table as its progression, in its entry and its log.
    #[test]
    fn a_custom_table_runs_to_its_end() {
        let mut t = T::new(false);
        t.settings.m = 20;
        t.settings.p = Prog::parse_text("t8.5x7;9x8;9.5x8").unwrap();
        t.go(Input::Start);
        let len = tables::test_length(20, t.settings.p);
        let cues = t.frames(1003.0 + len + 0.5, 0.05);
        assert_eq!(cues.iter().filter(|c| c.1 == Cue::Level).count(), 3);
        assert_eq!(cues.last().unwrap().1, Cue::End);
        let done = t.snap().result.unwrap();
        assert!(done.completed);
        assert_eq!((done.score.level, done.score.shuttle), (3, 8));
        assert_eq!(done.dist, 23 * 20);
        let r = t.store.result(done.f.as_deref().unwrap()).unwrap();
        assert_eq!((r.entry.p, r.entry.l, r.entry.s), (t.settings.p, 3, 8));
        let log = t.store.log(&r.entry.f).unwrap();
        assert_eq!(log.progression, t.settings.p);
        assert_eq!(
            r.entry.speeds().as_deref(),
            Some("Custom table, 8.5, 9.0, 9.5 kmh")
        );
    }

    // ---------- the app in the background ----------

    #[test]
    fn in_the_background_the_watchs_lives_play_nothing_and_the_live_link_lapses() {
        let mut t = T::new(true);
        t.go(Input::Page(true));
        // A test the watch runs, 5 s in: its start at 995.
        t.go(run_event(5.0, 120));
        // The app goes to the background (Home, the phone locked): no more
        // frames or ticks, only the watch's lives, a second apart, each
        // late by 0 to 0.4 s.
        let (mut cues, mut repeats) = (Vec::new(), 0);
        for i in 1..=60 {
            t.now = 1000.0 + f64::from(i) + f64::from(i * 7 % 5) * 0.1;
            let out = t.go(run_event(5.0 + f64::from(i), 120));
            cues.extend(out.cues);
            repeats += out
                .lines
                .iter()
                .filter(|l| **l == link::live_line(true))
                .count();
        }
        assert_eq!(cues, [], "no beeps off screen");
        assert_eq!(repeats, 0, "no beeptest-live off screen");
        assert_eq!(t.snap().watch, WatchLine::InStep);
        // Back on screen: nothing late is played, beeptest-live goes at
        // once, and the next beep (71 s in, at 1066) plays on time, once.
        t.now = 1061.7;
        let out = t.go(Input::Frame);
        assert!(out.cues.is_empty(), "{:?}", out.cues);
        // Nor is level 2 (at 1058) said.
        assert!(out.say.is_empty(), "{:?}", out.say);
        assert_eq!(out.lines, [link::live_line(true)]);
        let cues = t.frames(1067.5, 1.0 / 60.0);
        assert_eq!(cues.len(), 1, "{cues:?}");
        assert_eq!(cues[0].1, Cue::Shuttle);
        assert!((cues[0].0 - 1066.0).abs() < 0.02, "{cues:?}");
    }

    #[test]
    fn an_end_the_watch_says_beeps_with_the_next_frame() {
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(20.0, 120));
        t.frames(1001.0, 0.1);
        // Stopped and saved on the watch: the end's beep comes with the
        // UI's next frame, not with the event.
        let out = t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Saved),
        }));
        assert!(out.cues.is_empty(), "{:?}", out.cues);
        assert_eq!(t.snap().phase, Phase::Done);
        t.now += 0.02;
        assert_eq!(t.go(Input::Frame).cues, [Cue::End]);
        assert!(t.go(Input::Frame).cues.is_empty(), "once");
        // In the background, the next frame long after: not played.
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(20.0, 120));
        t.now += 30.0;
        t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Saved),
        }));
        t.now += 60.0;
        assert!(t.go(Input::Frame).cues.is_empty());
    }

    // ---------- the watch answering late ----------

    #[test]
    fn going_alone_cancels_the_test_asked_for_and_one_the_watch_starts_late_isnt_followed() {
        let mut t = T::new(true);
        t.go(Input::Start);
        let mut lines = Vec::new();
        while t.now < 1003.2 {
            t.now += 0.1;
            lines.extend(t.go(Input::Frame).lines);
        }
        assert_eq!(t.snap().watch, WatchLine::NotConnected);
        // A `beeptest-start` that reaches the watch late mustn't leave a
        // test running there: the cancel goes after it.
        assert_eq!(lines, [link::stop_line(true)]);
        // The watch's live for it after all (its start 3.2 s after the
        // phone's): cancelled again, not followed.
        t.now = 1003.5;
        let out = t.go(run_event(-2.7, 0));
        assert_eq!(out.lines, [link::stop_line(true)]);
        let s = t.snap();
        assert!(!s.anchored && s.bpm.is_none(), "{s:?}");
        assert!(
            (s.t - 0.5).abs() < 1e-6,
            "the phone's own timeline: {}",
            s.t
        );
        // Stop & save: the phone's own result, and the watch is told to
        // cancel once more (it may have missed it).
        t.now = 1010.0;
        let out = t.go(Input::Stop { cancel: false });
        assert!(
            out.lines.contains(&link::stop_line(true)),
            "{:?}",
            out.lines
        );
        assert!(t.snap().result.unwrap().on_phone);
        // Its lives sent before it heard that don't replace the result.
        t.now = 1010.5;
        t.go(run_event(4.3, 0));
        let s = t.snap();
        assert!(s.phase == Phase::Done && s.result.unwrap().on_phone);
        // Once the watch says it's over, a test started there later is
        // shown.
        t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Cancelled),
        }));
        t.now = 1100.0;
        let out = t.go(live_of("beeptest.1781344900.csv", -2.0, 0));
        assert!(out.lines.iter().all(|l| *l != link::stop_line(true)));
        assert_eq!(t.snap().phase, Phase::Countdown);
    }

    #[test]
    fn a_test_started_again_within_the_second_has_the_old_name_and_is_followed() {
        // Start, the watch joins, Cancel, Start again 0.6 s later: the
        // watch names its new test as the last (the same second).
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.3;
        t.go(run_event(-2.8, 0));
        t.now += 0.1;
        t.go(Input::Stop { cancel: true });
        // A live it sent before it heard the cancel: ignored.
        t.go(run_event(-2.7, 0));
        assert_eq!(t.snap().phase, Phase::Ready);
        t.now += 0.1;
        t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Cancelled),
        }));
        t.now += 0.4;
        t.go(Input::Start);
        t.now += 0.3;
        t.go(run_event(-2.8, 110));
        let s = t.snap();
        assert!(s.anchored, "in step with the new test: {s:?}");
        assert_eq!(s.watch, WatchLine::InStep);
        t.frames(t.now + 5.0, 0.1);
        let s = t.snap();
        assert_eq!((s.phase, s.watch), (Phase::Running, WatchLine::InStep));
        let out = t.go(Input::Stop { cancel: false });
        assert!(
            out.lines.contains(&link::stop_line(false)),
            "{:?}",
            out.lines
        );
        assert!(!t.snap().result.unwrap().on_phone);
        // Cancelled on the watch and started there again within the
        // second: the new one is shown.
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(30.0, 0));
        t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Cancelled),
        }));
        assert_eq!(t.snap().phase, Phase::Ready);
        t.now += 0.5;
        t.go(run_event(-2.9, 0));
        assert_eq!(t.snap().phase, Phase::Countdown);
    }

    // ---------- a stop on the watch the phone doesn't hear ----------

    #[test]
    fn a_test_followed_keeps_the_live_link_with_the_page_gone() {
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(10.0, 120));
        // Back to Results mid-test: the watch goes on sending `live`, so a
        // stop there is heard.
        let out = t.go(Input::Page(false));
        assert!(
            !out.lines.contains(&link::live_line(false)),
            "{:?}",
            out.lines
        );
        let mut lines = Vec::new();
        while t.now < 1011.0 {
            t.now += 0.1;
            lines.extend(t.go(Input::Frame).lines);
        }
        assert_eq!(lines, [link::live_line(true), link::live_line(true)]);
        // The watch's idle for it: done, and beeptest-live off (the page
        // isn't showing).
        let out = t.go(Input::Live(Live::Idle {
            f: Some(F.into()),
            end: Some(Ended::Saved),
        }));
        assert_eq!(out.lines, [link::live_line(false)]);
        assert_eq!(t.snap().phase, Phase::Done);
        t.now += 10.0;
        assert!(t.go(Input::Frame).lines.is_empty());
    }

    #[test]
    fn a_test_stopped_on_the_watch_unheard_isnt_scored_by_the_phones_clock() {
        let unheard = |t: &T| {
            let s = t.snap();
            assert_eq!(s.phase, Phase::Done);
            let r = s.result.unwrap();
            assert!(r.unheard && !r.on_phone && !r.completed, "{r:?}");
            assert_eq!(
                (r.score, r.dist, r.f.as_deref()),
                (Score::default(), 0, Some(F))
            );
        };
        // Followed, then the app in the background: the watch's state
        // without it (stopped there, no live link).
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(60.0, 120));
        t.now += 20.0;
        let out = t.go(Input::WatchRun(None));
        assert!(out.cues.is_empty());
        unheard(&t);
        // No beeps from it, however long.
        assert!(t.frames(t.now + 180.0, 0.05).is_empty());
        assert!(!t.run.active());
        // A sync round since then with no result for it: it was cancelled.
        t.go(Input::Synced);
        let s = t.snap();
        assert!(s.phase == Phase::Ready && s.cancelled_on_watch, "{s:?}");
        // New test: that's no longer said.
        t.go(Input::New);
        assert!(!t.snap().cancelled_on_watch);

        // The watch's idle saying it has no test (back on screen, minutes
        // later), and its result coming with the sync.
        let mut t = T::new(true);
        t.go(Input::Page(true));
        t.go(run_event(60.0, 120));
        t.now += 180.0;
        t.go(Input::Live(Live::Idle { f: None, end: None }));
        unheard(&t);
        // A round that ended before a `state` came since says nothing.
        t.go(Input::Synced);
        unheard(&t);
        t.go(Input::WatchRun(None));
        let e = Entry {
            f: F.into(),
            t: 1_781_344_740_000,
            m: 20,
            p: Prog::STANDARD,
            l: 2,
            s: 3,
            d: 200,
            dur: 85,
            max: 171,
            avg: 150,
            late: None,
            tm: 0,
        };
        t.store
            .merge_history(std::slice::from_ref(&e), link::Hist::default())
            .unwrap();
        t.go(Input::Synced);
        let r = t.snap().result.unwrap();
        assert!(!r.unheard && !r.on_phone);
        assert_eq!(
            (r.score, r.dist, r.dur),
            (
                Score {
                    level: 2,
                    shuttle: 3
                },
                200,
                85.0
            )
        );

        // Gone from the watch in its countdown: cancelled.
        let mut t = T::new(true);
        t.go(run_event(-2.0, 0));
        t.now += 1.0;
        t.go(Input::WatchRun(None));
        let s = t.snap();
        assert!(s.phase == Phase::Ready && s.cancelled_on_watch);
        // Past its end: completed, saved by the watch.
        let mut t = T::new(true);
        t.go(run_event(tables::test_length(20, Prog::STANDARD) + 1.0, 0));
        t.go(Input::WatchRun(None));
        let r = t.snap().result.unwrap();
        assert!(r.completed && !r.unheard);
        // A `state` without a test while the watch is joining (sent before
        // it heard the start) doesn't end the phone's.
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.2;
        t.go(Input::WatchRun(None));
        assert_eq!(
            (t.snap().phase, t.snap().watch),
            (Phase::Countdown, WatchLine::Joining)
        );
        // Nor does one that names the test followed.
        t.go(run_event(-2.6, 0));
        t.go(Input::WatchRun(Some(F.into())));
        assert_eq!(t.snap().watch, WatchLine::InStep);
    }

    /// Frames every `step` s until `until`, as [`T::frames`]: what there
    /// was to say, and when.
    fn frames_said(t: &mut T, until: f64, step: f64) -> Vec<(f64, NewLevel)> {
        let mut said = Vec::new();
        while t.now < until {
            t.now = (t.now + step).min(until);
            let out = t.go(Input::Frame);
            if !out.say.is_empty() {
                // With its level's two beeps, after them.
                assert!(out.cues.contains(&Cue::Level), "{out:?}");
            }
            said.extend(out.say.into_iter().map(|l| (t.now, l)));
        }
        said
    }

    /// The phone alone: level 1 at the test's start, then each new level,
    /// with its level's cue, its speed as the Test page shows it, and no
    /// heart rate (none was heard).
    #[test]
    fn a_new_level_is_said_on_the_phone_alone_without_a_heart_rate() {
        let mut t = T::new(false);
        let out = t.go(Input::Start);
        assert!(out.say.is_empty());
        // Nothing in the countdown.
        let said = frames_said(&mut t, 1002.9, 1.0 / 60.0);
        assert!(said.is_empty(), "{said:?}");
        // Level 1 at the start, level 2 at 63 s, level 3 at 127 s on 20 m.
        let said = frames_said(&mut t, 1003.0 + 130.0, 1.0 / 60.0);
        let levels: Vec<&NewLevel> = said.iter().map(|(_, l)| l).collect();
        let want = |level, speed: &str| NewLevel {
            level,
            back: false,
            speed: speed.into(),
            bpm: None,
            incline: None,
        };
        assert_eq!(levels, [&want(1, "8.0"), &want(2, "9.0"), &want(3, "9.5")]);
        for ((at, _), want) in said.iter().zip([0.0, 63.0, 127.0]) {
            let want = 1003.0 + want;
            assert!(*at >= want && at - want < 0.02, "{at} for {want}");
        }
        // The police test's speeds are its table's, as the page shows them.
        let mut t = T::new(false);
        (t.settings.m, t.settings.p) = (15, Prog::POLICE);
        t.go(Input::Start);
        let said = frames_said(&mut t, 1003.0 + 820.0, 0.05);
        assert_eq!(said.len(), 17);
        for (l, (_, n)) in (1..).zip(&said) {
            let speed = tables::speed_text_for(tables::speed(l, Prog::POLICE), Prog::POLICE);
            assert_eq!((n.level, &n.speed, n.bpm), (l, &speed, None));
        }
        assert_eq!(said[1].1.speed, "8.4");
    }

    /// Following the watch's test: the heart rate said at each new level is
    /// the mean of exactly the rates the watch sent over the level before
    /// (by its own `t`), to the nearest bpm; a level with none heard (or
    /// only 0, no reading) has none.
    #[test]
    fn a_new_level_says_the_mean_heart_rate_over_the_last() {
        let mut t = T::new(true);
        t.go(Input::Page(true));
        // The watch's test from 0.5 s in: its start at 999.5.
        let origin = 999.5;
        let mut sent: Vec<(f64, u32)> = Vec::new();
        let bpm_at = |wt: f64| {
            let level = tables::position(20, wt, Prog::STANDARD).level;
            match level {
                // Level 3 sends no reading.
                3 => 0,
                _ => 100 + 10 * level + (wt as u32 % 7),
            }
        };
        t.go(run_event(0.5, bpm_at(0.5)));
        sent.push((0.5, bpm_at(0.5)));
        let mut said = Vec::new();
        while t.now < origin + 200.0 {
            let until = t.now + 1.0;
            said.extend(frames_said(&mut t, until, 1.0 / 60.0));
            // Its live a second, the message 0.1 s late.
            let wt = t.now - origin - 0.1;
            t.go(run_event(wt, bpm_at(wt)));
            sent.push((wt, bpm_at(wt)));
        }
        let mean = |level: u32| {
            let rates: Vec<u32> = sent
                .iter()
                .filter(|(wt, b)| {
                    *b > 0 && tables::position(20, *wt, Prog::STANDARD).level == level
                })
                .map(|(_, b)| *b)
                .collect();
            let n = rates.len() as f64;
            (n > 0.0).then(|| (f64::from(rates.iter().sum::<u32>()) / n).round() as u32)
        };
        // Levels 2, 3 and 4 (63, 127 and 190 s).
        let got: Vec<(u32, Option<u32>)> = said.iter().map(|(_, l)| (l.level, l.bpm)).collect();
        assert_eq!(got.len(), 3, "{said:?}");
        assert_eq!(got, [(2, mean(1)), (3, mean(2)), (4, None)]);
        assert!(
            mean(1).is_some_and(|b| (110..117).contains(&b)),
            "{:?}",
            mean(1)
        );
        assert!(
            mean(2).is_some_and(|b| (120..127).contains(&b)),
            "{:?}",
            mean(2)
        );
        // Its speed is the level's.
        assert_eq!(said[2].1.speed, "10.0");
        // (Level 1's mean is over the 63 rates sent in it, a second apart;
        // with level 2's in it, it would be past 117.)
        let ones = sent
            .iter()
            .filter(|(wt, _)| tables::position(20, *wt, Prog::STANDARD).level == 1)
            .count();
        assert_eq!(ones, 63);
    }

    /// Started on the phone, the watch joining: the rates heard from it
    /// count, the countdown's don't.
    #[test]
    fn a_test_started_on_the_phone_says_the_watchs_heart_rate() {
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.3;
        // In the countdown, a rate that isn't the level's.
        t.go(run_event(-2.8, 190));
        assert!(t.snap().anchored);
        // Its start is at 1003.1 now: 150 a second over level 1.
        let mut said = Vec::new();
        while t.now < 1003.1 + 64.0 {
            let until = t.now + 1.0;
            said.extend(frames_said(&mut t, until, 1.0 / 60.0));
            t.go(run_event(t.now - 1003.1 - 0.1, 150));
        }
        let got: Vec<(u32, Option<u32>)> = said.iter().map(|(_, l)| (l.level, l.bpm)).collect();
        // (The start has no level before it, whatever was heard.)
        assert_eq!(got, [(1, None), (2, Some(150))]);
    }

    /// The same lateness as the cues: back on screen 0.6 s after level 2
    /// began, nothing is said (its beeps are dropped too); 0.4 s after, it
    /// is. Once each, whatever the frames.
    #[test]
    fn a_new_level_is_not_said_late() {
        for (late, said) in [(0.6, false), (0.4, true)] {
            let mut t = T::new(false);
            t.go(Input::Start);
            t.frames(1003.0 + 60.0, 0.05);
            t.now = 1003.0 + 63.0 + late;
            let out = t.go(Input::Frame);
            assert_eq!(out.cues.contains(&Cue::Level), said, "{late} s late");
            assert_eq!(out.say.len(), usize::from(said), "{late} s late");
            assert!(t.go(Input::Frame).say.is_empty());
            // The next level is said as ever.
            let next = frames_said(&mut t, 1003.0 + 128.0, 0.05);
            assert_eq!(next.len(), 1);
            assert_eq!(next[0].1.level, 3);
        }
        // The same following the watch's test, by its timeline: its start
        // at 995, its lives a second apart, the frames stopping short of
        // level 2 and back 0.6 s or 0.4 s after it began.
        for (late, said) in [(0.6, false), (0.4, true)] {
            let mut t = T::new(true);
            t.go(Input::Page(true));
            t.go(run_event(5.0, 140));
            let origin = 995.0;
            while t.now < origin + 62.0 {
                let until = t.now + 1.0;
                t.frames(until, 1.0 / 60.0);
                t.go(run_event(t.now - origin - 0.1, 140));
            }
            t.now = origin + 63.0 + late;
            let out = t.go(Input::Frame);
            let why = format!("{late} s late, following");
            assert_eq!(out.cues.contains(&Cue::Level), said, "{why}");
            assert_eq!(out.say.len(), usize::from(said), "{why}");
            if said {
                assert_eq!((out.say[0].level, out.say[0].bpm), (2, Some(140)));
            }
            assert!(t.go(Input::Frame).say.is_empty());
            // The next level is said as ever, once.
            let mut next = Vec::new();
            while t.now < origin + 128.0 {
                t.go(run_event(t.now - origin - 0.1, 140));
                let until = t.now + 1.0;
                next.extend(frames_said(&mut t, until, 1.0 / 60.0));
            }
            assert_eq!(next.len(), 1, "{why}");
            assert_eq!(next[0].1.level, 3, "{why}");
        }
        // Inputs from outside the UI never say anything: the watch's live
        // at the level's start says it on the next frame, not at once.
        let mut t = T::new(true);
        t.go(run_event(62.9, 140));
        t.now += 0.2;
        let out = t.go(run_event(63.1, 140));
        assert!(out.say.is_empty() && out.cues.is_empty());
        let out = t.go(Input::Frame);
        assert_eq!(out.say.len(), 1);
        assert_eq!(out.say[0].bpm, Some(140));
    }

    #[test]
    fn what_is_said_is_the_parts_switched_on_in_order() {
        let level = |speed: &str, bpm| NewLevel {
            level: 6,
            back: false,
            speed: speed.into(),
            bpm,
            incline: None,
        };
        let all = Say::default();
        let words = |l: &NewLevel, say| l.words(say);
        let six = level("11.5", Some(152));
        assert_eq!(
            words(&six, all).as_deref(),
            Some("Level 6. 11.5 kilometres an hour. Heart rate 152.")
        );
        // Each part off on its own.
        assert_eq!(
            words(
                &six,
                Say {
                    level: false,
                    ..all
                }
            )
            .as_deref(),
            Some("11.5 kilometres an hour. Heart rate 152.")
        );
        assert_eq!(
            words(
                &six,
                Say {
                    speed: false,
                    ..all
                }
            )
            .as_deref(),
            Some("Level 6. Heart rate 152.")
        );
        assert_eq!(
            words(&six, Say { bpm: false, ..all }).as_deref(),
            Some("Level 6. 11.5 kilometres an hour.")
        );
        // A whole-number speed without ".0"; two decimals as they are.
        assert_eq!(
            words(&level("12.0", None), all).as_deref(),
            Some("Level 6. 12 kilometres an hour.")
        );
        assert_eq!(
            words(
                &level("10.0", None),
                Say {
                    level: false,
                    ..all
                }
            )
            .as_deref(),
            Some("10 kilometres an hour.")
        );
        assert_eq!(
            words(&level("8.75", Some(99)), all).as_deref(),
            Some("Level 6. 8.75 kilometres an hour. Heart rate 99.")
        );
        // No heart rate: left out, and only it on leaves nothing.
        let only_bpm = Say {
            level: false,
            speed: false,
            bpm: true,
            role: true,
            coach: false,
        };
        assert_eq!(words(&level("9.0", None), only_bpm), None);
        assert_eq!(
            words(&level("9.0", Some(140)), only_bpm).as_deref(),
            Some("Heart rate 140.")
        );
        // All off: nothing.
        let off = Say {
            bpm: false,
            ..only_bpm
        };
        assert_eq!(words(&six, off), None);
    }

    /// Alternating levels: a step back is a level's beeps and said as one,
    /// with the heart rate of the level run before it; its shuttles count,
    /// and the log has a sample at its start.
    #[test]
    fn a_step_back_is_beeped_said_and_logged() {
        let p = Prog::STANDARD.with_alt(tables::Alt::new(2, 50));
        let mut t = T::new(false);
        t.settings.p = p;
        t.go(Input::Start);
        // Levels 1, 2, 1, 3, 1 and into 4.
        let until = 1003.0 + tables::level_start(20, 4, p) + 1.0;
        let said = frames_said(&mut t, until, 1.0 / 20.0);
        let words: Vec<String> = said
            .iter()
            .map(|(_, l)| {
                let say = Say {
                    speed: false,
                    ..Say::default()
                };
                l.words(say).unwrap()
            })
            .collect();
        assert_eq!(
            words,
            [
                "Level 1.",
                "Level 2.",
                "Back to level 1.",
                "Level 3.",
                "Back to level 1.",
                "Level 4."
            ]
        );
        let s = t.snap();
        assert_eq!((s.level, s.back_from, s.next), (4, None, Some(2)));
        assert_eq!((s.shuttles, s.total), (9, 31));
        // The bells and the personal best go by the steps back too: 4.2 is
        // 33 shuttles in, 4.0 as level 3 ends.
        let label = crate::targets::Label {
            level: 4,
            shuttle: 2,
            names: vec!["A".into()],
        };
        assert_eq!(role_boundaries(20, p, &[label]), [(33, vec!["A".into()])]);
        let pb = |level, shuttle| pb_boundary(20, p, Score { level, shuttle }.into());
        assert_eq!((pb(4, 2), pb(4, 0)), (Some(33), Some(27)));
        assert_eq!((pb(21, 16), pb(0, 0)), (None, None));
        // Stopped in the step back after it: 5.0, and what was run.
        t.frames(1003.0 + tables::level_end(20, 4, p) + 20.0, 0.25);
        let s = t.snap();
        assert_eq!((s.level, s.back_from, s.next), (2, Some(4), Some(5)));
        assert_eq!((s.shuttle, s.shuttles, s.speed), (2, 4, 9.0));
        t.go(Input::Stop { cancel: false });
        let done = t.snap().result.unwrap();
        assert_eq!((done.score.text(), done.dist), ("5.0".into(), 42 * 20));
        let (log, entry) = phone_log(20, p, 0, 0, &done);
        assert!(log.starts_with("start,0,0,20,a2x50:0\n"), "{log}");
        let at = format!("{:.1},0,0,2,0,800.0\n", tables::level_end(20, 4, p));
        assert!(log.contains(&at), "{at}: {log}");
        assert_eq!(entry.total_shuttles(), 40, "5.0: as level 4 ends");
        // That's further than 5.0: the personal best is 2 shuttles into the
        // step back, and is passed there.
        assert_eq!(
            (done.score_text(), entry.score_text()),
            ("4.9+2".into(), "4.9+2".into())
        );
        let pb = t.store.personal_best((20, p, 0)).unwrap();
        assert_eq!(pb, entry.point());
        assert_eq!(pb_boundary(20, p, pb), Some(42));
    }

    /// Paused: silent, and where it was; then on from there, the next beeps
    /// as long after as they were, or where it would be by now.
    #[test]
    fn a_paused_test_goes_on_from_the_pause_or_where_it_would_be() {
        let mut t = T::new(false);
        t.go(Input::Start);
        // (In the countdown there's only Cancel.)
        t.go(Input::Pause);
        assert_eq!(t.snap().paused, None);
        // Beeps at 9, 18, 27... s: paused at 12.
        assert_eq!(t.frames(1003.0 + 12.0, 0.1).len(), 4);
        t.go(Input::Pause);
        assert!(t.frames(1003.0 + 42.0, 0.1).is_empty(), "silent");
        let s = t.snap();
        assert_eq!((s.phase, s.level, s.shuttle), (Phase::Running, 1, 1));
        assert!((s.t - 12.0).abs() < 0.02, "{}", s.t);
        let paused = s.paused.unwrap();
        // (42 s is the fifth shuttle.)
        assert_eq!(paused.now, Some((1, 5)));
        assert!(paused.can_resume);
        // On from 12: the beep of 18 is 6 s from now.
        t.go(Input::Resume { rejoin: false });
        let s = t.snap();
        assert!(s.paused.is_none() && (s.t - 12.0).abs() < 0.02, "{}", s.t);
        let moved = s.moved;
        assert!(moved > 1.0, "{moved}");
        let cues = t.frames(1003.0 + 49.0, 0.05);
        assert_eq!(cues.len(), 1, "{cues:?}");
        assert!((cues[0].0 - 1051.0).abs() < 0.07, "{cues:?}");
        // At 19 s now; paused to 40, and rejoined: there, those of 27 and
        // 36 not played, and 45's 5 s from now.
        t.go(Input::Pause);
        t.frames(t.now + 21.0, 0.1);
        // (Where it would be by now is where Rejoin goes.)
        let by_now = t.snap().by_now().unwrap();
        t.go(Input::Resume { rejoin: true });
        let s = t.snap();
        assert_eq!(by_now, s);
        assert_eq!(s.by_now(), None);
        assert!((s.t - 40.0).abs() < 0.05, "{}", s.t);
        assert_eq!((s.level, s.shuttle), (1, 4));
        let from = t.now;
        let cues = t.frames(from + 6.0, 0.05);
        assert_eq!(cues.len(), 1, "{cues:?}");
        assert!((cues[0].0 - from - 5.0).abs() < 0.1, "{cues:?}");
        // (Neither does anything to a test that isn't paused.)
        let before = t.snap();
        t.go(Input::Resume { rejoin: false });
        assert_eq!(t.snap(), before);
    }

    /// Finish while paused: the score of where it was paused, and its log's
    /// to there; Delete keeps nothing.
    #[test]
    fn a_paused_test_is_finished_as_of_the_pause_or_deleted() {
        let mut t = T::new(false);
        t.go(Input::Start);
        t.frames(1003.0 + 30.0, 0.5);
        t.go(Input::Pause);
        t.frames(1003.0 + 100.0, 0.5);
        let out = t.go(Input::Stop { cancel: false });
        assert_eq!(out.cues, [Cue::End]);
        let done = t.snap().result.unwrap();
        assert_eq!((done.score.text(), done.dist), ("1.3".to_string(), 60));
        assert!((done.dur - 30.0).abs() < 0.1, "{}", done.dur);
        let log = t.store.log(done.f.as_deref().unwrap()).unwrap();
        assert!(log.samples.iter().all(|s| s.t <= 30.0));

        let mut t = T::new(false);
        t.go(Input::Start);
        t.frames(1003.0 + 30.0, 0.5);
        t.go(Input::Pause);
        t.go(Input::Stop { cancel: true });
        assert_eq!(t.snap().phase, Phase::Ready);
        assert!(t.store.results().is_empty());

        // Paused past the test's end: there's nowhere to rejoin it, but it
        // still goes on from the pause. Forgotten for an hour, it's saved.
        let mut t = T::new(false);
        t.go(Input::Start);
        t.frames(1003.0 + 30.0, 0.5);
        t.go(Input::Pause);
        t.frames(1003.0 + 30.0 + PAUSE_MAX_S - 1.0, 60.0);
        let paused = t.snap().paused.unwrap();
        assert_eq!((paused.now, paused.can_resume), (None, true));
        t.frames(1003.0 + 31.0 + PAUSE_MAX_S, 0.5);
        let s = t.snap();
        assert_eq!(s.phase, Phase::Done);
        assert_eq!(s.result.unwrap().score.text(), "1.3");
    }

    /// The runner standing still, or anywhere, in a pause isn't late for the
    /// beep it goes on to.
    #[test]
    fn a_pause_is_never_turned_late() {
        for rejoin in [false, true] {
            let mut t = T::new(false);
            t.go(Input::Start);
            frames_carried(&mut t, "", 1003.0 + 52.0);
            t.go(Input::Pause);
            frames_carried(&mut t, "still", 1003.0 + 70.5);
            t.go(Input::Resume { rejoin });
            let until = t.now + 40.0;
            let cues = frames_carried(&mut t, "", until);
            assert!(
                cues.iter().all(|c| c.1 != Cue::Late && c.1 != Cue::End),
                "{rejoin}: {cues:?}"
            );
            assert!(cues.len() >= 4, "{rejoin}: {cues:?}");
        }
    }

    /// A `live` for F, `t` s in, `ps` how it's paused.
    fn live_ps(t: f64, n: u32, at: Option<f64>) -> Input {
        let Input::Live(Live::Run(r)) = live_of(F, t, 150) else {
            unreachable!()
        };
        Input::Live(Live::Run(LiveRun {
            ps: Some(link::PauseState { n, at }),
            ..r
        }))
    }

    /// The lines sent but the live link's.
    fn told(out: Out) -> Vec<String> {
        out.lines
            .into_iter()
            .filter(|l| !l.contains("beeptest-live"))
            .collect()
    }

    /// The watch in step is told of a pause and of going on, and again
    /// until its `live` says it has; what it says of the time meanwhile
    /// isn't followed.
    #[test]
    fn the_watch_is_told_of_a_pause_until_it_says_so() {
        let mut t = T::new(true);
        t.watch.pause = true;
        t.go(run_event(30.0, 150));
        t.now += 2.0;
        assert_eq!(told(t.go(Input::Pause)), [link::pause_line(1, 32.0)]);
        assert!(t.snap().paused.unwrap().can_resume);
        // From before it heard: not told again yet; still so after 2 s, it
        // is.
        t.now += 0.5;
        assert!(told(t.go(run_event(32.5, 150))).is_empty());
        t.now += 2.0;
        assert_eq!(
            told(t.go(run_event(34.5, 150))),
            [link::pause_line(1, 32.0)]
        );
        t.now += 0.5;
        assert!(told(t.go(live_ps(35.0, 1, Some(32.0)))).is_empty());
        t.now += 9.0;
        assert!(told(t.go(live_ps(44.0, 1, Some(32.0)))).is_empty());
        assert!((t.snap().t - 32.0).abs() < 1e-9);
        // On from there, 12 s later than it was: the watch's start too.
        t.now += 0.0;
        assert_eq!(
            told(t.go(Input::Resume { rejoin: false })),
            [link::resume_line(1, 12.0)]
        );
        assert!((t.snap().t - 32.0).abs() < 1e-6);
        // Its live from before it heard says 45 s: not followed.
        t.now += 1.0;
        t.go(live_ps(45.0, 1, Some(32.0)));
        assert!((t.snap().t - 33.0).abs() < 1e-6);
        t.now += 1.5;
        assert_eq!(
            told(t.go(live_ps(46.5, 1, Some(32.0)))),
            [link::resume_line(1, 12.0)]
        );
        t.now += 0.5;
        assert!(told(t.go(live_ps(35.0, 1, None))).is_empty());
        assert!((t.snap().t - 35.0).abs() < 1e-6);
        assert_eq!(t.snap().bpm, Some(150));
        // The next is number 2; rejoined, nothing moves.
        t.now += 1.0;
        assert_eq!(told(t.go(Input::Pause)), [link::pause_line(2, 36.0)]);
        t.now += 5.0;
        t.go(live_ps(41.0, 2, Some(36.0)));
        assert_eq!(
            told(t.go(Input::Resume { rejoin: true })),
            [link::resume_line(2, 0.0)]
        );
        assert!((t.snap().t - 41.0).abs() < 1e-6);
        // Finished while paused, as of then.
        t.go(live_ps(41.0, 2, None));
        t.go(Input::Pause);
        t.now += 20.0;
        assert_eq!(
            told(t.go(Input::Stop { cancel: false })),
            [link::stop_line(false)]
        );
        assert_eq!(t.snap().result.unwrap().score.text(), "1.4");
    }

    /// The watch's own menu goes on with a paused test, either way: the
    /// phone does the same. And a test the watch has paused as the phone
    /// starts to follow it is paused here.
    #[test]
    fn a_test_the_watch_goes_on_with_goes_on_here() {
        for by_then in [41.0, 32.0] {
            let mut t = T::new(true);
            t.watch.pause = true;
            t.go(run_event(32.0, 150));
            t.go(Input::Pause);
            t.now += 9.0;
            t.go(live_ps(41.0, 1, Some(32.0)));
            assert!(t.snap().paused.is_some());
            assert!(told(t.go(live_ps(by_then, 1, None))).is_empty());
            let s = t.snap();
            assert!(
                s.paused.is_none() && (s.t - by_then).abs() < 1e-6,
                "{}",
                s.t
            );
        }
        let mut t = T::new(true);
        t.watch.pause = true;
        t.go(live_ps(50.0, 3, Some(32.0)));
        let s = t.snap();
        assert!(s.paused.is_some() && (s.t - 32.0).abs() < 1e-9);
        assert_eq!(
            told(t.go(Input::Resume { rejoin: false })),
            [link::resume_line(3, 18.0)]
        );
    }

    /// A watch app that can't pause (before 0.0.33) isn't told: its test
    /// runs on, so the phone can only rejoin it.
    #[test]
    fn with_a_watch_that_cant_pause_only_rejoin_goes_on() {
        let mut t = T::new(true);
        t.go(run_event(32.0, 150));
        assert!(told(t.go(Input::Pause)).is_empty());
        assert!(!t.snap().paused.unwrap().can_resume);
        t.now += 9.0;
        t.go(run_event(41.0, 150));
        assert!(told(t.go(Input::Resume { rejoin: false })).is_empty());
        assert!(t.snap().paused.is_some());
        assert!(told(t.go(Input::Resume { rejoin: true })).is_empty());
        let s = t.snap();
        assert!(s.paused.is_none() && (s.t - 41.0).abs() < 1e-6);
    }

    /// Leaving the page of a finished test is done with it: Test is a new
    /// one after (Chris, 29 Dec). One that's running goes on.
    #[test]
    fn leaving_a_finished_test_makes_way_for_a_new_one() {
        let mut t = T::new(false);
        t.go(Input::Page(true));
        t.go(Input::Start);
        t.frames(1003.0 + 20.0, 0.5);
        t.go(Input::Page(false));
        t.go(Input::Page(true));
        assert_eq!(t.snap().phase, Phase::Running);
        t.go(Input::Stop { cancel: false });
        assert_eq!(t.snap().phase, Phase::Done);
        t.go(Input::Page(false));
        t.go(Input::Page(true));
        assert_eq!(t.snap().phase, Phase::Ready);
        assert_eq!(t.store.results().len(), 1);
    }
}
