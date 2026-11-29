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
//! few seconds before ([`COUNTDOWN_S`]). Where the test is (level, shuttle,
//! time left in it, speed, distance) is worked out from the tables
//! (`crate::tables`) at each frame, and so are the cues: each shuttle's
//! start, each level's (two beeps), the end, and each whole second of the
//! countdown, each once, when the frame that passes it comes. One that
//! comes more than [`LATE_S`] late (the app was in the background) isn't
//! played.
//!
//! **In step with the watch.** The phone sends `beeptest-live` while the
//! Test page shows ([`Input::Page`], again every [`LIVE_REPEAT_S`]), and the
//! watch answers `live` events: while a test counts down or runs, one a
//! second with `t`, the seconds since its start when it was sent. The
//! phone puts the test's start at `received - t`, and keeps the earliest
//! such estimate for that test (its log's name `f`): the least delayed
//! message. Heart rate and GPS speed are shown as last heard, and blank
//! after [`READING_S`] without one. No `live` for [`LOST_S`] is "lost the
//! watch": the phone carries on by its own timeline without heart rate,
//! and picks up again when the watch is heard.
//!
//! - **Starting from the phone**: Start begins the countdown at once (the
//!   start [`COUNTDOWN_S`] from now) and sends `beeptest-start` to a watch
//!   whose last `state` had `live`. The watch's first `live` for a test
//!   (while waiting, any) moves the start to the watch's (a shift of the
//!   link's delay, during the countdown). No `live` with a test in
//!   [`JOIN_WAIT_S`] (no watch, an older watch app, the link down): the
//!   phone runs the test alone. A watch without `live` gets nothing, and
//!   the test runs alone at once.
//! - **A test the watch reports** while the phone runs none (ready, or
//!   showing a result) is shown: the phone follows it. One the phone runs
//!   alone is never taken over.
//! - **Stopping**: Stop & save or Cancel on the phone ends the phone's test
//!   at once and, in step with the watch, sends `beeptest-stop` (a Stop
//!   before the start is a Cancel). A `live` saying the followed test ended
//!   (`st` `idle` with its `f`) ends it on the phone. A test the phone
//!   stopped isn't followed again (the watch's `live` sent before it heard
//!   the stop can still come).
//! - **Results**: a test in step with the watch is saved by the watch, and
//!   reaches the phone through the sync; [`Finished::f`] names it. A test
//!   the phone ran alone is saved here ([`crate::store::Store::add_phone_result`]):
//!   a log in the watch's CSV format, a sample a second with no heart rate,
//!   named `beepphone.<start s>.csv`.
//!
//! The beeps play only while the app is on screen: the UI's frames drive
//! them ([`Input::Frame`] from `crate::ui::App::show` while a test is
//! active). Coming back from the background, the test is where it should
//! be, and the cues missed meanwhile aren't played.

use crate::link::{self, Ended, Live, LiveRun};
use crate::store::{Entry, Store, TestSettings, WatchState};
use crate::tables::{self, Boundary, Prog, Score};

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
/// The countdown of a test started on the phone, s.
pub const COUNTDOWN_S: f64 = link::COUNTDOWN as f64;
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
}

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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Start pressed: a test of the phone's settings.
    Start,
    /// Stop & save (`cancel` false) or Cancel (true).
    Stop { cancel: bool },
    /// "New test" on a finished one: back to ready.
    New,
    /// The Test page is showing (or not any more).
    Page(bool),
    /// A `live` event from the watch, received at the clock's time.
    Live(Live),
    /// The UI's frame, or the sync's tick: the cues, the waits, the end.
    Frame,
    /// The direct link to the watch connected (`true`) or dropped.
    Link(bool),
}

/// What the test says to do.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Out {
    /// Lines for the watch, in order.
    pub lines: Vec<String>,
    /// Cues to play now, in order.
    pub cues: Vec<Cue>,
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
}

/// Everything the Test page draws, at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub phase: Phase,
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
    /// Shuttles the level has.
    pub shuttles: u32,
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
    /// When done.
    pub result: Option<Finished>,
}

impl Snapshot {
    /// Counting down or running: the screen stays on, every frame is drawn
    /// and the cues play.
    pub fn active(&self) -> bool {
        matches!(self.phase, Phase::Countdown | Phase::Running)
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
    /// When `t` is 0, mono s.
    origin: f64,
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
    /// The cues up to this `t` are done.
    cue_t: f64,
    /// The wall clock at `t` 0, Unix ms (a test run alone is dated by it).
    wall_origin_ms: i64,
    boundaries: Vec<Boundary>,
}

impl Test {
    fn new(m: u32, p: Prog, gps: bool, origin: f64, with: With, now: Clock) -> Test {
        Test {
            m,
            p,
            gps,
            origin,
            countdown: COUNTDOWN_S,
            with,
            from_phone: false,
            anchored: false,
            heard: None,
            bpm: None,
            gs: None,
            cue_t: now.mono - origin,
            wall_origin_ms: now.wall_ms + ((origin - now.mono) * 1000.0).round() as i64,
            boundaries: tables::boundaries(m, p),
        }
    }

    fn t(&self, now: f64) -> f64 {
        now - self.origin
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
        }
        (self.m, self.p, self.gps) = (m, p, gps);
    }

    /// The cues from the last frame's `t` to `t` now, each once; those
    /// more than [`LATE_S`] late are passed over.
    fn cues(&mut self, now: f64, out: &mut Out) {
        let t = self.t(now);
        let from = self.cue_t;
        if t <= from {
            return;
        }
        let mut due = |at: f64, cue: Cue| {
            if at > from && at <= t && t - at <= LATE_S {
                out.cues.push(cue);
            }
        };
        for k in (1..=link::MAX_COUNTDOWN).rev() {
            due(-f64::from(k), Cue::Tick);
        }
        for b in &self.boundaries {
            if b.t > t {
                break;
            }
            let cue = match b {
                Boundary { level: 0, .. } => Cue::End,
                Boundary { first: true, .. } => Cue::Level,
                _ => Cue::Shuttle,
            };
            due(b.t, cue);
        }
        self.cue_t = t;
    }

    /// The result at `t`.
    fn finish(&self, t: f64, completed: bool, f: Option<String>, on_phone: bool) -> Finished {
        let (t, pos) = if completed {
            let pos = tables::position(self.m, 1e9, self.p);
            (pos.next_at, pos)
        } else {
            (t, tables::position(self.m, t, self.p))
        };
        Finished {
            m: self.m,
            p: self.p,
            score: tables::result(self.m, &pos, self.p),
            dist: pos.total * self.m,
            dur: t,
            f,
            on_phone,
            completed,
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
    /// The watch's tests that ended here, newest last.
    ended: Vec<String>,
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
        match input {
            Input::Start => self.start(watch, settings, now, &mut out),
            Input::Stop { cancel } => self.stop(store, cancel, watch, now, &mut out),
            Input::New => {
                if matches!(self.state, State::Done(_)) {
                    self.state = State::Ready;
                }
            }
            Input::Page(on) => {
                self.showing = on;
                if can_live(watch) {
                    out.lines.push(link::live_line(on));
                    self.live_sent = on.then_some(now.mono);
                }
            }
            Input::Live(live) => {
                self.heard = Some(now.mono);
                self.live(store, live, now, &mut out);
            }
            Input::Frame => {}
            Input::Link(up) => {
                if up {
                    // The watch forgot the page is showing when the link
                    // dropped: say it now.
                    if self.showing && can_live(watch) {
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
        self.frame(store, watch, now, &mut out);
        out
    }

    /// Every input ends here: the waits, the cues, the end of the test,
    /// and the repeat of `beeptest-live`.
    fn frame(&mut self, store: &Store, watch: &WatchState, now: Clock, out: &mut Out) {
        if self.showing
            && can_live(watch)
            && self
                .live_sent
                .is_none_or(|at| now.mono - at >= LIVE_REPEAT_S || now.mono < at)
        {
            out.lines.push(link::live_line(true));
            self.live_sent = Some(now.mono);
        }
        let State::Test(test) = &mut self.state else {
            return;
        };
        if let With::Joining { since } = test.with
            && now.mono - since >= JOIN_WAIT_S
        {
            log::info!("test: no answer from the watch: running alone");
            test.with = With::Alone;
        }
        test.cues(now.mono, out);
        let t = test.t(now.mono);
        if t >= tables::test_length(test.m, test.p) {
            self.end(store, t, true, out);
        }
    }

    fn start(&mut self, watch: &WatchState, settings: &TestSettings, now: Clock, out: &mut Out) {
        if self.active() {
            return;
        }
        let (m, p, gps) = (settings.m, settings.p, settings.gps);
        let with = if can_live(watch) {
            out.lines.push(link::start_line(m, p, gps, link::COUNTDOWN));
            With::Joining { since: now.mono }
        } else {
            With::Alone
        };
        let mut test = Test::new(m, p, gps, now.mono + COUNTDOWN_S, with, now);
        test.from_phone = true;
        // The first second of the countdown plays now.
        test.cue_t -= 1e-6;
        log::info!("test: start {m} m {p} ({:?})", test.with);
        self.state = State::Test(Box::new(test));
    }

    fn stop(&mut self, store: &Store, cancel: bool, watch: &WatchState, now: Clock, out: &mut Out) {
        let State::Test(test) = &self.state else {
            return;
        };
        let t = test.t(now.mono);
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
            With::Alone => {}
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

    fn live(&mut self, store: &Store, live: Live, now: Clock, out: &mut Out) {
        match live {
            Live::Run(r) => self.live_run(r, now),
            Live::Idle { f, end } => {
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
                let t = test.t(now.mono);
                let completed = t >= tables::test_length(test.m, test.p);
                let saved = match end {
                    Some(Ended::Saved) => true,
                    Some(Ended::Cancelled) => false,
                    // No test on the watch: the end went by unheard.
                    None => t >= 0.0,
                };
                if saved {
                    self.end(store, t, completed, out);
                } else {
                    log::info!("test: cancelled on the watch");
                    let f = followed.to_string();
                    self.remember(&f);
                    self.state = State::Ready;
                }
            }
        }
    }

    fn live_run(&mut self, r: LiveRun, now: Clock) {
        if self.ended.contains(&r.f) {
            return;
        }
        let estimate = now.mono - r.t;
        let follow = match &mut self.state {
            State::Test(test) => match &test.with {
                // Never taken over.
                With::Alone => return,
                With::Following { f } if *f == r.f => {
                    if estimate < test.origin {
                        test.origin = estimate;
                    }
                    false
                }
                With::Joining { .. } => {
                    // The watch's answer to Start: its timeline from now.
                    log::info!("test: in step with the watch's {} (t {})", r.f, r.t);
                    test.origin = estimate;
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
            let mut test = Test::new(
                r.m,
                r.p,
                r.gps,
                estimate,
                With::Following { f: r.f.clone() },
                now,
            );
            test.anchored = true;
            test.countdown = COUNTDOWN_S.max(-r.t);
            self.state = State::Test(Box::new(test));
        }
        let State::Test(test) = &mut self.state else {
            return;
        };
        test.set_course(r.m, r.p, r.gps);
        test.heard = Some(now.mono);
        test.bpm = Some((r.bpm, now.mono));
        test.gs = r.gs.map(|g| (g, now.mono));
    }

    /// What the Test page draws at `now` (mono s). `watch` and `settings`
    /// as for [`Run::handle`].
    pub fn snapshot(&self, now: f64, watch: &WatchState, settings: &TestSettings) -> Snapshot {
        let heard = self.heard.is_some_and(|h| now - h < LOST_S);
        let needs_update = watch.version.is_some() && !watch.live;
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
            watch: idle_line(WatchLine::InStep),
            m: settings.m,
            p: settings.p,
            gps: settings.gps,
            anchored: false,
            from_phone: false,
            t: 0.0,
            countdown: COUNTDOWN_S,
            level: 1,
            shuttle: 0,
            shuttles: tables::shuttles(settings.m, settings.p)[0],
            left: tables::shuttle_time(settings.m, 1, settings.p),
            dur: tables::shuttle_time(settings.m, 1, settings.p),
            speed: tables::speed(1, settings.p),
            dist: 0,
            total: 0,
            bpm: None,
            gps_speed: None,
            result: None,
        };
        match &self.state {
            State::Ready => s,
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
                    result: Some(done.clone()),
                    ..s
                }
            }
            State::Test(test) => {
                let t = test.t(now);
                let pos = tables::position(test.m, t, test.p);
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
                s.anchored = test.anchored;
                s.from_phone = test.from_phone;
                s.t = t;
                s.countdown = test.countdown;
                s.level = pos.level;
                s.shuttle = pos.shuttle;
                s.shuttles = tables::shuttles(test.m, test.p)[pos.level as usize - 1];
                if t < 0.0 {
                    s.left = -t;
                    s.dur = test.countdown;
                } else {
                    s.left = (pos.next_at - t).max(0.0);
                    s.dur = pos.next_at - pos.shuttle_start;
                }
                s.speed = tables::speed(pos.level, test.p);
                s.total = pos.total;
                s.dist = pos.total * test.m;
                let live = test.following().is_some();
                s.bpm = test
                    .bpm
                    .filter(|&(b, at)| live && b > 0 && recent(at))
                    .map(|(b, _)| b);
                s.gps_speed = test
                    .gs
                    .filter(|&(_, at)| live && test.gps && recent(at))
                    .map(|(g, _)| g);
                s
            }
        }
    }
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
/// level's start, as the watch writes, so exported laps line up), the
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
        let dist = (f64::from(pos.total) + f) * f64::from(m);
        s.push_str(&format!(
            "{},0,0,{},{},{}\n",
            to_fixed(t, 1),
            pos.level,
            pos.shuttle,
            to_fixed(dist, 1)
        ));
    };
    let end = done.dur.max(0.0);
    let levels: Vec<f64> = (2..=tables::LEVELS)
        .map(|l| tables::level_start(m, l, p))
        .filter(|&at| at < end)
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
    };
    (s, entry)
}

/// Keeps a test the phone ran alone; its log's name, or `None` if it
/// couldn't be written (logged).
fn save_alone(store: &Store, test: &Test, done: &Finished) -> Option<String> {
    let tz = -crate::watch_ble::utc_offset(test.wall_origin_ms.div_euclid(1000)) / 60;
    let (log, entry) = phone_log(test.m, test.p, test.wall_origin_ms, tz, done);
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
                settings: TestSettings::default(),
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
        Input::Live(Live::Run(LiveRun {
            f: F.into(),
            m: 20,
            p: Prog::STANDARD,
            gps: false,
            t,
            bpm,
            gs: None,
        }))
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
        // sending (the message took 0.3 s): the start moves 0.2 s later.
        t.now += 0.4;
        t.go(run_event(-2.9, 0));
        let s = t.snap();
        assert!(s.anchored);
        assert_eq!(s.watch, WatchLine::InStep);
        assert!((s.t - -2.9).abs() < 1e-9, "{}", s.t);
        // Later messages that took longer don't move it; one that took
        // less does.
        t.now += 1.0;
        t.go(run_event(-2.5, 0));
        assert!((t.snap().t - -1.9).abs() < 1e-9);
        t.now += 1.0;
        t.go(run_event(-0.85, 0));
        assert!((t.snap().t - -0.85).abs() < 1e-9);
        // Long after the join wait: still in step, not alone.
        t.frames(1005.0, 0.25);
        assert_eq!(t.snap().watch, WatchLine::InStep);
        assert_eq!(t.snap().phase, Phase::Running);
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

    #[test]
    fn the_phones_log_is_the_watchs_format() {
        let done = Finished {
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
        // A late live for it doesn't bring it back.
        t.go(run_event(96.5, 160));
        assert_eq!(t.snap().phase, Phase::Done);
        // The page goes: beeptest-live off.
        assert_eq!(t.go(Input::Page(false)).lines, [link::live_line(false)]);
        t.now += 10.0;
        assert!(t.go(Input::Frame).lines.is_empty());
    }

    #[test]
    fn stopping_from_the_phone_tells_the_watch() {
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 0.3;
        t.go(run_event(-2.8, 0));
        t.now += 20.0;
        let out = t.go(Input::Stop { cancel: false });
        assert_eq!(out.lines, [link::stop_line(false)]);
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
            [link::stop_line(true)]
        );
        assert_eq!(t.snap().phase, Phase::Ready);
        // Stop before the start, still waiting for the watch: a cancel.
        let mut t = T::new(true);
        t.go(Input::Start);
        t.now += 1.0;
        assert_eq!(
            t.go(Input::Stop { cancel: false }).lines,
            [link::stop_line(true)]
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
}
