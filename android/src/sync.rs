//! The sync engine: keeps the phone and the watch in step (the spec's "What
//! the phone does with it", and `docs/DEVELOPMENT.md`, "The watch link").
//!
//! It is pure: [`Engine::handle`] takes the store, an [`Input`] and the time,
//! updates the store, and returns the lines to send the watch
//! ([`Output::lines`]) and whether what the pages show changed
//! ([`Output::changed`]); [`Engine::progress`] says what it's doing. No JNI,
//! no threads, no clock of its own, so the tests drive it with made-up times
//! and the watch's own lines (`tests/fixtures/watch-lines.txt`).
//!
//! **How inputs get here.** `crate::platform::dispatch` holds the process's
//! one [`Engine`] and store, runs each input through [`Engine::handle`]
//! under one lock (inputs come from the UI thread, Android's main thread for
//! broadcasts, and the Bluetooth callbacks), sends the lines it returns
//! (Gadgetbridge or the direct link), and tells the UI. A watch event
//! needs no UI: Gadgetbridge's broadcast starts the app's process for
//! `WatchReceiver`, which opens the store (`crate::platform::open`), checks
//! the extras (`crate::link::parse_event`) and dispatches
//! [`Input::Watch`]; the answer (the next `get`, say) goes out at once.
//! Only the 10 s waits need the app open: [`Input::Tick`] comes from the UI,
//! about once a second.
//!
//! **A round.** Sync starts with a `beeptest-sync` line ([`Input::Opened`],
//! [`Input::SyncNow`], [`Input::LinkConnected`], or after a delete) carrying
//! the pending tombstones; the watch answers `state` (and says it unasked
//! too). Each `state` starts a round, dropping whatever the last one was
//! fetching (the watch's next `get` replaces its transfer anyway):
//!
//! 1. Save the watch's version, settings and running file
//!    ([`crate::store::WatchState`], `heard` now), and delete every result
//!    named in `del` ([`Store::deleted_on_watch`]). While a test runs
//!    (`run` isn't `""`) that's all: the watch would answer any `get` with
//!    `busy`, and it says `state` again when the test ends.
//!    If there are pending tombstones and this `state` isn't the answer to
//!    a `beeptest-sync` sent in answer to a `state` with all of them (it
//!    echoes that sync's `n`), that sync goes now, with a new `n`, and the
//!    round waits for its answer: a sync sent while no watch was connected
//!    was dropped, and a `state` the watch sends unasked (on connecting, or
//!    a test ending) says nothing about the deletes. The watch is there
//!    now, so this one reaches it, unless the link drops again (then the
//!    next `state` doesn't echo it, and the sync goes again). A watch app
//!    from before `n` sends `state` without one: from it, any `state`
//!    within [`ANSWER_WAIT_MS`] of such a sync is taken as its answer.
//! 2. If `hist` is [`Store::watch_history`]'s, the history fetched last is
//!    still the watch's: pending tombstones it doesn't list are done
//!    ([`Store::settle_unlisted`]). If it differs, `get`
//!    `beeptest.json` from 0 (unless `hist` says it's past
//!    [`crate::link::MAX_HISTORY`]: then it isn't fetched). It is kept in
//!    memory as it arrives and taken in ([`Store::merge_history`]) only
//!    when whole: pieces contiguous from 0, each CRC right, `logend`'s
//!    `len` what arrived, and the whole's [`crate::link::Hist`] equal to
//!    `state`'s (`len` `-1` is whole only when `hist` is `0:0`).
//!    Otherwise it is asked for again (the same at most [`TRIES`] times as
//!    a log), then given up on for the round, and the round goes on with
//!    the history fetched before.
//! 3. The logs, one at a time: the first name in
//!    [`crate::store::WatchHistory::listed`] that has a result on the phone
//!    without a complete log ([`crate::store::LogState`] `Partial` or
//!    `Missing`), and hasn't been given up on this round. `get` it from
//!    [`Store::part_len`]. A good piece (right `f`, `at` equal to the
//!    partial's size, CRC right) is appended; any other is dropped and the
//!    transfer marked broken. One that would take the log past
//!    [`crate::link::MAX_LOG`] refuses the log: it's marked as having none
//!    ([`Store::set_no_log`]), so it isn't fetched again. On `logend`,
//!    `len` equal to the partial's size finishes it ([`Store::finish_log`]),
//!    whatever came before (everything appended was checked, so the
//!    partial is the start of the watch's file); `None` marks it
//!    ([`Store::set_no_log`], or gives it up for the round if that can't be
//!    written); a `len` past the cap gives it up for the round; a `len`
//!    shorter than the partial drops the partial; otherwise (broken, or
//!    short) it is asked for again from the partial's size, at most
//!    [`TRIES`] times a file a round, then given up on for the round. So is a transfer from which nothing good has
//!    arrived for [`STALL_MS`] ([`Input::Tick`]). Then the next.
//! 4. Nothing left: the round is done, and if nothing was given up on, the
//!    phone has synced ([`crate::health::Link::Synced`]).
//!
//! `busy` ends the round (a test is running; the watch says `state` when it
//! ends). Everything needed to carry on is on disk (the partials, the
//! tombstones, the history last fetched), so a round cut short by the app
//! being killed carries on at the next `state`. What is only in memory (the
//! history arriving, the tries) starts again.
//!
//! Each event taken counts as hearing from the watch
//! ([`crate::health::Link::Watch`], written at most once a second).
//!
//! An update of the watch app (`crate::watch_app`) goes beside the engine,
//! not through it: while one is on its way, `crate::platform::dispatch`
//! doesn't send the lines the engine returns (and doesn't start a sync), so
//! no sync line lands between two of the update's, and it syncs once the
//! update ends.
//!
//! **The phone's test** (`crate::run`, the Test page) lives in the engine
//! too, so its lines (`beeptest-live`, `-start`, `-stop`) go out the same
//! way and are held back during an update like the sync's: [`Input::Test`]
//! (Start, Stop, the page showing, the UI's frames), the watch's `live`
//! events, the ticks and the direct link coming and going all reach it, and
//! [`Output::cues`] has the beeps to play, [`Output::say`] what to say of
//! each new level. [`Engine::test`] is what the page draws.
//!
//! **The test settings** ([`crate::store::TestSettings`]: course, speeds,
//! GPS speed, Beep on the phone) are the phone's, set on its Settings page
//! ([`Input::SetTest`]; Test ring levels with [`Input::SetRing`] and
//! Police role levels on the rings with [`Input::SetRoles`], Rounder test
//! buttons with [`Input::SetRound`], its bell with
//! [`Input::SetBell`] and Say at each new level with [`Input::SetSay`], the
//! phone's alone, as Beep on the phone is), and the watch's: a change goes
//! to the watch at once
//! with `beeptest-set`, and stays *pending* ([`crate::store::Pending`]) until
//! a `state` says the watch has it, so one made while the watch is away
//! goes when it's back (each `state` sends what's still pending, at most
//! [`SET_TRIES`] times for one change before the watch's own is taken: a
//! watch that won't take it). A `state` with a setting that isn't pending
//! is a change made on the watch, or what it had: it becomes the phone's;
//! one that differs from the watch's last `state` while the phone's change
//! is pending is a change made on the watch since, and the later change
//! wins: the watch's. A course other than 20 or 15 and custom speeds go only
//! to a watch whose last `state` had `live` (an older one can't run them);
//! they stay pending until it has.
//!
//! **Edited scores** ([`Input::Edit`], from a result's page) are the
//! phone's, kept in the store beside the recorded score
//! ([`Store::edit`]), and pending for the watch until its history shows
//! them. A watch whose `state` says `edit` (0.0.11) is sent each pending
//! one (`beeptest-edit`, the score or none) at once, then a
//! `beeptest-sync` with an `n` of its own, as for the deletes: the
//! `state` that echoes it says the watch has had them, and the history is
//! fetched (even when its `hist` hasn't changed: an edit the watch had
//! already leaves it as it was), which settles them
//! ([`Store::merge_history_edited`]). Any other `state` from such a watch
//! sends them again the same way, so one made while the watch was away,
//! or on a watch that couldn't take it then (it's updated since), goes
//! when it's next heard. An older watch is sent none: they stay on the
//! phone, pending. Results the phone ran alone are never sent.

use crate::health;
use crate::link::{self, HISTORY, Hist, MAX_HISTORY, MAX_LOG, Piece, State, WatchEvent};
use crate::run::{self, Clock, Cue, Run};
use crate::store::{LogState, Pending, RingLevels, Say, Store, TestSettings, WatchState};
use crate::tables::{self, Prog, Score};
use std::collections::BTreeMap;

/// How long to wait for the watch's `state` after a `beeptest-sync` before
/// saying it isn't answering, ms.
pub const ANSWER_WAIT_MS: i64 = 10_000;
/// How long a transfer may go without a piece (while the app is open)
/// before it is asked for again, ms.
pub const STALL_MS: i64 = 10_000;
/// How many times a file is asked for again in a round before it is given
/// up on until the next.
pub const TRIES: u32 = 3;
/// How many times one change of the test settings goes to the watch with
/// no `state` saying it has it, before the watch's own is taken.
pub const SET_TRIES: u32 = 3;
/// How many unanswered syncs sent in answer to a `state` are remembered:
/// an answer to any of them counts (each can be on its way while the next
/// goes).
const CONFIRMS: usize = 8;

/// What happened, for the engine.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// The app opened or came back to the front: sync.
    Opened,
    /// The user pressed Sync watch.
    SyncNow,
    /// The direct link is up (after its Ctrl-C and clock lines): sync.
    LinkConnected,
    /// An event from the watch, checked.
    Watch(WatchEvent),
    /// About a second has gone by with the app open: the waits
    /// ([`ANSWER_WAIT_MS`], [`STALL_MS`]) are checked. Usually nothing. A
    /// wait that started after `now` (the clock was set back) starts now.
    Tick,
    /// The user deleted result `f` (after confirming): it goes from the
    /// phone ([`Store::delete`]) and a `beeptest-sync` asks the watch to
    /// delete it too. If its log was being fetched, the round ends there
    /// (the watch's answer starts the next).
    Delete(String),
    /// The user changed the watch's course, GPS setting or speed
    /// progression on the Watch page: [`Input::SetTest`] without the beep.
    /// The page shows the watch's own settings once its `state` answers.
    SetWatch {
        m: Option<u32>,
        gps: Option<bool>,
        p: Option<Prog>,
    },
    /// The user changed the test settings (Settings' "Beep test"): saved as
    /// the phone's, and those for the watch sent it with `beeptest-set`
    /// (pending until it says it has them; see the module's docs). Each is
    /// left alone when `None`, and so is a course that isn't one
    /// ([`crate::tables::is_course`]) or a progression that isn't valid.
    SetTest {
        m: Option<u32>,
        p: Option<Prog>,
        gps: Option<bool>,
        beep: Option<bool>,
    },
    /// The user changed Settings' "Test ring levels": saved with
    /// the test settings, the phone's alone (nothing goes to the watch).
    SetRing(RingLevels),
    /// The user turned Settings' "Police role levels on the rings" on or off:
    /// saved with the test settings, the phone's alone (nothing goes to
    /// the watch).
    SetRoles(bool),
    /// The user turned Settings' "Bell at each target and new PB" on or off:
    /// saved with the test settings, the phone's alone (nothing goes to
    /// the watch).
    SetBell(bool),
    /// The user turned Technical settings' "Rounder test buttons" on or
    /// off: saved with the test settings, the phone's alone (nothing goes
    /// to the watch).
    SetRound(bool),
    /// The user added, changed or deleted one of their own targets in the
    /// Levels pop-up: all of them, as they are now (`crate::targets`),
    /// saved with the test settings, the phone's alone (nothing goes to
    /// the watch).
    SetTargets(Vec<crate::targets::Target>),
    /// The user turned one of Settings' "Say at each new level" switches
    /// on or off (all three, as they are now): saved with the test
    /// settings, the phone's alone (nothing goes to the watch).
    SetSay(Say),
    /// The user chose Settings' Auto stop (0 off, 1 to
    /// [`link::MAX_MISS`] beeps missed in a row): saved with the test
    /// settings and sent to the watch, whose turn detection does it
    /// (pending until it says it has it, as the course; kept pending for a
    /// watch app without it, which gets it once it's updated).
    SetMiss(u8),
    /// The user turned Settings' Treadmill on or off, or one of its
    /// options (the whole setting, `link::TM_*` added up): saved with the test
    /// settings and sent to the watch (pending as Auto stop, and kept
    /// pending for a watch app without it).
    SetTreadmill(u32),
    /// The user changed how Auto stop counts: late beeps in the whole test
    /// (`mt`), warnings only (`mw`). Saved and sent as Auto stop is.
    SetLate { mt: bool, mw: bool },
    /// The user set the countdown before a test (1 to
    /// [`link::MAX_COUNTDOWN`] s). Saved and sent as Auto stop is.
    SetCountdown(u32),
    /// For the phone's test (`crate::run`): Start, Stop, the Test page
    /// showing, a frame.
    Test(run::Input),
    /// The direct link dropped: the test in step with the watch is lost at
    /// once.
    LinkLost,
    /// The user edited result `f`'s score (its page's Edit, Done): to
    /// `score`, or with `None` back to the recorded one ([`Store::edit`]);
    /// sent to a watch that takes it (see the module's docs). A score its
    /// test can't have, or a result that isn't there, changes nothing.
    Edit { f: String, score: Option<Score> },
    /// The user typed a note on result `f`'s page ([`Store::set_note`]; an
    /// empty one takes it off). The phone's alone: nothing goes to the
    /// watch.
    Note { f: String, note: String },
}

/// What [`Engine::handle`] says to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Output {
    /// Lines for the watch, in order (`crate::link`'s, each ending `\n`).
    pub lines: Vec<String>,
    /// The test's cues to play now, in order: those the test settings let
    /// play ([`Cue::plays`], which `crate::platform::dispatch` checks: the
    /// beeps with Beep on the phone, the targets' and personal best's bell
    /// with Bell at each target and new PB).
    pub cues: Vec<Cue>,
    /// What to say now, after the cues: each level begun (as Say at each
    /// new level has it: `crate::platform::dispatch` words it).
    pub say: Vec<run::NewLevel>,
    /// The targets completed and the personal best passed now, one with
    /// each bell ([`run::Out::reached`]): said before [`Output::say`] with
    /// Say each target and new PB.
    pub reached: Vec<run::Reached>,
    /// What to say now of interval training ([`run::prompts`]), last.
    pub coach: Vec<run::Coach>,
    /// Whether the store changed in a way the pages show (results, logs,
    /// the watch's state): the UI reloads. [`Engine::progress`] may change
    /// without it.
    pub changed: bool,
}

/// What the sync is doing, for the Results and Watch pages.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Progress {
    /// Nothing asked since the process started.
    #[default]
    Idle,
    /// A `beeptest-sync` went at `since_ms`; waiting for `state`.
    Asking { since_ms: i64 },
    /// No `state` came within [`ANSWER_WAIT_MS`] of asking.
    NoAnswer,
    /// Fetching the watch's history: `got` bytes so far.
    History { got: u64 },
    /// Fetching log `n` of the `of` the round needs (counting from 1): `f`,
    /// with `got` bytes of it here.
    Logs {
        n: usize,
        of: usize,
        f: String,
        got: u64,
    },
    /// A test is running on the watch: its logs wait until it ends.
    Busy,
    /// The round finished at `at_ms`; `failed` names the logs given up on
    /// in it (empty when everything the watch lists is here), and
    /// `beeptest.json` if the history was.
    Done { at_ms: i64, failed: Vec<String> },
}

impl Progress {
    /// Whether a sync is under way (asking, or fetching).
    pub fn active(&self) -> bool {
        matches!(
            self,
            Progress::Asking { .. } | Progress::History { .. } | Progress::Logs { .. }
        )
    }

    /// What the pages say: "Asking the watch...", "The watch isn't
    /// answering", "Fetching the results...", "Fetching 2 of 3 logs..."
    /// ("Fetching the log..." when there's one), "A test is running on the
    /// watch", "Up to date", "Couldn't fetch 1 log" (or "Couldn't fetch the
    /// results" when the history was given up on), or "" for
    /// [`Progress::Idle`].
    pub fn words(&self) -> String {
        match self {
            Progress::Idle => String::new(),
            Progress::Asking { .. } => "Asking the watch...".into(),
            Progress::NoAnswer => "The watch isn't answering".into(),
            Progress::History { .. } => "Fetching the results...".into(),
            Progress::Logs { of: 1, .. } => "Fetching the log...".into(),
            Progress::Logs { n, of, .. } => format!("Fetching {n} of {of} logs..."),
            Progress::Busy => "A test is running on the watch".into(),
            Progress::Done { failed, .. } if failed.is_empty() => "Up to date".into(),
            Progress::Done { failed, .. } if failed.iter().any(|f| f == HISTORY) => {
                "Couldn't fetch the results".into()
            }
            Progress::Done { failed, .. } => format!(
                "Couldn't fetch {} log{}",
                failed.len(),
                if failed.len() == 1 { "" } else { "s" }
            ),
        }
    }
}

/// The engine's state between inputs: only what a round needs in memory.
#[derive(Debug, Default)]
pub struct Engine {
    progress: Progress,
    /// The file being fetched and how it's going.
    transfer: Option<Transfer>,
    /// The `state` the round started from; `None` between rounds.
    state: Option<State>,
    /// Times each file was asked for again this round.
    tries: BTreeMap<String, u32>,
    /// Files given up on this round.
    failed: Vec<String>,
    /// Logs finished this round, for "n of".
    fetched: usize,
    /// When the last `beeptest-sync` went, until a `state` answers it.
    asked_ms: Option<i64>,
    /// The `beeptest-sync`s sent in answer to a `state` and not answered
    /// yet, newest last, at most [`CONFIRMS`]: a `state` echoing one's `n`
    /// is its answer, and the watch has had the deletes it carried.
    confirms: Vec<Confirm>,
    /// The last `n` given (Unix ms, or one past the last), so each is new.
    last_n: i64,
    /// The pending deletes the watch has had by this round's `state`: the
    /// only ones its history can settle (one made on the phone since isn't
    /// known to the watch yet).
    asked: Vec<String>,
    /// The second last written as hearing from the watch.
    heard_s: Option<i64>,
    /// The phone's test.
    run: Run,
    /// The watch's state and the test settings as last read or written
    /// here (the engine is their only writer), for the frames.
    cache: Option<(WatchState, TestSettings)>,
    /// Times the pending test settings went to the watch since they were
    /// changed.
    set_tries: u32,
    /// The test settings sent to the watch while they were pending, as
    /// sent: a `state` saying one of them answers a line of the phone's
    /// (two quick taps of a switch: the first one's answer comes after the
    /// second), not a change made on the watch.
    sent: Sent,
    /// The time of the input being handled (Unix ms).
    now_ms: i64,
    /// The `sn` of each `beeptest-set` sent to a watch that says `sn`
    /// ([`link::tagged`]; Unix ms, or one past the last, so each is new
    /// and they go up) with the settings it carried ([`Flying`]'s bits),
    /// the last [`MAX_SNS`]: a `state` saying one of them has that line in
    /// it, and none of the phone's earlier lines is still on its way (they
    /// arrive in the order sent, or not at all).
    sns: Vec<(i64, u8)>,
    /// The pending settings whose value as it is now went to the watch in
    /// a line with an `sn` (not one the watch couldn't take, or pending
    /// since before the app started), and the first such `sn`: every line
    /// with that setting from this `sn` on carries the phone's value as it
    /// is now.
    flying: Flying,
    /// A round finished during this input (the test hears of it:
    /// `run::Input::Synced`).
    round_done: bool,
}

/// The bits of a `beeptest-set` line with a course, GPS, speeds.
fn bits(m: bool, gps: bool, p: bool) -> u8 {
    (if m { M } else { 0 }) | (if gps { GPS } else { 0 }) | (if p { P } else { 0 })
}

/// How many of the phone's own `sn`s are remembered ([`Engine::sns`]).
const MAX_SNS: usize = 64;

/// [`Engine::flying`]: for each setting, the `sn` of the first line that
/// carried the phone's value as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Flying {
    m: Option<i64>,
    p: Option<i64>,
    gps: Option<i64>,
    miss: Option<i64>,
    tm: Option<i64>,
    late: Option<i64>,
    cd: Option<i64>,
}

/// The settings' bits in [`Engine::sns`].
const M: u8 = 1;
const P: u8 = 2;
const GPS: u8 = 4;
const MISS: u8 = 8;
const TM: u8 = 16;
const LATE: u8 = 32;
const CD: u8 = 64;

/// How a `state` bears on a pending setting, by the `sn` it says
/// ([`link::State::sn`]).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Answer {
    /// A watch app that doesn't say `sn`: by the values alone.
    Untagged,
    /// The phone's value as it is now never went in a line with an `sn`:
    /// by the values too, with nothing of the phone's on its way.
    Unsent,
    /// It says the `sn` of a line of the phone's that carried this
    /// setting as it is now: what the watch says is after the phone's
    /// change (the same, or changed on the watch since, or a value it
    /// refused), and stands.
    Taken,
    /// It says the `sn` of a later line of the phone's, one without this
    /// setting: this setting's line is in too, or was lost. The same
    /// value settles it; another has the phone's go again.
    Passed,
    /// It has taken a `beeptest-set` since its last `state`, from before
    /// this setting went (or another phone's): the line may be on its
    /// way, and what the watch says is from before it. The phone's
    /// stands, and waits.
    OnItsWay,
    /// The same `sn` as its last `state`: the line didn't reach it, or
    /// this `state` crossed it. A change there since its last `state` is
    /// the watch's; else the phone's goes again, with a new `sn`.
    NotTaken,
}

/// What went to the watch of each pending test setting
/// ([`Engine::sent`]), forgotten once it's no longer pending.
#[derive(Debug, Default)]
struct Sent {
    m: Vec<u32>,
    p: Vec<Prog>,
    gps: Vec<bool>,
    miss: Vec<u8>,
    tm: Vec<u32>,
    late: Vec<(bool, bool)>,
    cd: Vec<u32>,
}

/// Notes `v` as sent, once.
fn note<V: PartialEq>(sent: &mut Vec<V>, v: V) {
    if !sent.contains(&v) {
        sent.push(v);
    }
}

impl Sent {
    /// Each setting in a `beeptest-set` (`set_line`'s).
    fn set(&mut self, m: Option<u32>, gps: Option<bool>, p: Option<Prog>) {
        m.into_iter().for_each(|m| note(&mut self.m, m));
        gps.into_iter().for_each(|g| note(&mut self.gps, g));
        p.into_iter().for_each(|p| note(&mut self.p, p));
    }

    /// Forgets what's no longer `pending`.
    fn settled(&mut self, pending: Pending) {
        if !pending.m {
            self.m.clear();
        }
        if !pending.p {
            self.p.clear();
        }
        if !pending.gps {
            self.gps.clear();
        }
        if !pending.miss {
            self.miss.clear();
        }
        if !pending.tm {
            self.tm.clear();
        }
        if !pending.late {
            self.late.clear();
        }
        if !pending.cd {
            self.cd.clear();
        }
    }
}

/// A `beeptest-sync` sent in answer to a `state`, waiting for the `state`
/// that answers it.
#[derive(Debug)]
struct Confirm {
    n: String,
    /// The pending deletes it carried.
    names: Vec<String>,
    /// The pending edits that went before it.
    edits: Vec<(String, Option<Score>)>,
    /// When it went, ms.
    at: i64,
}

#[derive(Debug)]
struct Transfer {
    f: String,
    /// A bad or out-of-place piece came.
    broken: bool,
    /// When it was asked for, or a good piece last came, ms.
    last_ms: i64,
    /// The history so far, while `f` is `beeptest.json`.
    history: Vec<u8>,
}

impl Transfer {
    fn new(f: &str, now_ms: i64) -> Transfer {
        Transfer {
            f: f.to_string(),
            broken: false,
            last_ms: now_ms,
            history: Vec::new(),
        }
    }
}

/// Whether a watch (`live`: its last `state` had the live link) can take
/// course `m`: 20 or 15 any watch can, others need the live link.
fn course_ok(m: u32, live: bool) -> bool {
    live || tables::COURSES.contains(&m)
}

/// Settings' "Police role levels on the rings" goes on when the UK police
/// test is chosen (`set`'s speeds, which were `was`), on the phone or on
/// the watch; choosing another leaves it as it is.
fn police_turns_roles_on(was: Prog, set: &mut TestSettings) {
    if set.p.is_police() && !was.is_police() {
        set.roles = true;
    }
}

/// Whether a watch can take progression `p`: one of the first three
/// presets any can (one without the Speeds setting ignores it), custom
/// speeds need the live link, a preset past those needs the watch to have
/// it (`presets`, [`State::presets`]: the police test from 0.0.8, 8.5, 9.0,
/// 9.5... from 0.0.9), a custom table needs it to say `table` (0.0.10), and
/// alternating levels `alt` (0.0.27), and `altmax` for a step back longer
/// than its level (0.0.32), and interval training `iv` (0.0.37).
/// What it can't take stays pending, on the phone alone.
fn prog_ok(p: Prog, can: tables::Can) -> bool {
    match p {
        Prog::Preset(i) if i >= tables::CLASSIC_PRESETS => i < can.presets,
        Prog::Table(_) => can.table,
        Prog::Intervals(_) => can.iv,
        Prog::Alternating(_) => p.alt().is_some_and(|a| a.pct <= can.alt) && prog_ok(p.base(), can),
        _ => can.live || !p.is_custom(),
    }
}

/// Logs a store error; the round goes on as the caller decides.
fn warn(what: &str, f: &str, e: &std::io::Error) {
    log::warn!("sync: can't {what} {f}: {e}");
}

impl Engine {
    pub fn new() -> Engine {
        Engine::default()
    }

    /// Runs `input` at `now_ms` (Unix ms), the monotonic clock taken as the
    /// same: [`Engine::handle_at`].
    pub fn handle(&mut self, store: &Store, input: Input, now_ms: i64) -> Output {
        self.handle_at(
            store,
            input,
            Clock {
                mono: now_ms as f64 / 1000.0,
                wall_ms: now_ms,
            },
        )
    }

    /// Runs `input` at `now` (the wall clock for the sync, the monotonic
    /// one for the test): updates `store` and says what to send. Store
    /// errors (a full disk) are logged and leave the round where it was;
    /// they never panic.
    pub fn handle_at(&mut self, store: &Store, input: Input, now: Clock) -> Output {
        let now_ms = now.wall_ms;
        self.now_ms = now_ms;
        let mut out = Output::default();
        match input {
            // (Every frame: the settings as the last input that changed
            // them left them.)
            Input::Test(t @ (run::Input::Frame | run::Input::Motion(_))) => {
                let (watch, settings) = self.cached(store);
                self.test(store, t, &watch, &settings, now, &mut out);
                return out;
            }
            Input::Test(t) => self.test_fresh(store, t, now, &mut out),
            Input::LinkLost => self.test_fresh(store, run::Input::Link(false), now, &mut out),
            Input::SetTest { m, p, gps, beep } => self.set_test(store, m, p, gps, beep, &mut out),
            Input::SetRing(ring) => self.set_ring(store, ring, &mut out),
            Input::SetRoles(on) => self.set_roles(store, on, &mut out),
            Input::SetBell(on) => self.set_bell(store, on, &mut out),
            Input::SetRound(on) => self.set_round(store, on, &mut out),
            Input::SetTargets(t) => self.set_targets(store, t, &mut out),
            Input::SetSay(say) => self.set_say(store, say, &mut out),
            Input::SetMiss(miss) => self.set_miss(store, miss, &mut out),
            Input::SetTreadmill(tm) => self.set_tm(store, tm, &mut out),
            Input::SetLate { mt, mw } => self.set_late(store, mt, mw, &mut out),
            Input::SetCountdown(cd) => self.set_cd(store, cd, &mut out),
            Input::Opened | Input::SyncNow => self.ask(store, now_ms, &mut out),
            Input::LinkConnected => {
                self.ask(store, now_ms, &mut out);
                self.test_fresh(store, run::Input::Link(true), now, &mut out);
            }
            Input::Delete(f) => {
                match store.delete(&f) {
                    Ok(true) => out.changed = true,
                    Ok(false) => {}
                    Err(e) => warn("delete", &f, &e),
                }
                if self.transfer.as_ref().is_some_and(|t| t.f == f) {
                    // The log being fetched: the round ends here, and the
                    // watch's answer to the sync starts the next.
                    self.transfer = None;
                    self.state = None;
                }
                self.ask(store, now_ms, &mut out);
            }
            Input::SetWatch { m, gps, p } => self.set_test(store, m, p, gps, None, &mut out),
            Input::Edit { f, score } => {
                match store.edit(&f, score) {
                    Ok(true) => out.changed = true,
                    Ok(false) => {}
                    Err(e) => warn("edit", &f, &e),
                }
                // (Nothing for a test the phone ran alone, nor for no change
                // to one that's on the watch already, nor to a watch that
                // can't take edits.)
                if store.watch_state().edit {
                    let edits = store.pending_edits();
                    if !edits.is_empty() {
                        self.send_pending(store, edits, now_ms, &mut out);
                    }
                }
            }
            Input::Note { f, note } => match store.set_note(&f, &note) {
                Ok(changed) => out.changed = changed,
                Err(e) => warn("note", &f, &e),
            },
            Input::Tick => {
                self.tick(store, now_ms, &mut out);
                self.test_fresh(store, run::Input::Frame, now, &mut out);
            }
            Input::Watch(event) => {
                self.heard(store, now_ms);
                match event {
                    WatchEvent::State(s) => {
                        // A test followed that the watch no longer runs
                        // (before the round this starts, which may settle
                        // it).
                        self.test_fresh(store, run::Input::WatchRun(s.run.clone()), now, &mut out);
                        self.on_state(store, s, now_ms, &mut out);
                        // Whether it has the live link, for the test.
                        self.cache = None;
                    }
                    WatchEvent::Live(l) => {
                        self.test_fresh(store, run::Input::Live(l), now, &mut out)
                    }
                    WatchEvent::Log(p) => self.on_piece(store, p, now_ms, &mut out),
                    WatchEvent::LogEnd { f, len } => self.on_end(store, &f, len, now_ms, &mut out),
                    WatchEvent::Busy { f } => {
                        if self.transfer.as_ref().is_some_and(|t| t.f == f) {
                            self.transfer = None;
                            self.state = None;
                            self.progress = Progress::Busy;
                        }
                    }
                    // The end of an update of the watch app: that's
                    // `crate::watch_app`'s (`crate::platform::dispatch`
                    // hands it there); here it's only hearing from the
                    // watch.
                    WatchEvent::Updated(_) => {}
                }
            }
        }
        if std::mem::take(&mut self.round_done)
            && matches!(&self.progress, Progress::Done { failed, .. } if !failed.iter().any(|f| f == HISTORY))
        {
            self.test_fresh(store, run::Input::Synced, now, &mut out);
        }
        out
    }

    /// What the sync is doing.
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// The phone's test at `now_mono` (the monotonic clock, s), for the Test
    /// page: [`crate::run::Run::snapshot`].
    pub fn test_snapshot(
        &self,
        now_mono: f64,
        watch: &WatchState,
        settings: &TestSettings,
    ) -> run::Snapshot {
        self.run.snapshot(now_mono, watch, settings)
    }

    /// A test is counting down or running.
    pub fn test_active(&self) -> bool {
        self.run.active()
    }

    /// The test wants the phone's sensors' readings
    /// ([`run::Run::wants_motion`]).
    pub fn wants_motion(&self) -> bool {
        self.run.wants_motion()
    }

    fn cached(&mut self, store: &Store) -> (WatchState, TestSettings) {
        self.cache
            .get_or_insert_with(|| (store.watch_state(), store.test_settings()))
            .clone()
    }

    /// Runs a test input with what the store says now.
    fn test_fresh(&mut self, store: &Store, input: run::Input, now: Clock, out: &mut Output) {
        self.cache = None;
        let (watch, settings) = self.cached(store);
        self.test(store, input, &watch, &settings, now, out);
    }

    fn test(
        &mut self,
        store: &Store,
        input: run::Input,
        watch: &WatchState,
        settings: &TestSettings,
        now: Clock,
        out: &mut Output,
    ) {
        let o = self.run.handle(store, input, watch, settings, now);
        out.lines.extend(o.lines);
        out.cues.extend(o.cues);
        out.say.extend(o.say);
        out.reached.extend(o.reached);
        out.coach.extend(o.coach);
        out.changed |= o.changed;
    }

    /// Sends a `beeptest-set` line; to a watch that says `sn` (`named`),
    /// with a new one ([`link::tagged`]), which it gives.
    fn push_set(&mut self, named: bool, has: u8, line: String, out: &mut Output) -> Option<i64> {
        if !named {
            out.lines.push(line);
            return None;
        }
        let sn = self.now_ms.max(self.sns.last().map_or(0, |n| n.0 + 1));
        out.lines.push(link::tagged(&line, &sn.to_string()));
        self.sns.push((sn, has));
        if self.sns.len() > MAX_SNS {
            self.sns.remove(0);
        }
        Some(sn)
    }

    /// A change of the test settings ([`Input::SetTest`]): saved, and sent
    /// to the watch where it can take it. The police test is on 15 m: it
    /// sets the course to 15 m too, and a course other than 15 m on its own
    /// (as the watch's Course does) goes back to the standard speeds.
    fn set_test(
        &mut self,
        store: &Store,
        m: Option<u32>,
        p: Option<Prog>,
        gps: Option<bool>,
        beep: Option<bool>,
        out: &mut Output,
    ) {
        let mut m = m.filter(|m| tables::is_course(*m));
        let mut p = p.filter(|p| p.is_valid());
        let (mut set, mut pending) = store.test_settings_pending();
        let was = set.p;
        let watch = store.watch_state();
        match (m, p) {
            (_, Some(q)) if q.is_police() => m = Some(tables::POLICE_COURSE),
            (Some(c), None) if set.p.is_police() && c != tables::POLICE_COURSE => {
                p = Some(Prog::STANDARD.with_alt(set.p.alt()));
            }
            _ => {}
        }
        if let Some(m) = m {
            set.m = m;
            pending.m = true;
        }
        if let Some(p) = p {
            set.p = p;
            pending.p = true;
        }
        if let Some(gps) = gps {
            set.gps = gps;
            pending.gps = true;
        }
        if let Some(beep) = beep {
            set.beep = beep;
        }
        if m.is_none() && p.is_none() && gps.is_none() && beep.is_none() {
            return;
        }
        police_turns_roles_on(was, &mut set);
        self.set_tries = 0;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
        let line = (
            m.filter(|m| course_ok(*m, watch.live)),
            gps,
            p.filter(|p| prog_ok(*p, watch.can())),
        );
        let mut sn = None;
        if line != (None, None, None) {
            let named = watch.sn.is_some();
            let has = bits(line.0.is_some(), line.1.is_some(), line.2.is_some());
            sn = self.push_set(named, has, link::set_line(line.0, line.1, line.2), out);
            self.sent.set(line.0, line.1, line.2);
            self.set_tries = 1;
        }
        // What went (or didn't) of each one changed.
        if m.is_some() {
            self.flying.m = sn.filter(|_| line.0.is_some());
        }
        if p.is_some() {
            self.flying.p = sn.filter(|_| line.2.is_some());
        }
        if gps.is_some() {
            self.flying.gps = sn;
        }
    }

    /// Test ring levels ([`Input::SetRing`]): saved, with what's
    /// pending for the watch as it was.
    fn set_ring(&mut self, store: &Store, ring: RingLevels, out: &mut Output) {
        let (mut set, pending) = store.test_settings_pending();
        if set.ring == ring {
            return;
        }
        set.ring = ring;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
    }

    /// Police role levels on the rings ([`Input::SetRoles`]): saved, with what's
    /// pending for the watch as it was.
    fn set_roles(&mut self, store: &Store, roles: bool, out: &mut Output) {
        let (mut set, pending) = store.test_settings_pending();
        if set.roles == roles {
            return;
        }
        set.roles = roles;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
    }

    /// The bell at each role's level ([`Input::SetBell`]): saved, with
    /// what's pending for the watch as it was.
    fn set_bell(&mut self, store: &Store, bell: bool, out: &mut Output) {
        let (mut set, pending) = store.test_settings_pending();
        if set.bell == bell {
            return;
        }
        set.bell = bell;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
    }

    /// Rounder test buttons ([`Input::SetRound`]): saved, with
    /// what's pending for the watch as it was.
    fn set_round(&mut self, store: &Store, round: bool, out: &mut Output) {
        let (mut set, pending) = store.test_settings_pending();
        if set.round == round {
            return;
        }
        set.round = round;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
    }

    /// The runner's own targets ([`Input::SetTargets`]): saved, in order,
    /// with what's pending for the watch as it was.
    fn set_targets(
        &mut self,
        store: &Store,
        targets: Vec<crate::targets::Target>,
        out: &mut Output,
    ) {
        let (mut set, pending) = store.test_settings_pending();
        let targets = crate::targets::sorted(targets);
        if set.targets == targets {
            return;
        }
        set.targets = targets;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
    }

    /// What's said at each new level ([`Input::SetSay`]): saved, with
    /// what's pending for the watch as it was.
    fn set_say(&mut self, store: &Store, say: Say, out: &mut Output) {
        let (mut set, pending) = store.test_settings_pending();
        if set.say == say {
            return;
        }
        set.say = say;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
    }

    /// Auto stop ([`Input::SetMiss`]): saved and pending, and sent to a
    /// watch that has it.
    fn set_miss(&mut self, store: &Store, miss: u8, out: &mut Output) {
        let (mut set, mut pending) = store.test_settings_pending();
        let miss = miss.min(link::MAX_MISS);
        if set.miss == miss && !pending.miss {
            return;
        }
        set.miss = miss;
        pending.miss = true;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
        let watch = store.watch_state();
        self.flying.miss = None;
        if watch.miss.is_some() {
            self.flying.miss = self.push_set(watch.sn.is_some(), MISS, link::miss_line(miss), out);
            note(&mut self.sent.miss, miss);
            self.set_tries = 1;
        }
    }

    /// How Auto stop counts ([`Input::SetLate`]): saved and pending, and
    /// sent to a watch that has it.
    fn set_late(&mut self, store: &Store, mt: bool, mw: bool, out: &mut Output) {
        let (mut set, mut pending) = store.test_settings_pending();
        if (set.mt, set.mw) == (mt, mw) && !pending.late {
            return;
        }
        (set.mt, set.mw) = (mt, mw);
        pending.late = true;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
        let w = store.watch_state();
        self.flying.late = None;
        if w.mt.is_some() && w.mw.is_some() {
            self.flying.late = self.push_set(w.sn.is_some(), LATE, link::late_line(mt, mw), out);
            note(&mut self.sent.late, (mt, mw));
            self.set_tries = 1;
        }
    }

    /// The countdown ([`Input::SetCountdown`]): saved and pending, and
    /// sent to a watch that has it.
    fn set_cd(&mut self, store: &Store, cd: u32, out: &mut Output) {
        let (mut set, mut pending) = store.test_settings_pending();
        let cd = cd.clamp(1, link::MAX_COUNTDOWN);
        if set.cd == cd && !pending.cd {
            return;
        }
        set.cd = cd;
        pending.cd = true;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
        let watch = store.watch_state();
        self.flying.cd = None;
        if watch.cd.is_some() {
            self.flying.cd = self.push_set(watch.sn.is_some(), CD, link::cd_line(cd), out);
            note(&mut self.sent.cd, cd);
            self.set_tries = 1;
        }
    }

    /// Treadmill mode ([`Input::SetTreadmill`]): saved and pending, and
    /// sent to a watch that has it.
    fn set_tm(&mut self, store: &Store, tm: u32, out: &mut Output) {
        let (mut set, mut pending) = store.test_settings_pending();
        if !link::tm_ok(tm) || set.tm == tm && !pending.tm {
            return;
        }
        set.tm = tm;
        pending.tm = true;
        if let Err(e) = store.save_test_settings(&set, pending) {
            warn("save", "test.json", &e);
        }
        self.cache = None;
        out.changed = true;
        let watch = store.watch_state();
        self.flying.tm = None;
        if watch.tm.is_some() {
            let tm = for_watch(tm, watch.version.as_deref());
            self.flying.tm = self.push_set(watch.sn.is_some(), TM, link::tm_line(tm), out);
            note(&mut self.sent.tm, tm);
            self.set_tries = 1;
        }
    }

    /// The pending test settings, on a `state` from the watch (`before` is
    /// what its last one said): those it says are done, those changed on
    /// the watch since (or that it hasn't taken after [`SET_TRIES`] tries)
    /// become the watch's, and the rest go again; a setting that isn't
    /// pending becomes the watch's.
    ///
    /// A watch that says `sn` ([`link::State::sn`]) says which of the
    /// phone's lines its settings include, so an answer to an earlier tap
    /// isn't taken for a change made on the watch, and nothing is told
    /// from the time ([`Answer`] has the cases). Nothing is given up on
    /// either: a value the watch won't take comes back with the line's
    /// `sn`, and stands.
    fn settle_settings(&mut self, store: &Store, s: &State, before: &WatchState, out: &mut Output) {
        let (was, was_pending) = store.test_settings_pending();
        let (mut set, mut pending) = (was.clone(), was_pending);
        let given_up = self.set_tries >= SET_TRIES;
        // By `sn`, for a pending setting (its bit) that went in a line
        // from the phone's `sn` `since`, or didn't.
        let same = s.sn.is_none() || before.sn.is_none() || before.sn == s.sn;
        let named = s.sn.is_some();
        // (One of the phone's own: another phone's says nothing of this
        // one's lines.)
        let said: Option<(i64, u8)> =
            s.sn.as_ref()
                .and_then(|sn| sn.parse().ok())
                .and_then(|n: i64| self.sns.iter().copied().find(|own| own.0 == n));
        let answer = move |since: Option<i64>, bit: u8| match since {
            _ if !named => Answer::Untagged,
            None => Answer::Unsent,
            Some(since) => match said.filter(|own| own.0 >= since) {
                Some(own) if own.1 & bit != 0 => Answer::Taken,
                Some(_) => Answer::Passed,
                None if !same => Answer::OnItsWay,
                None => Answer::NotTaken,
            },
        };
        let flying = self.flying;
        // (pending, the phone's, the watch's now, the watch's before, what
        // the phone sent of it, what the `state`'s `sn` says of it). To a
        // watch without `sn`, one the phone sent isn't changed on the
        // watch: the phone's last goes again.
        #[allow(clippy::too_many_arguments)]
        fn field<V: PartialEq + Copy>(
            pending: &mut bool,
            mine: &mut V,
            now: V,
            before: Option<V>,
            sent: &[V],
            answer: Answer,
            given_up: bool,
            ok: bool,
        ) -> Option<V> {
            if !*pending {
                *mine = now;
                return None;
            }
            let changed = before.is_some_and(|b| b != now);
            let (settled, theirs) = match answer {
                Answer::OnItsWay => return None,
                Answer::Taken => (true, true),
                Answer::Passed => (*mine == now, false),
                Answer::NotTaken => (changed, true),
                Answer::Unsent => (*mine == now || changed || given_up, true),
                Answer::Untagged => (
                    *mine == now || changed && !sent.contains(&now) || given_up,
                    true,
                ),
            };
            if settled {
                if theirs {
                    *mine = now;
                }
                *pending = false;
                None
            } else {
                ok.then_some(*mine)
            }
        }
        // The police test is on 15 m, so with it on either side (or on the
        // watch before) the course and the speeds are one setting: if the
        // watch changed either since its last `state`, to other than the
        // phone's, both become the watch's. (Field by field, a course
        // pending on the phone would undo the police test chosen on the
        // watch since, and the police test pending would undo a course.)
        // A watch without the Speeds setting has the standard ones.
        // (From a watch that says `sn`, only when it took no line since
        // its last `state`: else the change is a phone's.)
        let wp = s.p.unwrap_or(Prog::STANDARD);
        if (pending.m || pending.p)
            && same
            && tables::is_course(s.m)
            && (set.p.is_police() || wp.is_police() || before.p.is_some_and(Prog::is_police))
        {
            fn moved<V: PartialEq + Copy>(now: V, mine: V, before: Option<V>, sent: &[V]) -> bool {
                now != mine && before.is_some_and(|b| b != now) && !sent.contains(&now)
            }
            // (From a watch that says `sn`, any change is the watch's.)
            let (sent_m, sent_p): (&[u32], &[Prog]) = if named {
                (&[], &[])
            } else {
                (&self.sent.m, &self.sent.p)
            };
            if moved(s.m, set.m, before.m, sent_m)
                || s.p.is_some_and(|wp| moved(wp, set.p, before.p, sent_p))
            {
                (set.m, set.p) = (s.m, wp);
                (pending.m, pending.p) = (false, false);
            }
        }
        let can = tables::Can {
            live: s.live,
            presets: s.presets,
            table: s.table,
            alt: s.alt,
            iv: s.iv,
        };
        let (m_ok, p_ok) = (course_ok(set.m, s.live), prog_ok(set.p, can));
        let m = if tables::is_course(s.m) {
            field(
                &mut pending.m,
                &mut set.m,
                s.m,
                before.m,
                &self.sent.m,
                answer(flying.m, M),
                given_up,
                m_ok,
            )
        } else {
            None
        };
        let gps = field(
            &mut pending.gps,
            &mut set.gps,
            s.gps,
            before.gps,
            &self.sent.gps,
            answer(flying.gps, GPS),
            given_up,
            true,
        );
        // A watch without the Speeds setting has only the standard ones.
        let p = match s.p {
            Some(wp) => field(
                &mut pending.p,
                &mut set.p,
                wp,
                before.p,
                &self.sent.p,
                answer(flying.p, P),
                given_up,
                p_ok,
            ),
            None => {
                if pending.p && (set.p == Prog::STANDARD || given_up) {
                    pending.p = false;
                }
                None
            }
        };
        // A watch app without turn detection keeps it pending (it goes
        // once the app is updated), but it isn't waited for.
        let miss = match s.miss {
            Some(wm) => field(
                &mut pending.miss,
                &mut set.miss,
                wm,
                before.miss,
                &self.sent.miss,
                answer(flying.miss, MISS),
                given_up,
                true,
            ),
            None => None,
        };
        // Treadmill mode the same way. A watch app before 0.0.20 hasn't
        // the shuttle beeps' bit or the braking's share: the phone's stand
        // for them.
        let mine = set.tm - set.tm % link::TM_QUIET;
        let quiet = |w: u32| {
            if link::takes_quiet(&s.version) {
                w
            } else {
                w | mine
            }
        };
        let tm = match s.tm {
            Some(wt) => {
                let before = before.tm.map(quiet);
                let sent_tm: Vec<u32> = self.sent.tm.iter().map(|&t| quiet(t)).collect();
                field(
                    &mut pending.tm,
                    &mut set.tm,
                    quiet(wt),
                    before,
                    &sent_tm,
                    answer(flying.tm, TM),
                    given_up,
                    true,
                )
            }
            None => None,
        };
        // How Auto stop counts the same way, both together.
        let late = match s.mt.zip(s.mw) {
            Some(w) => {
                let mut mine = (set.mt, set.mw);
                let before = before.mt.zip(before.mw);
                let r = field(
                    &mut pending.late,
                    &mut mine,
                    w,
                    before,
                    &self.sent.late,
                    answer(flying.late, LATE),
                    given_up,
                    true,
                );
                (set.mt, set.mw) = mine;
                r
            }
            None => None,
        };
        let cd = match s.cd {
            Some(wc) => field(
                &mut pending.cd,
                &mut set.cd,
                wc,
                before.cd,
                &self.sent.cd,
                answer(flying.cd, CD),
                given_up,
                true,
            ),
            None => None,
        };
        if (m, gps, p, miss, tm, late, cd) != (None, None, None, None, None, None, None)
            && !given_up
        {
            // (The value went before, with an earlier `sn`: that one
            // stays its first.)
            if (m, gps, p) != (None, None, None) {
                let has = bits(m.is_some(), gps.is_some(), p.is_some());
                let sn = self.push_set(named, has, link::set_line(m, gps, p), out);
                self.sent.set(m, gps, p);
                if m.is_some() {
                    self.flying.m = self.flying.m.or(sn);
                }
                if gps.is_some() {
                    self.flying.gps = self.flying.gps.or(sn);
                }
                if p.is_some() {
                    self.flying.p = self.flying.p.or(sn);
                }
            }
            if let Some(miss) = miss {
                let sn = self.push_set(named, MISS, link::miss_line(miss), out);
                note(&mut self.sent.miss, miss);
                self.flying.miss = self.flying.miss.or(sn);
            }
            if let Some(tm) = tm {
                let tm = for_watch(tm, Some(&s.version));
                let sn = self.push_set(named, TM, link::tm_line(tm), out);
                note(&mut self.sent.tm, tm);
                self.flying.tm = self.flying.tm.or(sn);
            }
            if let Some((mt, mw)) = late {
                let sn = self.push_set(named, LATE, link::late_line(mt, mw), out);
                note(&mut self.sent.late, (mt, mw));
                self.flying.late = self.flying.late.or(sn);
            }
            if let Some(cd) = cd {
                let sn = self.push_set(named, CD, link::cd_line(cd), out);
                note(&mut self.sent.cd, cd);
                self.flying.cd = self.flying.cd.or(sn);
            }
            // (A watch that says `sn` answers each: no tries to count.)
            if !named {
                self.set_tries += 1;
            }
        }
        // Settled: nothing of it on its way.
        self.flying = Flying {
            m: self.flying.m.filter(|_| pending.m),
            p: self.flying.p.filter(|_| pending.p),
            gps: self.flying.gps.filter(|_| pending.gps),
            miss: self.flying.miss.filter(|_| pending.miss),
            tm: self.flying.tm.filter(|_| pending.tm),
            late: self.flying.late.filter(|_| pending.late),
            cd: self.flying.cd.filter(|_| pending.cd),
        };
        if !(Pending {
            miss: pending.miss && s.miss.is_some(),
            tm: pending.tm && s.tm.is_some(),
            late: pending.late && s.mt.is_some() && s.mw.is_some(),
            cd: pending.cd && s.cd.is_some(),
            ..pending
        })
        .any()
        {
            self.set_tries = 0;
        }
        self.sent.settled(pending);
        police_turns_roles_on(was.p, &mut set);
        if (&set, pending) != (&was, was_pending) {
            if let Err(e) = store.save_test_settings(&set, pending) {
                warn("save", "test.json", &e);
            }
            out.changed = true;
        }
    }

    /// `edits`, the pending edits (each `beeptest-edit`; none for a
    /// watch that doesn't take them: the caller knows which), then a
    /// `beeptest-sync` with the pending deletes and a new `n`: the `state`
    /// that echoes it says the watch has had them all. Asking, from now.
    fn send_pending(
        &mut self,
        store: &Store,
        edits: Vec<(String, Option<Score>)>,
        now_ms: i64,
        out: &mut Output,
    ) {
        let names = store.pending_deletes();
        for (f, score) in &edits {
            out.lines.push(link::edit_line(f, *score));
        }
        self.last_n = now_ms.max(self.last_n + 1);
        let n = self.last_n.to_string();
        out.lines.push(link::sync_line(&names, Some(&n)));
        if self.confirms.len() >= CONFIRMS {
            self.confirms.remove(0);
        }
        self.confirms.push(Confirm {
            n,
            names,
            edits,
            at: now_ms,
        });
        self.asking(now_ms);
    }

    /// `beeptest-sync`, with the pending tombstones. A fetch under way
    /// goes on showing; otherwise it's asking.
    fn ask(&mut self, store: &Store, now_ms: i64, out: &mut Output) {
        out.lines
            .push(link::sync_line(&store.pending_deletes(), None));
        self.asking(now_ms);
    }

    /// A `beeptest-sync` has gone: the page says it's asking, unless a
    /// fetch is under way.
    fn asking(&mut self, now_ms: i64) {
        self.asked_ms = Some(now_ms);
        if self.transfer.is_none()
            || !matches!(
                self.progress,
                Progress::History { .. } | Progress::Logs { .. }
            )
        {
            self.progress = Progress::Asking { since_ms: now_ms };
        }
    }

    /// Records hearing from the watch, at most once a second.
    fn heard(&mut self, store: &Store, now_ms: i64) {
        let s = now_ms.div_euclid(1000);
        if self.heard_s != Some(s) {
            self.heard_s = Some(s);
            health::seen(store.dir(), health::Link::Watch, s);
        }
    }

    fn tick(&mut self, store: &Store, now_ms: i64, out: &mut Output) {
        // The phone's clock set back: the waits count from now.
        if let Some(since) = self.asked_ms.as_mut() {
            *since = (*since).min(now_ms);
        }
        if let Some(t) = self.transfer.as_mut() {
            t.last_ms = t.last_ms.min(now_ms);
        }
        if let Some(since) = self.asked_ms
            && now_ms - since >= ANSWER_WAIT_MS
        {
            self.asked_ms = None;
            if matches!(self.progress, Progress::Asking { .. }) {
                self.progress = Progress::NoAnswer;
            }
        }
        if let Some(t) = &self.transfer
            && now_ms - t.last_ms >= STALL_MS
        {
            let f = t.f.clone();
            log::info!("sync: nothing of {f} for {} ms", now_ms - t.last_ms);
            self.again(store, &f, now_ms, out);
        }
    }

    fn on_state(&mut self, store: &Store, s: State, now_ms: i64, out: &mut Output) {
        let before = store.watch_state();
        self.settle_settings(store, &s, &before, out);
        let saved = WatchState {
            version: Some(s.version.clone()),
            m: Some(s.m),
            gps: Some(s.gps),
            p: s.p,
            live: s.live,
            presets: s.presets,
            table: s.table,
            alt: s.alt,
            iv: s.iv,
            edit: s.edit,
            shift: s.shift,
            pause: s.pause,
            miss: s.miss,
            run: s.run.clone(),
            heard: Some(now_ms.div_euclid(1000)),
            tm: s.tm,
            mt: s.mt,
            mw: s.mw,
            cd: s.cd,
            sn: s.sn.clone(),
            battery: s.battery,
        };
        if let Err(e) = store.save_watch_state(&saved) {
            warn("save", "watch.json", &e);
        }
        match store.deleted_on_watch(&s.del) {
            Ok(_) => {}
            Err(e) => warn("delete", "what the watch deleted", &e),
        }
        out.changed = true;
        self.asked_ms = None;
        // A new round.
        self.tries.clear();
        self.failed.clear();
        self.fetched = 0;
        self.transfer = None;
        let busy = s.run.is_some();
        let hist = s.hist;
        let echo = s.n.clone();
        self.state = Some(s);
        if busy {
            self.state = None;
            self.progress = Progress::Busy;
            return;
        }
        // Deletes on the phone the watch may not have had: a sync line
        // that couldn't be delivered (no watch connected) is dropped, and
        // the watch says `state` unasked too (connecting, a test ending).
        // It's there now, so they go to it now, and the round waits for
        // its answer (the `state` echoing that sync's `n`): only then is a
        // history without them (or the same hist, for one the watch had
        // forgotten) taken as them done.
        let pending = store.pending_deletes();
        // And the edits made on the phone, to a watch that takes them.
        let edits = if self.state.as_ref().is_some_and(|s| s.edit) {
            store.pending_edits()
        } else {
            Vec::new()
        };
        let had = self.confirms.iter().any(|c| {
            pending.iter().all(|f| c.names.contains(f))
                && edits.iter().all(|e| c.edits.contains(e))
                && match echo.as_deref() {
                    Some(n) => c.n == n,
                    // A watch app from before `n`: the best guess is a
                    // state soon after the sync.
                    None => (now_ms - c.at).abs() <= ANSWER_WAIT_MS,
                }
        });
        if had || (pending.is_empty() && edits.is_empty()) {
            self.confirms.clear();
        } else {
            self.send_pending(store, edits, now_ms, out);
            self.state = None;
            return;
        }
        self.asked = pending;
        // This answers the sync after the pending edits: the history
        // settles them, fetched even when its hist is the one fetched last
        // (an edit the watch had already, or the removal of one it never
        // had, leaves it as it was), or they'd go again on every `state`.
        if hist != store.watch_history().hist || !edits.is_empty() {
            if hist.len > MAX_HISTORY {
                log::warn!(
                    "sync: the watch's history is {} bytes: not fetched",
                    hist.len
                );
                self.failed.push(HISTORY.into());
                self.next_log(store, now_ms, out);
            } else {
                self.fetch(store, HISTORY, now_ms, out);
            }
        } else {
            // The history last fetched is still the watch's, and this
            // answers a sync that carried every pending delete: one it
            // doesn't list has been done (one the watch had forgotten
            // leaves its history, and so `hist`, as it was).
            if let Err(e) = store.settle_unlisted(&self.asked) {
                warn("settle", "the deletes", &e);
            }
            self.next_log(store, now_ms, out);
        }
    }

    /// Asks for `f` from where the phone has got to.
    fn fetch(&mut self, store: &Store, f: &str, now_ms: i64, out: &mut Output) {
        let at = if f == HISTORY { 0 } else { store.part_len(f) };
        self.transfer = Some(Transfer::new(f, now_ms));
        out.lines.push(link::get_line(f, at));
        self.show(f, at);
    }

    /// The progress for fetching `f`, `got` bytes so far.
    fn show(&mut self, f: &str, got: u64) {
        self.progress = if f == HISTORY {
            Progress::History { got }
        } else {
            match &mut self.progress {
                Progress::Logs { f: now, got: g, .. } if now == f => {
                    *g = got;
                    return;
                }
                _ => Progress::Logs {
                    n: 1,
                    of: 1,
                    f: f.to_string(),
                    got,
                },
            }
        };
    }

    /// Asks for `f` again, or gives up on it for the round after
    /// [`TRIES`] times, and goes on to the next.
    fn again(&mut self, store: &Store, f: &str, now_ms: i64, out: &mut Output) {
        let tries = self.tries.entry(f.to_string()).or_insert(0);
        if *tries >= TRIES {
            log::warn!("sync: gave up on {f} for now");
            self.give_up(f);
            self.next_log(store, now_ms, out);
        } else {
            *tries += 1;
            let progress = self.progress.clone();
            self.fetch(store, f, now_ms, out);
            if let (Progress::Logs { n, of, .. }, Progress::Logs { n: n2, of: of2, .. }) =
                (progress, &mut self.progress)
            {
                (*n2, *of2) = (n, of);
            }
        }
    }

    fn give_up(&mut self, f: &str) {
        if !self.failed.iter().any(|g| g == f) {
            self.failed.push(f.to_string());
        }
        self.transfer = None;
    }

    /// The next log the round needs, or the round is done.
    fn next_log(&mut self, store: &Store, now_ms: i64, out: &mut Output) {
        self.transfer = None;
        if self.state.is_none() {
            return;
        }
        let here: BTreeMap<String, LogState> = store
            .results()
            .into_iter()
            .map(|r| (r.entry.f, r.log))
            .collect();
        let todo: Vec<String> = store
            .watch_history()
            .listed
            .into_iter()
            .filter(|f| {
                matches!(here.get(f), Some(LogState::Partial(_) | LogState::Missing))
                    && !self.failed.contains(f)
            })
            .collect();
        let Some(f) = todo.first() else {
            self.state = None;
            self.round_done = true;
            self.progress = Progress::Done {
                at_ms: now_ms,
                failed: self.failed.clone(),
            };
            if self.failed.is_empty() {
                health::seen(store.dir(), health::Link::Synced, now_ms.div_euclid(1000));
            }
            return;
        };
        let f = f.clone();
        let before = self.fetched + self.failed.iter().filter(|f| *f != HISTORY).count();
        self.fetch(store, &f, now_ms, out);
        if let Progress::Logs { n, of, .. } = &mut self.progress {
            (*n, *of) = (before + 1, before + todo.len());
        }
    }

    fn on_piece(&mut self, store: &Store, p: Piece, now_ms: i64, out: &mut Output) {
        let Some(t) = self.transfer.as_mut() else {
            return;
        };
        if p.f != t.f {
            t.broken = true;
            return;
        }
        if t.f == HISTORY {
            let len = t.history.len() as u64;
            if p.at == len && p.crc_ok() && len + p.d.len() as u64 <= MAX_HISTORY {
                t.history.extend_from_slice(&p.d);
                t.last_ms = now_ms;
                let got = t.history.len() as u64;
                self.show(HISTORY, got);
            } else {
                t.broken = true;
            }
            return;
        }
        let part = store.part_len(&p.f);
        if p.at != part || !p.crc_ok() {
            t.broken = true;
            return;
        }
        if part + p.d.len() as u64 > MAX_LOG {
            log::warn!("sync: {} is past {MAX_LOG} bytes: refused", p.f);
            if let Err(e) = store.set_no_log(&p.f) {
                // Not marked: not asked for again this round either.
                warn("mark", &p.f, &e);
                self.give_up(&p.f);
            }
            out.changed = true;
            self.next_log(store, now_ms, out);
            return;
        }
        match store.append_part(&p.f, &p.d) {
            Ok(got) => {
                t.last_ms = now_ms;
                self.show(&p.f, got);
            }
            Err(e) => {
                warn("append to", &p.f, &e);
                t.broken = true;
            }
        }
    }

    fn on_end(&mut self, store: &Store, f: &str, len: Option<u64>, now_ms: i64, out: &mut Output) {
        let Some(t) = self.transfer.as_mut() else {
            return;
        };
        if t.f != f {
            return;
        }
        if f == HISTORY {
            let want = self.state.as_ref().map_or(Hist::default(), |s| s.hist);
            let history = std::mem::take(&mut t.history);
            let whole = match len {
                Some(len) => len == history.len() as u64 && Hist::of(&history) == want,
                None => want == Hist::default(),
            };
            if !whole {
                log::info!(
                    "sync: the history came {} of {len:?} bytes, {} not {want}{}",
                    history.len(),
                    Hist::of(&history),
                    if t.broken { ", broken" } else { "" }
                );
                return self.again(store, f, now_ms, out);
            }
            match link::parse_history_edited(&history) {
                Ok(entries) => {
                    match store.merge_history_edited(&entries, want, Some(&self.asked)) {
                        Ok(merged) => out.changed |= merged.changed(),
                        Err(e) => {
                            warn("take in", HISTORY, &e);
                            self.give_up(HISTORY);
                        }
                    }
                }
                Err(_) if len.is_none() => {
                    // No history on the watch at all: nothing listed.
                    if let Err(e) = store.merge_history_asked(&[], want, &self.asked) {
                        warn("take in", HISTORY, &e);
                    }
                }
                Err(why) => {
                    log::warn!("sync: {why}");
                    self.give_up(HISTORY);
                }
            }
            return self.next_log(store, now_ms, out);
        }
        let part = store.part_len(f);
        match len {
            None => {
                if let Err(e) = store.set_no_log(f) {
                    // Not marked: not asked for again this round either.
                    warn("mark", f, &e);
                    self.give_up(f);
                }
                out.changed = true;
                self.next_log(store, now_ms, out);
            }
            Some(len) if len == part => {
                match store.finish_log(f) {
                    Ok(()) => {
                        self.fetched += 1;
                        out.changed = true;
                    }
                    Err(e) => {
                        warn("finish", f, &e);
                        self.give_up(f);
                    }
                }
                self.next_log(store, now_ms, out);
            }
            Some(len) if len > MAX_LOG => {
                // Not fetched this round. Only a piece past the cap marks
                // the log for good: anyone can send a logend.
                log::warn!("sync: {f} says it's {len} bytes: not fetched");
                self.give_up(f);
                self.next_log(store, now_ms, out);
            }
            Some(len) => {
                if len < part {
                    // The watch's file is shorter than what's here: start again.
                    if let Err(e) = store.drop_part(f) {
                        warn("drop", f, &e);
                    }
                }
                self.again(store, f, now_ms, out);
            }
        }
    }
}

/// Treadmill setting `tm` as it goes to a watch app of `version`: without
/// [`link::TM_QUIET`] and the braking's share ([`link::TM_BRAKES`]) to one
/// before 0.0.20, which would refuse it (it counts all of the braking).
fn for_watch(tm: u32, version: Option<&str>) -> u32 {
    if version.is_some_and(link::takes_quiet) {
        tm
    } else {
        tm % link::TM_QUIET
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::sync_line;
    use crate::store::{Entry, Tombstone};

    const A: &str = "beeptest.1781344800.csv";
    const B: &str = "beeptest.1781258400.csv";

    fn entry(f: &str, t: i64) -> Entry {
        Entry {
            f: f.into(),
            t,
            m: 20,
            p: Prog::STANDARD,
            l: 2,
            s: 1,
            d: 160,
            dur: 71,
            max: 150,
            avg: 130,
            late: None,
            tm: 0,
        }
    }

    /// The history as the watch sends it (`JSON.stringify` of its file).
    fn history(entries: &[Entry]) -> Vec<u8> {
        let items: Vec<String> = entries
            .iter()
            .map(|e| {
                format!(
                    "{{\"t\":{},\"m\":{},\"l\":{},\"s\":{},\"d\":{},\"dur\":{},\"max\":{},\"avg\":{},\"f\":\"{}\"}}",
                    e.t, e.m, e.l, e.s, e.d, e.dur, e.max, e.avg, e.f
                )
            })
            .collect();
        format!("[{}]", items.join(",")).into_bytes()
    }

    /// A `state` the watch sent unasked (or that answers a sync without
    /// an `n`): its `n` is `""`.
    fn state(hist: Hist, run: Option<&str>, del: &[&str]) -> Input {
        echoing(hist, run, del, Some(""))
    }

    /// A `state` with `n` as given (`None`: a watch app from before `n`).
    fn echoing(hist: Hist, run: Option<&str>, del: &[&str], n: Option<&str>) -> Input {
        Input::Watch(WatchEvent::State(State {
            mt: None,
            mw: None,
            cd: None,
            version: "0.0.6".into(),
            m: 20,
            gps: false,
            p: None,
            run: run.map(str::to_string),
            hist,
            del: del.iter().map(|s| s.to_string()).collect(),
            n: n.map(str::to_string),
            sn: None,
            battery: None,
            live: false,
            presets: 3,
            table: false,
            alt: 0,
            iv: false,
            edit: false,
            shift: false,
            pause: true,
            miss: None,
            tm: None,
        }))
    }

    /// The `n` of a sync line, if it has one.
    fn nonce(line: &str) -> Option<String> {
        let json = line.strip_prefix("\u{10}GB(")?.strip_suffix(")\n")?;
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        Some(v["n"].as_str()?.to_string())
    }

    fn names(del: &[&str]) -> Vec<String> {
        del.iter().map(|s| s.to_string()).collect()
    }

    fn piece(f: &str, at: u64, d: &[u8]) -> Input {
        Input::Watch(WatchEvent::Log(Piece {
            f: f.into(),
            at,
            crc: link::crc32(d),
            d: d.to_vec(),
        }))
    }

    fn end(f: &str, len: i64) -> Input {
        Input::Watch(WatchEvent::LogEnd {
            f: f.into(),
            len: u64::try_from(len).ok(),
        })
    }

    struct T {
        _dir: tempfile::TempDir,
        store: Store,
        engine: Engine,
        now: i64,
        /// The `n` of the last sync the phone sent with one.
        n: Option<String>,
    }

    impl T {
        fn new() -> T {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::open(dir.path()).unwrap();
            T {
                _dir: dir,
                store,
                engine: Engine::new(),
                now: 1_781_400_000_000,
                n: None,
            }
        }

        fn go(&mut self, input: Input) -> Vec<String> {
            self.now += 50;
            let lines = self.engine.handle(&self.store, input, self.now).lines;
            if let Some(n) = lines.iter().rev().find_map(|l| nonce(l)) {
                self.n = Some(n);
            }
            lines
        }

        /// The sync the phone sends in answer to a `state` (the one just
        /// handled), carrying `del`: its `n` is the time.
        fn confirm(&self, del: &[&str]) -> String {
            sync_line(&names(del), Some(&self.now.to_string()))
        }

        /// The watch's answer to the last sync the phone sent with an `n`.
        fn answer(&self, hist: Hist) -> Input {
            echoing(hist, None, &[], self.n.as_deref())
        }

        /// The watch has `entries` and sends its history whole in one piece.
        fn history(&mut self, entries: &[Entry]) -> Hist {
            let h = history(entries);
            let hist = Hist::of(&h);
            assert_eq!(
                self.go(state(hist, None, &[])),
                vec![link::get_line(HISTORY, 0)]
            );
            self.go(piece(HISTORY, 0, &h));
            hist
        }
    }

    #[test]
    fn a_round_fetches_the_history_then_each_log() {
        let mut t = T::new();
        assert_eq!(t.go(Input::Opened), vec![sync_line(&[], None)]);
        assert_eq!(t.engine.progress().words(), "Asking the watch...");
        let h = history(&[entry(A, 2), entry(B, 1)]);
        assert!(t.engine.progress().active());
        let hist = t.history(&[entry(A, 2), entry(B, 1)]);
        assert_eq!(
            t.engine.progress(),
            &Progress::History {
                got: h.len() as u64
            }
        );
        assert_eq!(
            t.go(end(HISTORY, h.len() as i64)),
            vec![link::get_line(A, 0)]
        );
        assert_eq!(t.engine.progress().words(), "Fetching 1 of 2 logs...");
        assert_eq!(t.store.watch_history().hist, hist);
        assert_eq!(t.store.results().len(), 2);
        t.go(piece(A, 0, b"start,1,0,20\n"));
        t.go(piece(A, 13, b"0,1,2,3,4,5\n"));
        assert_eq!(t.go(end(A, 25)), vec![link::get_line(B, 0)]);
        assert_eq!(t.store.log_state(A), LogState::Complete);
        assert_eq!(t.engine.progress().words(), "Fetching 2 of 2 logs...");
        assert_eq!(t.go(end(B, -1)), Vec::<String>::new());
        assert_eq!(t.store.log_state(B), LogState::NoLog);
        assert!(matches!(t.engine.progress(), Progress::Done { failed, .. } if failed.is_empty()));
        assert_eq!(t.engine.progress().words(), "Up to date");
        let dir = t.store.dir().to_path_buf();
        assert_eq!(
            health::last_seen(&dir, health::Link::Synced),
            Some(t.now.div_euclid(1000))
        );
        assert!(health::last_seen(&dir, health::Link::Watch).is_some());
        // The same state again: nothing to fetch.
        assert_eq!(t.go(state(hist, None, &[])), Vec::<String>::new());
        assert_eq!(t.store.watch_state().version.as_deref(), Some("0.0.6"));
    }

    #[test]
    fn a_broken_transfer_is_asked_for_again_from_the_partial() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        let log = b"0123456789abcdefghij";
        t.go(piece(A, 0, &log[..5]));
        // A piece lost: the next is out of place, and dropped.
        t.go(piece(A, 10, &log[10..15]));
        // A bad CRC is dropped too.
        t.go(Input::Watch(WatchEvent::Log(Piece {
            f: A.into(),
            at: 5,
            crc: 1,
            d: log[5..10].to_vec(),
        })));
        // A piece of another file.
        t.go(piece(B, 5, &log[5..10]));
        assert_eq!(t.store.part_len(A), 5);
        assert_eq!(t.go(end(A, 20)), vec![link::get_line(A, 5)]);
        t.go(piece(A, 5, &log[5..15]));
        t.go(piece(A, 5, &log[5..15]));
        t.go(piece(A, 15, &log[15..]));
        assert_eq!(t.go(end(A, 20)), Vec::<String>::new());
        assert_eq!(std::fs::read(t.store.log_path(A)).unwrap(), log);
    }

    #[test]
    fn three_tries_then_the_next_round() {
        let mut t = T::new();
        let h = history(&[entry(A, 2), entry(B, 1)]);
        let hist = t.history(&[entry(A, 2), entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        for i in 0..TRIES {
            t.go(piece(A, i as u64, b"x"));
            assert_eq!(
                t.go(end(A, 100)),
                vec![link::get_line(A, i as u64 + 1)],
                "try {i}"
            );
        }
        t.go(piece(A, 3, b"x"));
        // Given up on: the next.
        assert_eq!(t.go(end(A, 100)), vec![link::get_line(B, 0)]);
        assert_eq!(t.go(end(B, -1)), Vec::<String>::new());
        assert_eq!(t.engine.progress().words(), "Couldn't fetch 1 log");
        assert!(matches!(t.engine.progress(), Progress::Done { failed, .. } if failed == &[A]));
        assert_eq!(health::last_seen(t.store.dir(), health::Link::Synced), None);
        // The next round tries again from where it got to.
        assert_eq!(t.go(state(hist, None, &[])), vec![link::get_line(A, 4)]);
    }

    #[test]
    fn a_stalled_transfer_is_asked_for_again_while_the_app_is_open() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(piece(A, 0, b"abc"));
        t.now += STALL_MS - 100;
        assert_eq!(t.go(Input::Tick), Vec::<String>::new());
        t.now += 100;
        assert_eq!(t.go(Input::Tick), vec![link::get_line(A, 3)]);
        for _ in 1..TRIES {
            t.now += STALL_MS;
            assert_eq!(t.go(Input::Tick), vec![link::get_line(A, 3)]);
        }
        t.now += STALL_MS;
        assert_eq!(t.go(Input::Tick), Vec::<String>::new());
        assert_eq!(t.engine.progress().words(), "Couldn't fetch 1 log");
        // The history stalls the same way.
        let mut t = T::new();
        t.go(state(Hist { len: 9, crc: 9 }, None, &[]));
        t.now += STALL_MS;
        assert_eq!(t.go(Input::Tick), vec![link::get_line(HISTORY, 0)]);
    }

    #[test]
    fn no_answer() {
        let mut t = T::new();
        t.go(Input::SyncNow);
        t.now += ANSWER_WAIT_MS;
        t.go(Input::Tick);
        assert_eq!(t.engine.progress(), &Progress::NoAnswer);
        assert_eq!(t.engine.progress().words(), "The watch isn't answering");
        assert!(!t.engine.progress().active());
        // It answers later after all.
        t.go(state(Hist::default(), None, &[]));
        assert_eq!(t.engine.progress().words(), "Up to date");
    }

    #[test]
    fn a_history_is_taken_only_whole() {
        let mut t = T::new();
        let h = history(&[entry(A, 2), entry(B, 1)]);
        let hist = Hist::of(&h);
        t.go(state(hist, None, &[]));
        t.go(piece(HISTORY, 0, &h[..10]));
        t.go(piece(HISTORY, 20, &h[20..]));
        // Short: asked for again from 0.
        assert_eq!(
            t.go(end(HISTORY, h.len() as i64)),
            vec![link::get_line(HISTORY, 0)]
        );
        assert!(t.store.results().is_empty());
        // Whole, but not what state said (it changed since): again.
        let other = history(&[entry(A, 2)]);
        t.go(piece(HISTORY, 0, &other));
        assert_eq!(
            t.go(end(HISTORY, other.len() as i64)),
            vec![link::get_line(HISTORY, 0)]
        );
        // A length that doesn't match.
        t.go(piece(HISTORY, 0, &h));
        assert_eq!(t.go(end(HISTORY, 5)), vec![link::get_line(HISTORY, 0)]);
        t.go(piece(HISTORY, 0, &h));
        assert_eq!(
            t.go(end(HISTORY, h.len() as i64)),
            vec![link::get_line(A, 0)]
        );
        assert_eq!(t.store.results().len(), 2);
    }

    #[test]
    fn a_history_given_up_on_leaves_the_last_one() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(end(A, -1));
        // A new history that never arrives right.
        t.go(state(Hist { len: 5, crc: 5 }, None, &[]));
        for _ in 0..TRIES {
            assert_eq!(t.go(end(HISTORY, 0)), vec![link::get_line(HISTORY, 0)]);
        }
        assert_eq!(t.go(end(HISTORY, 0)), Vec::<String>::new());
        assert_eq!(t.engine.progress().words(), "Couldn't fetch the results");
        assert_eq!(t.store.watch_history().listed, vec![A]);
        // Not a JSON list: given up on at once.
        let mut t = T::new();
        let junk = b"{\"a\":1}";
        t.go(state(Hist::of(junk), None, &[]));
        t.go(piece(HISTORY, 0, junk));
        assert_eq!(t.go(end(HISTORY, junk.len() as i64)), Vec::<String>::new());
        assert_eq!(t.engine.progress().words(), "Couldn't fetch the results");
        // Past the cap: not even asked for.
        let mut t = T::new();
        let lines = t.go(state(
            Hist {
                len: MAX_HISTORY + 1,
                crc: 0,
            },
            None,
            &[],
        ));
        assert_eq!(lines, Vec::<String>::new());
        assert_eq!(t.engine.progress().words(), "Couldn't fetch the results");
    }

    #[test]
    fn no_history_on_the_watch() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(end(A, -1));
        t.go(Input::Delete(A.into()));
        // The watch's history went (erased): 0:0, and get answers len -1
        // (after the delete again, and its answer).
        assert_eq!(
            t.go(state(Hist::default(), None, &[])),
            vec![t.confirm(&[A])]
        );
        assert_eq!(
            t.go(t.answer(Hist::default())),
            vec![link::get_line(HISTORY, 0)]
        );
        assert_eq!(t.go(end(HISTORY, -1)), Vec::<String>::new());
        assert_eq!(t.store.watch_history(), Default::default());
        // A's tombstone is done: the watch no longer has it.
        assert_eq!(t.store.tombstones()[A], Tombstone::Done);
        assert_eq!(t.store.pending_deletes(), Vec::<String>::new());
    }

    #[test]
    fn busy_and_running_tests() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        let hist = t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        assert_eq!(
            t.go(Input::Watch(WatchEvent::Busy { f: A.into() })),
            Vec::<String>::new()
        );
        assert_eq!(t.engine.progress(), &Progress::Busy);
        assert_eq!(
            t.engine.progress().words(),
            "A test is running on the watch"
        );
        // Pieces after it are ignored.
        t.go(piece(A, 0, b"x"));
        assert_eq!(t.store.part_len(A), 0);
        // A state while a test runs fetches nothing, and says so.
        let run = "beeptest.1781500000.csv";
        assert_eq!(t.go(state(hist, Some(run), &[])), Vec::<String>::new());
        assert_eq!(t.engine.progress(), &Progress::Busy);
        assert_eq!(t.store.watch_state().run.as_deref(), Some(run));
        // It ends: the round goes on.
        assert_eq!(t.go(state(hist, None, &[])), vec![link::get_line(A, 0)]);
        assert_eq!(t.store.watch_state().run, None);
    }

    #[test]
    fn deletes_both_ways() {
        let mut t = T::new();
        let h = history(&[entry(A, 2), entry(B, 1)]);
        let hist = t.history(&[entry(A, 2), entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(piece(A, 0, b"partial"));
        // Deleted on the phone mid-transfer: gone, and the sync names it.
        let out = t.engine.handle(&t.store, Input::Delete(A.into()), t.now);
        assert!(out.changed);
        assert_eq!(out.lines, vec![sync_line(&[A.into()], None)]);
        assert_eq!(t.store.part_len(A), 0);
        assert_eq!(t.engine.progress().words(), "Asking the watch...");
        t.go(piece(A, 7, b"more"));
        assert!(!t.store.log_path(A).exists() && t.store.part_len(A) == 0);
        // A state already on its way when the delete went (or one the
        // watch sent unasked): A goes to the watch again, and the round
        // waits for its answer.
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        // An answer that still lists A (the watch hadn't the sync yet, say):
        // A isn't fetched, and isn't back.
        assert_eq!(t.go(t.answer(hist)), vec![link::get_line(B, 0)]);
        assert!(t.store.result(A).is_none());
        // Deleted on the watch: B goes here.
        t.go(piece(B, 0, b"b"));
        let out = t.engine.handle(&t.store, state(hist, None, &[B]), t.now);
        assert!(out.changed);
        // (A goes to it again.)
        assert_eq!(out.lines, vec![t.confirm(&[A])]);
        t.n = nonce(&out.lines[0]);
        assert!(t.store.results().is_empty());
        assert_eq!(t.store.part_len(B), 0);
        assert_eq!(t.store.tombstones()[B], Tombstone::Done);
        // The next sync still names A until the watch is seen without it.
        assert_eq!(t.go(Input::SyncNow), vec![sync_line(&[A.into()], None)]);
        // The answer to the sync that state had sent: the watch without A.
        let h2 = history(&[]);
        let n = t.n.clone();
        assert_eq!(
            t.go(echoing(Hist::of(&h2), None, &[B], n.as_deref())),
            vec![link::get_line(HISTORY, 0)]
        );
        t.go(piece(HISTORY, 0, &h2));
        t.go(end(HISTORY, h2.len() as i64));
        assert_eq!(t.go(Input::SyncNow), vec![sync_line(&[], None)]);
    }

    #[test]
    fn a_phone_delete_the_watch_had_forgotten_is_settled_by_an_equal_hist() {
        let mut t = T::new();
        // The watch lists only B; the phone still has A from before.
        t.store
            .merge_history(&[entry(A, 2)], Hist::default())
            .unwrap();
        let h = history(&[entry(B, 1)]);
        let hist = t.history(&[entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(end(B, -1));
        assert_eq!(t.store.watch_history().listed, vec![B]);
        assert!(t.store.result(A).is_some());
        assert_eq!(
            t.go(Input::Delete(A.into())),
            vec![sync_line(&[A.into()], None)]
        );
        // The state after it: the delete's sync has no `n` (it may have
        // been dropped), so this can't be told from a state the watch sent
        // unasked, and A goes again, in answer to it.
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        assert_eq!(t.store.tombstones()[A], Tombstone::Pending);
        // The watch had nothing of A to take out of its history: the same
        // hist. A isn't listed, so the delete is done.
        assert_eq!(t.go(t.answer(hist)), Vec::<String>::new());
        assert_eq!(t.store.tombstones()[A], Tombstone::Done);
        assert_eq!(t.go(Input::SyncNow), vec![sync_line(&[], None)]);
        // One the watch still lists stays pending until it's seen without it.
        t.go(state(hist, None, &[]));
        assert_eq!(
            t.go(Input::Delete(B.into())),
            vec![sync_line(&[B.into()], None)]
        );
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[B])]);
        t.go(t.answer(hist));
        assert_eq!(t.store.tombstones()[B], Tombstone::Pending);
    }

    #[test]
    fn a_delete_that_never_reached_the_watch_isnt_settled_by_a_state_it_sends_unasked() {
        let mut t = T::new();
        // The watch lists only B; the phone still has A, which the watch
        // pushed out of its 30 (its log file is still there).
        t.store
            .merge_history(&[entry(A, 2)], Hist::default())
            .unwrap();
        let h = history(&[entry(B, 1)]);
        let hist = t.history(&[entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(end(B, -1));
        // A deleted while the watch is away: Gadgetbridge drops the line.
        assert_eq!(
            t.go(Input::Delete(A.into())),
            vec![sync_line(&[A.into()], None)]
        );
        t.now += 3_600_000;
        // The watch comes back and says state unasked (NRF.on("connect")),
        // its hist as it was. That says nothing about A: A goes now.
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        assert_eq!(t.store.pending_deletes(), vec![A.to_string()]);
        assert_eq!(t.engine.progress().words(), "Asking the watch...");
        // Gone again before it answered: the next state it sends, a while
        // later, is no answer either.
        t.now += 3_600_000;
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        assert_eq!(t.store.tombstones()[A], Tombstone::Pending);
        // Nor is one a few seconds later (the link dropped and came back,
        // or a test ended): it doesn't echo the sync's n.
        t.now += 5_000;
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        assert_eq!(t.store.tombstones()[A], Tombstone::Pending);
        // The answer: done, and the round goes on.
        assert_eq!(t.go(t.answer(hist)), Vec::<String>::new());
        assert_eq!(t.store.tombstones()[A], Tombstone::Done);
        assert_eq!(t.engine.progress().words(), "Up to date");
        // With nothing pending, a state is a round straight away.
        assert_eq!(t.go(state(hist, None, &[])), Vec::<String>::new());
    }

    #[test]
    fn an_answer_counts_for_the_deletes_its_sync_carried() {
        let mut t = T::new();
        // The phone has A and B, which the watch has forgotten; it lists
        // nothing.
        t.store
            .merge_history(&[entry(A, 2), entry(B, 1)], Hist::default())
            .unwrap();
        let h = history(&[]);
        let hist = t.history(&[]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(Input::Delete(A.into()));
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        // B deleted before the answer: the answer to the sync carrying
        // only A doesn't settle B's delete, which goes now.
        assert_eq!(
            t.go(Input::Delete(B.into())),
            vec![sync_line(&t.store.pending_deletes(), None)]
        );
        assert_eq!(t.go(t.answer(hist)), vec![t.confirm(&[A, B])]);
        assert_eq!(t.store.pending_deletes(), vec![A, B]);
        let both = t.n.clone();
        // The delete's own sync is answered next (with no n): another
        // sync goes.
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A, B])]);
        // Then the answer to the one before it: it carried both, so both
        // are done, though another went after it.
        assert_eq!(
            t.go(echoing(hist, None, &[], both.as_deref())),
            Vec::<String>::new()
        );
        assert_eq!(t.store.pending_deletes(), Vec::<String>::new());
        assert_eq!(t.store.tombstones()[A], Tombstone::Done);
        assert_eq!(t.store.tombstones()[B], Tombstone::Done);
        // A late answer to the last one starts a round, nothing more.
        assert_eq!(t.go(t.answer(hist)), Vec::<String>::new());
    }

    #[test]
    fn a_watch_from_before_n_is_answered_within_the_wait() {
        let mut t = T::new();
        t.store
            .merge_history(&[entry(A, 2)], Hist::default())
            .unwrap();
        let h = history(&[]);
        let hist = t.history(&[]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(Input::Delete(A.into()));
        // Its states never echo n: one long after the sync is no answer...
        assert_eq!(t.go(echoing(hist, None, &[], None)), vec![t.confirm(&[A])]);
        t.now += ANSWER_WAIT_MS + 1;
        assert_eq!(t.go(echoing(hist, None, &[], None)), vec![t.confirm(&[A])]);
        // ...one soon after it is taken as the answer, as before n, so the
        // deletes settle rather than going back and forth for ever.
        t.now += 1_000;
        assert_eq!(t.go(echoing(hist, None, &[], None)), Vec::<String>::new());
        assert_eq!(t.store.tombstones()[A], Tombstone::Done);
    }

    #[test]
    fn a_history_fetched_before_a_delete_doesnt_settle_it() {
        let mut t = T::new();
        // The phone has A, which the watch has forgotten (pushed out of its
        // 30); the watch lists B.
        t.store
            .merge_history(&[entry(A, 2)], Hist::default())
            .unwrap();
        let h = history(&[entry(B, 1)]);
        t.history(&[entry(B, 1)]);
        // A deleted while that history is on its way: the history can't
        // know of it, so A stays pending, and goes at the next state.
        t.go(Input::Delete(A.into()));
        assert_eq!(
            t.go(end(HISTORY, h.len() as i64)),
            vec![link::get_line(B, 0)]
        );
        assert_eq!(t.store.tombstones()[A], Tombstone::Pending);
        let hist = Hist::of(&h);
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        t.go(t.answer(hist));
        assert_eq!(t.store.tombstones()[A], Tombstone::Done);
    }

    #[test]
    fn a_delete_goes_to_the_watch_when_it_says_state_unasked() {
        let mut t = T::new();
        let h = history(&[entry(A, 2), entry(B, 1)]);
        let hist = t.history(&[entry(A, 2), entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(end(A, -1));
        t.go(end(B, -1));
        // Deleted while the watch is away (the line is dropped), the app
        // then closed: no Opened, no Sync watch.
        t.go(Input::Delete(A.into()));
        // The watch reconnects to Gadgetbridge and says state, A still in
        // its history: the delete goes with the answer, not a get.
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        // The watch deletes A and answers: its new history, fetched, has no
        // A, so the delete is done.
        let h2 = history(&[entry(B, 1)]);
        assert_eq!(
            t.go(t.answer(Hist::of(&h2))),
            vec![link::get_line(HISTORY, 0)]
        );
        t.go(piece(HISTORY, 0, &h2));
        assert_eq!(t.go(end(HISTORY, h2.len() as i64)), Vec::<String>::new());
        assert_eq!(t.store.tombstones()[A], Tombstone::Done);
        assert_eq!(t.go(Input::SyncNow), vec![sync_line(&[], None)]);
        // A test ending while one is pending sends it the same way.
        t.go(Input::Delete(B.into()));
        let run = "beeptest.1781500000.csv";
        assert_eq!(
            t.go(state(Hist::of(&h2), Some(run), &[])),
            Vec::<String>::new(),
            "not while a test runs"
        );
        assert_eq!(t.go(state(Hist::of(&h2), None, &[])), vec![t.confirm(&[B])]);
    }

    #[test]
    fn deleting_the_log_being_fetched_ends_the_round() {
        let mut t = T::new();
        let h = history(&[entry(A, 2), entry(B, 1)]);
        t.history(&[entry(A, 2), entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(piece(A, 0, b"abc"));
        assert_eq!(t.engine.progress().words(), "Fetching 1 of 2 logs...");
        // The watch went out of range (which is why A is still arriving),
        // and A is deleted here.
        assert_eq!(
            t.go(Input::Delete(A.into())),
            vec![sync_line(&[A.into()], None)]
        );
        assert_eq!(t.engine.progress().words(), "Asking the watch...");
        for _ in 0..(ANSWER_WAIT_MS / 1000) {
            t.now += 1000;
            assert_eq!(t.go(Input::Tick), Vec::<String>::new());
        }
        assert_eq!(t.engine.progress(), &Progress::NoAnswer);
        assert!(!t.engine.progress().active());
        // Sync watch asks again, and says so the same way.
        t.go(Input::SyncNow);
        t.now += ANSWER_WAIT_MS;
        t.go(Input::Tick);
        assert_eq!(t.engine.progress(), &Progress::NoAnswer);
        // A delete of another result leaves a fetch under way showing.
        let hist = t.store.watch_history().hist;
        assert_eq!(t.go(state(hist, None, &[])), vec![t.confirm(&[A])]);
        assert_eq!(t.go(t.answer(hist)), vec![link::get_line(B, 0)]);
        t.go(Input::Delete("beeptest.1.csv".into()));
        assert_eq!(t.engine.progress().words(), "Fetching the log...");
    }

    #[test]
    fn a_log_that_cant_be_marked_is_given_up_on_not_asked_for_forever() {
        let mut t = T::new();
        let h = history(&[entry(A, 2), entry(B, 1)]);
        t.history(&[entry(A, 2), entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        // The phone's storage can't take a write of results.json.
        let tmp = t.store.dir().join("results.json.tmp");
        std::fs::create_dir(&tmp).unwrap();
        std::fs::write(tmp.join("x"), b"x").unwrap();
        assert!(t.store.set_no_log(A).is_err(), "the write fails");
        // The watch hasn't got A's log: on to B, and A isn't asked for
        // again this round.
        assert_eq!(t.go(end(A, -1)), vec![link::get_line(B, 0)]);
        assert_eq!(t.go(end(A, -1)), Vec::<String>::new());
        assert_eq!(t.go(end(B, -1)), Vec::<String>::new());
        assert!(
            matches!(t.engine.progress(), Progress::Done { failed, .. } if failed == &[A, B]),
            "{:?}",
            t.engine.progress()
        );
        // A piece past the cap, the same.
        let hist = t.store.watch_history().hist;
        t.store
            .append_part(A, &vec![b'x'; MAX_LOG as usize - 10])
            .unwrap();
        t.go(state(hist, None, &[]));
        assert_eq!(
            t.go(piece(A, MAX_LOG - 10, &[b'y'; 11])),
            vec![link::get_line(B, 0)]
        );
        assert_eq!(t.go(end(A, -1)), Vec::<String>::new());
    }

    #[test]
    fn the_waits_count_from_now_when_the_clock_is_set_back() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(piece(A, 0, b"abc"));
        // Set back an hour, then the watch goes out of range.
        t.now -= 3_600_000;
        let mut asked = 0;
        for _ in 0..(STALL_MS / 1000 + 1) {
            t.now += 1000;
            asked += t.go(Input::Tick).len();
        }
        assert_eq!(asked, 1, "asked for again after 10 s, not an hour");
        // The answer's wait too.
        let mut t = T::new();
        t.go(Input::SyncNow);
        t.now -= 3_600_000;
        for _ in 0..(ANSWER_WAIT_MS / 1000 + 1) {
            t.now += 1000;
            t.go(Input::Tick);
        }
        assert_eq!(t.engine.progress(), &Progress::NoAnswer);
    }

    #[test]
    fn a_shorter_file_starts_again_and_a_huge_one_is_refused() {
        let mut t = T::new();
        let h = history(&[entry(A, 2), entry(B, 1)]);
        t.history(&[entry(A, 2), entry(B, 1)]);
        t.go(end(HISTORY, h.len() as i64));
        t.store.append_part(A, b"0123456789").unwrap();
        t.go(piece(A, 0, b"zz"));
        // The watch's file is 4 bytes: what's here is wrong, from 0.
        assert_eq!(t.go(end(A, 4)), vec![link::get_line(A, 0)]);
        assert_eq!(t.store.part_len(A), 0);
        t.go(piece(A, 0, b"abcd"));
        assert_eq!(t.go(end(A, 4)), vec![link::get_line(B, 0)]);
        // B says it's past the cap: not fetched this round, but not marked
        // (anyone can send a logend).
        assert_eq!(t.go(end(B, MAX_LOG as i64 + 1)), Vec::<String>::new());
        assert_eq!(t.store.log_state(B), LogState::Missing);
        assert_eq!(t.engine.progress().words(), "Couldn't fetch 1 log");
    }

    #[test]
    fn a_piece_past_the_cap_refuses_the_log() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        let big = vec![b'x'; MAX_LOG as usize - 10];
        t.store.append_part(A, &big).unwrap();
        t.go(state(t.store.watch_history().hist, None, &[]));
        t.go(piece(A, MAX_LOG - 10, &[b'y'; 11]));
        assert_eq!(t.store.log_state(A), LogState::NoLog);
        assert_eq!(t.store.part_len(A), 0);
        assert!(matches!(t.engine.progress(), Progress::Done { .. }));
    }

    #[test]
    fn the_watchs_speeds_are_kept_when_it_has_them() {
        let mut t = T::new();
        let Input::Watch(WatchEvent::State(s)) = state(Hist::default(), None, &[]) else {
            unreachable!()
        };
        t.go(Input::Watch(WatchEvent::State(State {
            p: Some(Prog::Preset(2)),
            ..s.clone()
        })));
        assert_eq!(t.store.watch_state().p, Some(Prog::Preset(2)));
        // A watch app without the Speeds setting (installed over, say).
        t.go(Input::Watch(WatchEvent::State(s)));
        assert_eq!(t.store.watch_state().p, None);
        assert_eq!(t.store.watch_state().m, Some(20));
    }

    #[test]
    fn set_watch_lines() {
        let mut t = T::new();
        assert_eq!(
            t.go(Input::SetWatch {
                m: Some(15),
                gps: None,
                p: None
            }),
            vec![link::set_line(Some(15), None, None)]
        );
        assert_eq!(
            t.go(Input::SetWatch {
                m: Some(17),
                gps: Some(true),
                p: None
            }),
            vec![link::set_line(None, Some(true), None)]
        );
        assert_eq!(
            t.go(Input::SetWatch {
                m: None,
                gps: None,
                p: Some(Prog::Preset(2))
            }),
            vec![link::set_line(None, None, Some(Prog::Preset(2)))]
        );
        assert_eq!(
            t.go(Input::SetWatch {
                m: Some(20),
                gps: None,
                p: Some(Prog::Preset(4))
            }),
            vec![link::set_line(Some(20), None, None)]
        );
        assert_eq!(
            t.go(Input::SetWatch {
                m: Some(17),
                gps: None,
                p: Some(Prog::Preset(9))
            }),
            Vec::<String>::new()
        );
        // The police test to a watch without it: only its course, 15 m.
        assert_eq!(
            t.go(Input::SetWatch {
                m: Some(20),
                gps: None,
                p: Some(Prog::POLICE)
            }),
            vec![link::set_line(Some(15), None, None)]
        );
        // Then another course on its own: the standard speeds again (the
        // phone's own; this watch never had the police test).
        assert_eq!(
            t.go(Input::SetWatch {
                m: Some(20),
                gps: None,
                p: None
            }),
            vec![link::set_line(Some(20), None, Some(Prog::STANDARD))]
        );
        assert_eq!(t.store.test_settings().p, Prog::STANDARD);
    }

    #[test]
    fn a_restart_carries_on() {
        let mut t = T::new();
        let h = history(&[entry(A, 2)]);
        let hist = t.history(&[entry(A, 2)]);
        t.go(end(HISTORY, h.len() as i64));
        t.go(piece(A, 0, b"start,"));
        // The app is killed: a new engine, the store opened again.
        let dir = t.store.dir().to_path_buf();
        t.engine = Engine::new();
        t.store = Store::open(&dir).unwrap();
        assert_eq!(t.engine.progress(), &Progress::Idle);
        assert_eq!(t.engine.progress().words(), "");
        // A piece of the old transfer arriving now is ignored.
        t.go(piece(A, 6, b"1,0,20\n"));
        assert_eq!(t.store.part_len(A), 6);
        // The next state carries on from the partial.
        assert_eq!(t.go(state(hist, None, &[])), vec![link::get_line(A, 6)]);
        t.go(piece(A, 6, b"1,0,20\n"));
        t.go(end(A, 13));
        assert_eq!(
            std::fs::read(t.store.log_path(A)).unwrap(),
            b"start,1,0,20\n"
        );
    }

    #[test]
    fn progress_words() {
        let logs = |n, of| Progress::Logs {
            n,
            of,
            f: A.into(),
            got: 0,
        };
        assert_eq!(logs(1, 1).words(), "Fetching the log...");
        assert_eq!(logs(2, 3).words(), "Fetching 2 of 3 logs...");
        assert_eq!(
            Progress::Done {
                at_ms: 0,
                failed: vec![A.into(), B.into()]
            }
            .words(),
            "Couldn't fetch 2 logs"
        );
        assert!(logs(1, 1).active() && Progress::History { got: 0 }.active());
        assert!(!Progress::Busy.active() && !Progress::Idle.active());
    }

    /// A `state` with the watch's settings, from a watch app with the live
    /// link or not.
    #[test]
    fn a_state_without_the_test_followed_ends_it_and_the_sync_settles_it() {
        let followed = |t: &mut T, f: &str| {
            t.go(says(20, false, Some(Prog::STANDARD), true));
            t.go(Input::Test(run::Input::Page(true)));
            t.go(Input::Watch(WatchEvent::Live(link::Live::Run(
                link::LiveRun {
                    mt: false,
                    mw: false,
                    f: f.into(),
                    m: 20,
                    p: Prog::STANDARD,
                    gps: false,
                    t: 30.0,
                    bpm: 140,
                    gs: None,
                    sh: None,
                    ps: None,
                    miss: None,
                    late: None,
                    tm: 0,
                },
            ))));
            t.go(Input::Test(run::Input::Page(false)));
            assert!(t.engine.test_active());
        };
        let snap = |t: &T| {
            t.engine.test_snapshot(
                t.now as f64 / 1000.0,
                &t.store.watch_state(),
                &t.store.test_settings(),
            )
        };
        // Cancelled on the watch while the page was away: its state has no
        // test, and the round it starts finds no result.
        let mut t = T::new();
        followed(&mut t, A);
        t.now += 60_000;
        t.go(state(Hist::default(), None, &[]));
        assert!(!t.engine.test_active());
        let s = snap(&t);
        assert!(
            s.phase == run::Phase::Ready && s.cancelled_on_watch,
            "{s:?}"
        );
        // Saved there: the round brings its result, and the score is the
        // watch's.
        let mut t = T::new();
        followed(&mut t, A);
        t.now += 60_000;
        let h = history(&[entry(A, 2)]);
        let lines = t.go(state(Hist::of(&h), None, &[]));
        // (beeptest-live off too: the page is away and the test over.)
        assert!(lines.contains(&link::get_line(HISTORY, 0)), "{lines:?}");
        t.go(piece(HISTORY, 0, &h));
        let r = snap(&t).result.unwrap();
        assert!(r.unheard, "{r:?}");
        t.go(end(HISTORY, h.len() as i64));
        t.go(piece(A, 0, b"start,1,0,20,0\n"));
        t.go(end(A, 15));
        let r = snap(&t).result.unwrap();
        assert!(!r.unheard, "{r:?}");
        assert_eq!((r.score.level, r.score.shuttle, r.dist), (2, 1, 160));
    }

    fn says(m: u32, gps: bool, p: Option<Prog>, live: bool) -> Input {
        let Input::Watch(WatchEvent::State(s)) = state(Hist::default(), None, &[]) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State {
            m,
            gps,
            p,
            live,
            ..s
        }))
    }

    fn set(m: Option<u32>, p: Option<Prog>, gps: Option<bool>, beep: Option<bool>) -> Input {
        Input::SetTest { m, p, gps, beep }
    }

    /// A `state` with Auto stop `miss` (`None`: a watch app without it).
    fn says_miss(miss: Option<u8>) -> Input {
        let Input::Watch(WatchEvent::State(s)) = says(20, false, Some(Prog::STANDARD), true) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State { miss, ..s }))
    }

    #[test]
    fn auto_stop_goes_to_the_watch_and_comes_from_it_and_waits_for_an_older_one() {
        let mut t = T::new();
        assert_eq!(
            t.store.test_settings().miss,
            link::DEFAULT_MISS,
            "2 at first"
        );
        // The watch's becomes the phone's while none is pending.
        t.go(says_miss(Some(3)));
        assert_eq!(t.store.test_settings().miss, 3);
        assert!(!t.store.test_settings_pending().1.any());
        // Changed on the phone: sent at once, pending until the watch says it.
        assert_eq!(t.go(Input::SetMiss(0)), [link::miss_line(0)]);
        assert_eq!(
            link::miss_line(0),
            "\u{10}GB({\"t\":\"beeptest-set\",\"miss\":0})\n"
        );
        assert!(t.store.test_settings_pending().1.miss);
        let lines = t.go(says_miss(Some(3)));
        assert!(lines.contains(&link::miss_line(0)), "sent again: {lines:?}");
        assert_eq!(t.store.test_settings().miss, 0);
        let lines = t.go(says_miss(Some(0)));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert!(!t.store.test_settings_pending().1.any());
        // Changed on the watch since: the watch's.
        t.go(says_miss(Some(4)));
        assert_eq!(t.store.test_settings().miss, 4);
        // At most 5.
        assert_eq!(t.go(Input::SetMiss(9)), [link::miss_line(5)]);
        t.go(says_miss(Some(5)));
        // A watch app without turn detection: nothing sent, kept pending
        // for when it's updated, and the other settings aren't held up.
        t.go(says_miss(None));
        assert!(t.go(Input::SetMiss(1)).is_empty());
        let lines = t.go(says_miss(None));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert_eq!(t.store.test_settings_pending().0.miss, 1);
        assert!(t.store.test_settings_pending().1.miss);
        // Updated (it says 2, its own first setting): the phone's goes.
        let lines = t.go(says_miss(Some(2)));
        assert!(lines.contains(&link::miss_line(1)), "{lines:?}");
        assert_eq!(t.store.test_settings().miss, 1);
        t.go(says_miss(Some(1)));
        assert!(!t.store.test_settings_pending().1.any());
        // The watch's state keeps it.
        assert_eq!(t.store.watch_state().miss, Some(1));
    }

    /// A `state` with countdown `cd` (`None`: a watch app without it).
    fn says_cd(cd: Option<u32>) -> Input {
        let Input::Watch(WatchEvent::State(s)) = says(20, false, Some(Prog::STANDARD), true) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State { cd, ..s }))
    }

    #[test]
    fn the_countdown_goes_to_the_watch_and_comes_from_it_and_waits_for_an_older_one() {
        let mut t = T::new();
        let sets = |lines: &[String]| lines.iter().any(|l| l.contains("beeptest-set"));
        assert_eq!(t.store.test_settings().cd, link::COUNTDOWN);
        // The watch's becomes the phone's while none is pending.
        t.go(says_cd(Some(5)));
        assert_eq!(t.store.test_settings().cd, 5);
        // Changed on the phone: sent, pending until the watch says it.
        assert_eq!(t.go(Input::SetCountdown(20)), [link::cd_line(20)]);
        assert!(t.store.test_settings_pending().1.cd);
        assert!(t.go(says_cd(Some(5))).contains(&link::cd_line(20)));
        assert!(!sets(&t.go(says_cd(Some(20)))));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.watch_state().cd, Some(20));
        // Changed on the watch since.
        t.go(says_cd(Some(8)));
        assert_eq!(t.store.test_settings().cd, 8);
        // Kept in range.
        assert_eq!(t.go(Input::SetCountdown(0)), [link::cd_line(1)]);
        assert_eq!(t.go(Input::SetCountdown(500)), [link::cd_line(60)]);
        // A watch app without it: nothing sent, kept for its update.
        t.go(says_cd(Some(60)));
        t.go(says_cd(None));
        assert!(t.go(Input::SetCountdown(30)).is_empty());
        assert!(!sets(&t.go(says_cd(None))));
        assert_eq!(t.store.test_settings().cd, 30);
        assert!(t.go(says_cd(Some(3))).contains(&link::cd_line(30)));
    }

    /// A `state` with Auto stop counting `mt`, `mw` (`None`: a watch app
    /// without them).
    fn says_late(late: Option<(bool, bool)>) -> Input {
        let Input::Watch(WatchEvent::State(s)) = says(20, false, Some(Prog::STANDARD), true) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State {
            mt: late.map(|l| l.0),
            mw: late.map(|l| l.1),
            ..s
        }))
    }

    #[test]
    fn auto_stops_counting_goes_to_the_watch_and_comes_from_it_and_waits_for_an_older_one() {
        let mut t = T::new();
        let get = |t: &T| {
            let s = t.store.test_settings();
            (s.mt, s.mw)
        };
        assert_eq!(get(&t), (false, false), "in a row, stopping, at first");
        t.go(says_late(Some((true, false))));
        assert_eq!(get(&t), (true, false));
        assert!(!t.store.test_settings_pending().1.any());
        // Changed on the phone: sent at once, pending until the watch says it.
        assert_eq!(
            t.go(Input::SetLate {
                mt: false,
                mw: true
            }),
            [link::late_line(false, true)]
        );
        assert!(t.store.test_settings_pending().1.late);
        let lines = t.go(says_late(Some((true, false))));
        assert!(
            lines.contains(&link::late_line(false, true)),
            "sent again: {lines:?}"
        );
        let lines = t.go(says_late(Some((false, true))));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert!(!t.store.test_settings_pending().1.any());
        // A watch app without them: nothing sent, kept pending, and the
        // other settings aren't held up.
        t.go(says_late(None));
        assert!(
            t.go(Input::SetLate {
                mt: true,
                mw: false
            })
            .is_empty()
        );
        let lines = t.go(says_late(None));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert!(t.store.test_settings_pending().1.late);
        // Updated (it says its own first settings): the phone's go.
        let lines = t.go(says_late(Some((false, false))));
        assert!(lines.contains(&link::late_line(true, false)), "{lines:?}");
        t.go(says_late(Some((true, false))));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(
            (t.store.watch_state().mt, t.store.watch_state().mw),
            (Some(true), Some(false))
        );
    }

    /// The shuttle beeps' bit goes to a watch app that takes it (0.0.20
    /// on); to an older one, the setting without it, and its `state`
    /// without it doesn't undo the phone's.
    #[test]
    fn the_shuttle_beeps_bit_goes_only_to_a_watch_that_takes_it() {
        let q = link::TM_QUIET | link::TM_ON | link::DEFAULT_TM;
        let on = link::TM_ON | link::DEFAULT_TM;
        let says_from = |version: &str, tm: u32| {
            let Input::Watch(WatchEvent::State(s)) = says_tm(Some(tm)) else {
                unreachable!()
            };
            Input::Watch(WatchEvent::State(State {
                version: version.into(),
                ..s
            }))
        };
        // 0.0.20: all of it.
        let mut t = T::new();
        t.go(says_from("0.0.20", on));
        assert_eq!(t.go(Input::SetTreadmill(q)), [link::tm_line(q)]);
        t.go(says_from("0.0.20", q));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.test_settings().tm, q);
        // 0.0.19: without the bit; its state settles it, the phone's kept.
        let mut t = T::new();
        t.go(says_from("0.0.19", on));
        assert_eq!(t.go(Input::SetTreadmill(q)), [link::tm_line(on)]);
        let lines = t.go(says_from("0.0.19", on));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.test_settings().tm, q);
        // Changed on that watch since (off): the watch's, with the bit.
        t.go(says_from("0.0.19", on & !link::TM_ON));
        assert_eq!(t.store.test_settings().tm, q & !link::TM_ON);
        // A share of the braking: to that watch, all of it (it has no
        // share); the phone's kept.
        let half = link::with_brake_pct(on, 50);
        assert_eq!(t.go(Input::SetTreadmill(half)), [link::tm_line(on)]);
        t.go(says_from("0.0.19", on));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.test_settings().tm, half);
        // To 0.0.20, all of it.
        t.go(says_from("0.0.20", half));
        let fifth = link::with_brake_pct(on, 20);
        assert_eq!(t.go(Input::SetTreadmill(fifth)), [link::tm_line(fifth)]);
    }

    /// A `state` with the treadmill setting `tm` (`None`: a watch app
    /// without it).
    fn says_tm(tm: Option<u32>) -> Input {
        let Input::Watch(WatchEvent::State(s)) = says(20, false, Some(Prog::STANDARD), true) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State { tm, ..s }))
    }

    /// A switch tapped twice quickly: the watch's answer to the first
    /// comes after the second, and it isn't a change made on the watch, so
    /// the second stands (it went to the watch too, and its answer settles
    /// it). Once settled, a change on the watch is the watch's again.
    #[test]
    fn the_watch_answering_the_first_of_two_quick_taps_keeps_the_second() {
        let mut t = T::new();
        let each = link::TM_ON | link::DEFAULT_TM;
        let fixed = link::with_fixed(each, Some(10));
        t.go(says_tm(Some(each)));
        assert_eq!(t.go(Input::SetTreadmill(fixed)), [link::tm_line(fixed)]);
        assert_eq!(t.go(Input::SetTreadmill(each)), [link::tm_line(each)]);
        // The first one's answer.
        t.go(says_tm(Some(fixed)));
        assert_eq!(t.store.test_settings().tm, each, "the second stands");
        assert!(t.store.test_settings_pending().1.tm);
        // The second one's.
        t.go(says_tm(Some(each)));
        assert_eq!(t.store.test_settings().tm, each);
        assert!(!t.store.test_settings_pending().1.any());
        // Then turned on on the watch: the watch's, though the phone sent
        // it before.
        t.go(says_tm(Some(fixed)));
        assert_eq!(t.store.test_settings().tm, fixed);
        // GPS speed the same way.
        let mut t = T::new();
        t.go(says(20, false, Some(Prog::STANDARD), true));
        t.go(set(None, None, Some(true), None));
        t.go(set(None, None, Some(false), None));
        t.go(says(20, true, Some(Prog::STANDARD), true));
        assert!(!t.store.test_settings().gps, "the second stands");
        t.go(says(20, false, Some(Prog::STANDARD), true));
        assert!(!t.store.test_settings_pending().1.any());
        assert!(!t.store.test_settings().gps);
    }

    /// A `state` from a watch app that says `sn`: the last one it took.
    fn named(tm: u32, gps: bool, sn: &str) -> Input {
        let Input::Watch(WatchEvent::State(s)) = says(20, gps, Some(Prog::STANDARD), true) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State {
            version: "0.0.25".into(),
            tm: Some(tm),
            sn: Some(sn.into()),
            ..s
        }))
    }

    /// The one line sent, a `beeptest-set` with an `sn`: the `sn`.
    fn sn_of(lines: &[String]) -> String {
        let [line] = lines else {
            panic!("one line: {lines:?}")
        };
        let (_, sn) = line.split_once("\"sn\":\"").expect(line);
        let sn = sn.trim_end_matches("\"})\n");
        assert_eq!(*line, link::tagged(&link::untagged(line), sn));
        sn.to_string()
    }

    const EACH: u32 = link::TM_ON | link::DEFAULT_TM;

    fn tm_pending(t: &T) -> (u32, bool) {
        (
            t.store.test_settings().tm,
            t.store.test_settings_pending().1.tm,
        )
    }

    /// To a watch that says `sn`, each change goes with a new one, and
    /// only its answer to the last settles the setting: the answers to
    /// earlier taps, whatever they say (the same as the phone's too),
    /// leave the phone's as it is.
    #[test]
    fn a_watchs_answers_to_earlier_taps_say_so_by_their_sn() {
        let mut t = T::new();
        let fixed = link::with_fixed(EACH, Some(10));
        assert_eq!(t.go(named(EACH, false, "")), [] as [String; 0]);
        let lines = t.go(Input::SetTreadmill(fixed));
        let a = sn_of(&lines);
        assert_eq!(a, t.now.to_string(), "the time");
        assert_eq!(lines, [link::tagged(&link::tm_line(fixed), &a)]);
        let b = sn_of(&t.go(Input::SetTreadmill(EACH)));
        let c = sn_of(&t.go(Input::SetTreadmill(fixed)));
        let d = sn_of(&t.go(Input::SetTreadmill(EACH)));
        let all: Vec<i64> = [&a, &b, &c, &d].map(|n| n.parse().unwrap()).into();
        assert!(all.is_sorted_by(|x, y| x < y), "{all:?}");
        for (tm, sn) in [(fixed, &a), (EACH, &b), (fixed, &c)] {
            assert_eq!(t.go(named(tm, false, sn)), [] as [String; 0]);
            assert_eq!(tm_pending(&t), (EACH, true), "after {sn}");
        }
        assert_eq!(t.go(named(EACH, false, &d)), [] as [String; 0]);
        assert_eq!(tm_pending(&t), (EACH, false));
        // Then changed on the watch: the watch's.
        t.go(named(fixed, false, &d));
        assert_eq!(tm_pending(&t), (fixed, false));
        // Two in the same millisecond: one past the last.
        let mut t = T::new();
        t.go(named(EACH, false, ""));
        let a: i64 = sn_of(&t.go(Input::SetTreadmill(fixed))).parse().unwrap();
        t.now -= 50;
        let b = sn_of(&t.go(set(None, None, Some(true), None)));
        assert_eq!(b, (a + 1).to_string());
    }

    /// A line that didn't reach the watch: its next `state` says the `sn`
    /// it said before, and the phone's goes again with a new one, as often
    /// as it takes. A change on the watch meanwhile is the watch's.
    #[test]
    fn a_lost_line_goes_again_with_a_new_sn_until_the_watch_says_it() {
        let mut t = T::new();
        let fixed = link::with_fixed(EACH, Some(10));
        t.go(named(EACH, false, "7"));
        let mut last = sn_of(&t.go(Input::SetTreadmill(fixed)));
        for _ in 0..SET_TRIES + 3 {
            let again = sn_of(&t.go(named(EACH, false, "7")));
            assert!(again.parse::<i64>().unwrap() > last.parse::<i64>().unwrap());
            assert_eq!(tm_pending(&t), (fixed, true));
            last = again;
        }
        // (Any of them settles it: they all carry the phone's value.)
        assert_eq!(t.go(named(fixed, false, &last)), [] as [String; 0]);
        assert_eq!(tm_pending(&t), (fixed, false));
        // Changed on the watch before the line got there.
        let quiet = EACH | link::TM_QUIET;
        t.go(Input::SetTreadmill(EACH));
        assert_eq!(t.go(named(quiet, false, &last)), [] as [String; 0]);
        assert_eq!(tm_pending(&t), (quiet, false));
        // Another phone's line taken (an `sn` that isn't this phone's):
        // this phone's may be on its way, so it waits for the next.
        let mut t = T::new();
        t.go(named(EACH, false, ""));
        t.go(Input::SetTreadmill(fixed));
        assert_eq!(t.go(named(EACH, false, "12345")), [] as [String; 0]);
        assert_eq!(tm_pending(&t), (fixed, true));
        let again = sn_of(&t.go(named(EACH, false, "12345")));
        t.go(named(fixed, false, &again));
        assert_eq!(tm_pending(&t), (fixed, false));
    }

    /// The watch's answer to the phone's line, with another value: it
    /// didn't take it (or it was changed there since), and the watch's
    /// stands; nothing goes again.
    #[test]
    fn what_the_watch_says_with_the_lines_sn_stands() {
        let mut t = T::new();
        let fixed = link::with_fixed(EACH, Some(10));
        t.go(named(EACH, false, ""));
        let a = sn_of(&t.go(Input::SetTreadmill(fixed)));
        assert_eq!(t.go(named(EACH, false, &a)), [] as [String; 0]);
        assert_eq!(tm_pending(&t), (EACH, false));
    }

    /// Two settings changed, a line each. The answer to the second says
    /// nothing of the first by its `sn`, but lines arrive in order: with
    /// the first one's value in it the first is settled too (its answer
    /// was lost), and without, the first line was lost and goes again:
    /// the watch's old value isn't taken for a change there.
    #[test]
    fn a_later_lines_sn_settles_an_earlier_setting_only_by_its_value() {
        let mut t = T::new();
        let fixed = link::with_fixed(EACH, Some(10));
        t.go(named(EACH, false, ""));
        t.go(Input::SetTreadmill(fixed));
        let b = sn_of(&t.go(set(None, None, Some(true), None)));
        assert_eq!(t.go(named(fixed, true, &b)), [] as [String; 0]);
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.test_settings().tm, fixed);
        // The first one lost.
        t.go(Input::SetTreadmill(EACH));
        let d = sn_of(&t.go(set(None, None, Some(false), None)));
        let lines = t.go(named(fixed, false, &d));
        let e = sn_of(&lines);
        assert_eq!(lines, [link::tagged(&link::tm_line(EACH), &e)]);
        assert_eq!(tm_pending(&t), (EACH, true));
        assert!(!t.store.test_settings_pending().1.gps);
        assert_eq!(t.go(named(EACH, false, &e)), [] as [String; 0]);
        assert!(!t.store.test_settings_pending().1.any());
    }

    /// Pending from before the app started (nothing of it on its way):
    /// the first `state` has it sent, whatever `sn` it says, and its
    /// answer settles it.
    #[test]
    fn a_setting_pending_from_before_goes_at_the_first_state() {
        let mut t = T::new();
        let fixed = link::with_fixed(EACH, Some(10));
        t.go(named(EACH, false, "5"));
        t.go(Input::SetTreadmill(fixed));
        t.engine = Engine::new();
        let a = sn_of(&t.go(named(EACH, false, "6")));
        assert_eq!(tm_pending(&t), (fixed, true));
        t.go(named(fixed, false, &a));
        assert_eq!(tm_pending(&t), (fixed, false));
    }

    #[test]
    fn treadmill_goes_to_the_watch_and_comes_from_it_and_waits_for_an_older_one() {
        let mut t = T::new();
        let on = link::TM_ON | link::DEFAULT_TM;
        assert_eq!(
            t.store.test_settings().tm,
            link::DEFAULT_TM,
            "off at first, with braking and air"
        );
        assert!(!t.store.test_settings().treadmill());
        // The watch's becomes the phone's while none is pending.
        t.go(says_tm(Some(on)));
        assert!(t.store.test_settings().treadmill());
        assert!(!t.store.test_settings_pending().1.any());
        // Changed on the phone (an option off): sent at once, pending
        // until the watch says it.
        assert_eq!(t.go(Input::SetTreadmill(5)), [link::tm_line(5)]);
        assert_eq!(
            link::tm_line(5),
            "\u{10}GB({\"t\":\"beeptest-set\",\"tm\":5})\n"
        );
        assert!(t.store.test_settings_pending().1.tm);
        let lines = t.go(says_tm(Some(on)));
        assert!(lines.contains(&link::tm_line(5)), "sent again: {lines:?}");
        assert_eq!(t.store.test_settings().tm, 5);
        let lines = t.go(says_tm(Some(5)));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert!(!t.store.test_settings_pending().1.any());
        // Changed on the watch since (off, keeping the options): the
        // watch's.
        t.go(says_tm(Some(4)));
        assert_eq!(t.store.test_settings().tm, 4);
        // A fixed incline and a weight go in it too; one the watch
        // wouldn't take doesn't go.
        let fixed = link::with_kg(link::with_fixed(7, Some(20)), 80);
        assert_eq!(t.go(Input::SetTreadmill(fixed)), [link::tm_line(fixed)]);
        assert_eq!(
            link::tm_line(fixed),
            "\u{10}GB({\"t\":\"beeptest-set\",\"tm\":164015})\n"
        );
        t.go(says_tm(Some(fixed)));
        assert!(t.go(Input::SetTreadmill(8 * 160)).is_empty());
        assert_eq!(t.store.test_settings().tm, fixed);
        assert!(t.go(Input::SetTreadmill(7)).len() == 1);
        t.go(says_tm(Some(7)));
        // A watch app without it: nothing sent, kept pending for when it's
        // updated, and the other settings aren't held up.
        t.go(says_tm(None));
        assert!(t.go(Input::SetTreadmill(1)).is_empty());
        let lines = t.go(says_tm(None));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert!(t.store.test_settings_pending().1.tm);
        // Updated (it says its own first setting): the phone's goes.
        let lines = t.go(says_tm(Some(link::DEFAULT_TM)));
        assert!(lines.contains(&link::tm_line(1)), "{lines:?}");
        assert_eq!(t.store.test_settings().tm, 1);
        t.go(says_tm(Some(1)));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.watch_state().tm, Some(1));
    }

    #[test]
    fn test_settings_go_to_the_watch_and_come_from_it() {
        let mut t = T::new();
        let custom = Prog::custom(8.5, 0.25).unwrap();
        let p2 = Some(Prog::Preset(2));
        // The watch's settings become the phone's while none is pending.
        t.go(says(15, true, Some(Prog::Preset(1)), false));
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.p, s.gps, s.beep), (15, Prog::Preset(1), true, true));
        assert!(!pending.any());
        // A change on the phone goes at once, and is pending until the
        // watch says it.
        assert_eq!(
            t.go(set(Some(20), None, None, None)),
            [link::set_line(Some(20), None, None)]
        );
        assert!(t.store.test_settings_pending().1.m);
        assert_eq!(t.store.test_settings().m, 20);
        // A state that doesn't say it yet (one crossing the change, from
        // the watch as it was): sent again, the phone's kept.
        let lines = t.go(says(15, true, Some(Prog::Preset(1)), false));
        assert!(
            lines.contains(&link::set_line(Some(20), None, None)),
            "{lines:?}"
        );
        assert_eq!(t.store.test_settings().m, 20);
        // The answer: done.
        let lines = t.go(says(20, true, Some(Prog::Preset(1)), false));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert!(!t.store.test_settings_pending().1.any());
        // Beep on the phone is the phone's alone: nothing sent.
        assert!(t.go(set(None, None, None, Some(false))).is_empty());
        assert!(!t.store.test_settings().beep);
        assert!(!t.store.test_settings_pending().1.any());
        // So are the levels on the test ring: nothing sent, nothing made
        // pending, kept as the watch's settings come.
        assert!(t.go(Input::SetRing(RingLevels::Best)).is_empty());
        assert_eq!(t.store.test_settings().ring, RingLevels::Best);
        assert!(!t.store.test_settings_pending().1.any());
        t.go(says(15, true, Some(Prog::Preset(1)), false));
        assert_eq!(t.store.test_settings().ring, RingLevels::Best);
        t.go(set(Some(20), None, None, None));
        t.go(Input::SetRing(RingLevels::Levels(12)));
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.ring), (20, RingLevels::Levels(12)));
        assert!(pending.m, "the course still pending");
        t.go(says(20, true, Some(Prog::Preset(1)), false));
        assert_eq!(t.store.test_settings().ring, RingLevels::Levels(12));
        // And Police role levels on the rings: off at first; on (with
        // speeds that aren't the police test's), nothing sent, nothing made
        // pending, kept through the watch's states and beside a change that
        // goes to it.
        assert!(!t.store.test_settings().roles);
        assert!(t.go(Input::SetRoles(true)).is_empty());
        assert!(t.store.test_settings().roles);
        assert!(!t.store.test_settings_pending().1.any());
        assert!(t.go(Input::SetRoles(true)).is_empty(), "the same again");
        t.go(says(20, true, Some(Prog::Preset(1)), false));
        assert!(t.store.test_settings().roles);
        t.go(set(Some(15), None, None, None));
        assert!(t.go(Input::SetRoles(false)).is_empty());
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.roles, s.ring), (15, false, RingLevels::Levels(12)));
        assert!(pending.m, "the course still pending");
        t.go(says(15, true, Some(Prog::Preset(1)), false));
        assert!(!t.store.test_settings().roles);
        assert!(!t.store.test_settings_pending().1.any());
        t.go(set(Some(20), None, None, None));
        t.go(says(20, true, Some(Prog::Preset(1)), false));
        assert!(!t.store.test_settings_pending().1.any());
        // Rounder test buttons too: nothing sent, nothing pending.
        assert!(t.go(Input::SetRound(false)).is_empty());
        assert!(!t.store.test_settings().round);
        assert!(!t.store.test_settings_pending().1.any());
        // And its bell: the same.
        assert!(t.store.test_settings().bell);
        assert!(t.go(Input::SetBell(false)).is_empty());
        assert!(!t.store.test_settings().bell);
        assert!(!t.store.test_settings_pending().1.any());
        assert!(t.go(Input::SetBell(false)).is_empty(), "the same again");
        t.go(says(20, true, Some(Prog::Preset(1)), false));
        assert!(!t.store.test_settings().bell);
        t.go(set(Some(15), None, None, None));
        assert!(t.go(Input::SetBell(true)).is_empty());
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.bell, s.roles), (15, true, false));
        assert!(pending.m, "the course still pending");
        t.go(says(15, true, Some(Prog::Preset(1)), false));
        assert!(t.store.test_settings().bell);
        assert!(!t.store.test_settings_pending().1.any());
        t.go(set(Some(20), None, None, None));
        t.go(says(20, true, Some(Prog::Preset(1)), false));
        // And what's said at each new level: the same, the three together.
        let all = Say::default();
        let some = Say {
            speed: false,
            ..all
        };
        assert_eq!(t.store.test_settings().say, all);
        assert!(t.go(Input::SetSay(some)).is_empty());
        assert_eq!(t.store.test_settings().say, some);
        assert!(!t.store.test_settings_pending().1.any());
        assert!(t.go(Input::SetSay(some)).is_empty(), "the same again");
        t.go(says(20, true, Some(Prog::Preset(1)), false));
        assert_eq!(t.store.test_settings().say, some);
        t.go(set(Some(15), None, None, None));
        let none = Say {
            level: false,
            speed: false,
            bpm: false,
            role: false,
            coach: false,
        };
        assert!(t.go(Input::SetSay(none)).is_empty());
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.say, s.bell), (15, none, true));
        assert!(pending.m, "the course still pending");
        t.go(says(15, true, Some(Prog::Preset(1)), false));
        assert_eq!(t.store.test_settings().say, none);
        assert!(!t.store.test_settings_pending().1.any());
        t.go(Input::SetSay(all));
        t.go(set(Some(20), None, None, None));
        t.go(says(20, true, Some(Prog::Preset(1)), false));

        // A change made while the watch is away goes when it's back.
        t.go(set(None, None, Some(false), None));
        let lines = t.go(says(20, true, Some(Prog::Preset(1)), false));
        assert!(
            lines.contains(&link::set_line(None, Some(false), None)),
            "{lines:?}"
        );
        t.go(says(20, false, Some(Prog::Preset(1)), false));
        assert!(!t.store.test_settings_pending().1.any());
        assert!(!t.store.test_settings().gps);

        // A change made on the watch since the phone's: the later wins,
        // the watch's.
        t.go(set(Some(15), None, None, None));
        let lines = t.go(says(20, false, Some(Prog::Preset(2)), false));
        assert!(lines.contains(&link::set_line(Some(15), None, None)));
        assert_eq!(t.store.test_settings().p, Prog::Preset(2));
        t.go(says(20, false, Some(Prog::Preset(2)), false));
        t.go(says(20, true, Some(Prog::Preset(2)), false));
        // (The m still pending is sent again; the gps the watch changed
        // is taken.)
        assert!(t.store.test_settings().gps);
        // A watch that won't take it: after SET_TRIES, the watch's.
        for _ in 0..SET_TRIES {
            t.go(says(20, true, Some(Prog::Preset(2)), false));
        }
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.test_settings().m, 20);
        assert!(
            t.go(says(20, true, Some(Prog::Preset(2)), false))
                .iter()
                .all(|l| !l.contains("beeptest-set"))
        );

        // Any course and custom speeds: not to a watch without live. They
        // stay the phone's, pending, and go once it has it.
        assert_eq!(
            t.go(set(Some(18), Some(custom), None, None)),
            Vec::<String>::new()
        );
        let lines = t.go(says(20, true, p2, false));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert_eq!(
            (t.store.test_settings().m, t.store.test_settings().p),
            (18, custom)
        );
        let lines = t.go(says(20, true, p2, true));
        assert!(
            lines.contains(&link::set_line(Some(18), None, Some(custom))),
            "{lines:?}"
        );
        t.go(says(18, true, Some(custom), true));
        assert!(!t.store.test_settings_pending().1.any());
        // To a watch with live, at once.
        assert_eq!(
            t.go(set(Some(25), None, None, None)),
            [link::set_line(Some(25), None, None)]
        );
        // What isn't a course or valid speeds is left alone.
        assert_eq!(
            t.go(set(Some(4), Some(Prog::Preset(4)), None, None)),
            Vec::<String>::new()
        );
        assert_eq!(t.store.test_settings().m, 25);
    }

    /// Choosing the UK police test turns Police role levels on the rings
    /// on, on the phone or on the watch; turned off with it, it stays off
    /// through the test's other changes; choosing other speeds leaves it as
    /// it is.
    #[test]
    fn choosing_the_police_test_turns_the_role_levels_on() {
        let mut t = T::new();
        t.go(says_police(20, Some(Prog::STANDARD), true));
        assert!(!t.store.test_settings().roles);
        // On the phone.
        t.go(set(None, Some(Prog::POLICE), None, None));
        let s = t.store.test_settings();
        assert_eq!((s.m, s.p, s.roles), (15, Prog::POLICE, true));
        t.go(says_police(15, Some(Prog::POLICE), true));
        // Off with it: the police test again, or Beep on the phone, keeps it
        // off.
        t.go(Input::SetRoles(false));
        t.go(set(None, Some(Prog::POLICE), None, None));
        t.go(set(None, None, None, Some(false)));
        t.go(says_police(15, Some(Prog::POLICE), true));
        assert!(!t.store.test_settings().roles);
        // Other speeds leave it as it is, off or on.
        t.go(set(Some(20), Some(Prog::STANDARD), None, None));
        t.go(says_police(20, Some(Prog::STANDARD), true));
        assert!(!t.store.test_settings().roles);
        t.go(Input::SetRoles(true));
        t.go(set(None, Some(Prog::Preset(1)), None, None));
        t.go(says_police(20, Some(Prog::Preset(1)), true));
        assert!(t.store.test_settings().roles);
        t.go(Input::SetRoles(false));
        // Chosen on the watch: on, as the speeds become the phone's.
        t.go(says_police(15, Some(Prog::POLICE), true));
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.p, s.roles, pending.any()), (Prog::POLICE, true, false));
    }

    fn says_police(m: u32, p: Option<Prog>, police: bool) -> Input {
        says_presets(m, p, if police { 4 } else { 3 })
    }

    /// A `state` from a watch with the live link and `presets` presets (3
    /// before 0.0.8, 4 with the police test, 5 from 0.0.9).
    fn says_presets(m: u32, p: Option<Prog>, presets: u32) -> Input {
        let Input::Watch(WatchEvent::State(s)) = says(m, false, p, true) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State { presets, ..s }))
    }

    /// 8.5, 9.0, 9.5... (preset 4) goes only to a watch that says it has
    /// five presets (0.0.9's `presets`): to the police build (0.0.8, police
    /// only) it stays the phone's, pending, and the course still goes; on
    /// any course; and chosen on the watch, it's the phone's too.
    #[test]
    fn preset_4_goes_only_to_a_watch_with_five_presets() {
        let mut t = T::new();
        let p4 = Prog::Preset(4);
        t.go(says_police(20, Some(Prog::STANDARD), true));
        assert_eq!(
            t.go(set(Some(18), Some(p4), None, None)),
            [link::set_line(Some(18), None, None)]
        );
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.p, pending.m, pending.p), (18, p4, true, true));
        assert!(!t.store.watch_state().takes(18, p4));
        // The course is done; the speeds stay pending, however often it says.
        for _ in 0..3 {
            let lines = t.go(says_police(18, Some(Prog::STANDARD), true));
            assert!(
                lines.iter().all(|l| !l.contains("beeptest-set")),
                "{lines:?}"
            );
        }
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.p, pending.m, pending.p), (18, p4, false, true));
        // The watch updated to 0.0.9: now it goes, and is done.
        let lines = t.go(says_presets(18, Some(Prog::STANDARD), 5));
        assert_eq!(lines, [link::set_line(None, None, Some(p4))]);
        t.go(says_presets(18, Some(p4), 5));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.watch_state().presets, 5);
        // Another course on its own keeps it (it isn't tied to one).
        assert_eq!(
            t.go(set(Some(15), None, None, None)),
            [link::set_line(Some(15), None, None)]
        );
        assert_eq!(t.store.test_settings().p, p4);
        t.go(says_presets(15, Some(p4), 5));
        // Chosen on the watch: the phone's too.
        t.go(says_presets(15, Some(Prog::Preset(2)), 5));
        assert_eq!(t.store.test_settings().p, Prog::Preset(2));
        t.go(says_presets(20, Some(p4), 5));
        assert_eq!(
            (t.store.test_settings().m, t.store.test_settings().p),
            (20, p4)
        );
        assert!(!t.store.test_settings_pending().1.any());
    }

    /// A `state` from 0.0.10: the live link, five presets, and tables
    /// (`table`), or 0.0.9 without them.
    fn says_table(m: u32, p: Option<Prog>, table: bool) -> Input {
        let Input::Watch(WatchEvent::State(s)) = says_presets(m, p, 5) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State { table, ..s }))
    }

    /// A custom table goes only to a watch that says `table` (0.0.10): to
    /// 0.0.9 it stays the phone's, pending (the course still goes), however
    /// often the watch says its own speeds, and goes once the watch has
    /// tables; an edit after that goes at once, pending until the watch
    /// says it; one made on the watch since wins; and a table the watch is
    /// on becomes the phone's.
    #[test]
    fn a_table_goes_only_to_a_watch_that_says_table() {
        let mut t = T::new();
        let tab = Prog::parse_text("t8.5x7;9x8;9.5x8").unwrap();
        let edited = Prog::parse_text("t8.5x7;9x12;9.5x8").unwrap();
        let custom = Prog::custom(8.5, 0.5).unwrap();
        t.go(says_table(20, Some(custom), false));
        assert_eq!(t.store.test_settings().p, custom);
        assert!(!t.store.watch_state().table);
        assert_eq!(
            t.go(set(Some(18), Some(tab), None, None)),
            [link::set_line(Some(18), None, None)],
            "the course, not the table"
        );
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.p, pending.m, pending.p), (18, tab, true, true));
        assert!(!t.store.watch_state().takes(18, tab));
        for _ in 0..SET_TRIES + 2 {
            let lines = t.go(says_table(18, Some(custom), false));
            assert!(
                lines.iter().all(|l| !l.contains("beeptest-set")),
                "{lines:?}"
            );
        }
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.p, pending.m, pending.p), (18, tab, false, true));
        // Updated to 0.0.10: it goes now, in its one form, and is done.
        let lines = t.go(says_table(18, Some(custom), true));
        assert_eq!(lines, [link::set_line(None, None, Some(tab))]);
        assert!(lines[0].contains(r#""p":"t8.5x7;9x8;9.5x8""#), "{lines:?}");
        assert!(t.store.watch_state().table);
        t.go(says_table(18, Some(tab), true));
        assert!(!t.store.test_settings_pending().1.any());
        // An edit goes at once, pending until the watch says it.
        assert_eq!(
            t.go(set(None, Some(edited), None, None)),
            [link::set_line(None, None, Some(edited))]
        );
        assert!(t.store.test_settings_pending().1.p);
        t.go(says_table(18, Some(edited), true));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.test_settings().p, edited);
        // Changed on the watch since (the later wins): the watch's.
        t.go(set(None, Some(tab), None, None));
        t.go(says_table(18, Some(edited), true));
        t.go(says_table(18, Some(Prog::Preset(2)), true));
        assert_eq!(t.store.test_settings().p, Prog::Preset(2));
        assert!(!t.store.test_settings_pending().1.any());
        // A table the watch is on (set from another phone): the phone's.
        t.go(says_table(18, Some(tab), true));
        assert_eq!(t.store.test_settings().p, tab);
        // Kept in watch.json and test.json as its string.
        let w = std::fs::read_to_string(t.store.dir().join("watch.json")).unwrap();
        assert!(
            w.contains(r#""p":"t8.5x7;9x8;9.5x8""#) && w.contains(r#""table":true"#),
            "{w}"
        );
        let s = std::fs::read_to_string(t.store.dir().join("test.json")).unwrap();
        assert!(s.contains(r#""p":"t8.5x7;9x8;9.5x8""#), "{s}");
    }

    /// The UK police test: choosing it fixes the course at 15 m (another
    /// course on its own goes back to the standard speeds), and it only
    /// goes to a watch that says it has it (0.0.8's `police`); to one
    /// without it, it stays the phone's, pending, until the watch has it.
    #[test]
    fn the_police_test_is_15_m_and_goes_only_to_a_watch_with_it() {
        let mut t = T::new();
        let police = Prog::POLICE;
        // A 0.0.7 watch: the live link, no police test.
        t.go(says_police(18, Some(Prog::STANDARD), false));
        assert_eq!(t.store.test_settings().m, 18);
        // Only the course goes: 15 m, never the police test.
        assert_eq!(
            t.go(set(None, Some(police), None, None)),
            [link::set_line(Some(15), None, None)]
        );
        let (s, pending) = t.store.test_settings_pending();
        assert_eq!((s.m, s.p, pending.m, pending.p), (15, police, true, true));
        let lines = t.go(says_police(15, Some(Prog::STANDARD), false));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert_eq!(t.store.test_settings().p, police, "kept on the phone");
        assert!(t.store.test_settings_pending().1.p);
        // The watch updated to 0.0.8: now it goes.
        let lines = t.go(says_police(15, Some(Prog::STANDARD), true));
        assert_eq!(lines, [link::set_line(None, None, Some(police))]);
        t.go(says_police(15, Some(police), true));
        assert!(!t.store.test_settings_pending().1.any());
        assert_eq!(t.store.watch_state().presets, 4);
        // A course on its own: the standard speeds again, both to the watch.
        assert_eq!(
            t.go(set(Some(20), None, None, None)),
            [link::set_line(Some(20), None, Some(Prog::STANDARD))]
        );
        assert_eq!(
            (t.store.test_settings().m, t.store.test_settings().p),
            (20, Prog::STANDARD)
        );
        t.go(says_police(20, Some(Prog::STANDARD), true));
        // The police test with another course in the same change: 15 m.
        assert_eq!(
            t.go(set(Some(40), Some(police), None, None)),
            [link::set_line(Some(15), None, Some(police))]
        );
        t.go(says_police(15, Some(police), true));
        // 15 m on its own keeps it.
        assert_eq!(
            t.go(set(Some(15), None, None, None)),
            [link::set_line(Some(15), None, None)]
        );
        assert_eq!(t.store.test_settings().p, police);
        t.go(says_police(15, Some(police), true));
        // Chosen on the watch: the phone's too.
        t.go(says_police(20, Some(Prog::Preset(1)), true));
        assert_eq!(
            (t.store.test_settings().m, t.store.test_settings().p),
            (20, Prog::Preset(1))
        );
        t.go(says_police(15, Some(police), true));
        assert_eq!(
            (t.store.test_settings().m, t.store.test_settings().p),
            (15, police)
        );
        // Another Speeds frees the distance: still 15 m until it's changed.
        assert_eq!(
            t.go(set(None, Some(Prog::Preset(2)), None, None)),
            [link::set_line(None, None, Some(Prog::Preset(2)))]
        );
        assert_eq!(t.store.test_settings().m, 15);
    }

    /// With the police test on either side, the course and the speeds are
    /// merged as one: a change on the watch since its last `state` (to
    /// either of them) wins over both, and the phone never keeps a course
    /// other than 15 m with the police test.
    #[test]
    fn the_police_test_and_its_course_are_merged_as_one() {
        let police = Prog::POLICE;
        let raw = |t: &T| -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(t.store.dir().join("test.json")).unwrap())
                .unwrap()
        };
        let mine = |t: &T| {
            let (s, pending) = t.store.test_settings_pending();
            (s.m, s.p, pending.m, pending.p)
        };

        // 20 m set on the phone while the watch is away; Police 15m chosen
        // on the watch (Course was 15m already): the watch's police test.
        let mut t = T::new();
        t.go(says_police(15, Some(Prog::STANDARD), true));
        t.go(set(Some(20), None, None, None));
        assert_eq!(mine(&t), (20, Prog::STANDARD, true, false));
        let lines = t.go(says_police(15, Some(police), true));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert_eq!(mine(&t), (15, police, false, false));
        assert_eq!(
            (raw(&t)["m"].as_u64(), raw(&t)["p"].as_u64()),
            (Some(15), Some(3))
        );
        t.go(says_police(15, Some(police), true));
        assert_eq!(mine(&t), (15, police, false, false));

        // The police test chosen on the phone while the watch is away;
        // Course stepped to 20m on the watch: the watch's 20 m and standard
        // speeds, and nothing sends it back to 15 m.
        let mut t = T::new();
        t.go(says_police(15, Some(Prog::STANDARD), true));
        t.go(set(None, Some(police), None, None));
        assert_eq!(mine(&t), (15, police, true, true));
        let lines = t.go(says_police(20, Some(Prog::STANDARD), true));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert_eq!(mine(&t), (20, Prog::STANDARD, false, false));
        assert_eq!(raw(&t)["m"].as_u64(), Some(20));

        // The police test left on the phone (20 m) while the watch is away;
        // 8.5 chosen on the watch (still on 15 m): the watch's pair.
        let mut t = T::new();
        t.go(says_police(15, Some(police), true));
        t.go(set(Some(20), None, None, None));
        assert_eq!(mine(&t), (20, Prog::STANDARD, true, true));
        let lines = t.go(says_police(15, Some(Prog::Preset(1)), true));
        assert!(
            lines.iter().all(|l| !l.contains("beeptest-set")),
            "{lines:?}"
        );
        assert_eq!(mine(&t), (15, Prog::Preset(1), false, false));

        // Nothing changed on the watch: the phone's pair goes again, whole.
        let mut t = T::new();
        t.go(says_police(15, Some(police), true));
        t.go(set(Some(20), None, None, None));
        assert_eq!(
            t.go(says_police(15, Some(police), true)),
            [link::set_line(Some(20), None, Some(Prog::STANDARD))]
        );
        t.go(says_police(20, Some(Prog::STANDARD), true));
        assert_eq!(mine(&t), (20, Prog::STANDARD, false, false));
    }

    #[test]
    fn the_test_is_wired_in() {
        let mut t = T::new();
        t.go(says(20, false, Some(Prog::STANDARD), true));
        // The page showing: beeptest-live, again every 5 s with the ticks.
        assert_eq!(
            t.go(Input::Test(run::Input::Page(true))),
            [link::live_line(true)]
        );
        let mut live = 0;
        for _ in 0..100 {
            t.now += 100;
            live += t
                .engine
                .handle(&t.store, Input::Tick, t.now)
                .lines
                .iter()
                .filter(|l| **l == link::live_line(true))
                .count();
        }
        assert_eq!(live, 2, "10 s of ticks");
        // Start: beeptest-start with the phone's settings, and the first
        // tick of the countdown.
        let out = t
            .engine
            .handle(&t.store, Input::Test(run::Input::Start), t.now);
        assert_eq!(out.lines, [link::start_line(20, Prog::STANDARD, false, 3)]);
        assert_eq!(out.cues, [Cue::Tick]);
        assert!(t.engine.test_active());
        // The watch's live, then frames.
        t.go(Input::Watch(WatchEvent::Live(link::Live::Run(
            link::LiveRun {
                mt: false,
                mw: false,
                f: A.into(),
                m: 20,
                p: Prog::STANDARD,
                gps: false,
                t: -2.9,
                bpm: 95,
                gs: None,
                sh: None,
                ps: None,
                miss: None,
                late: None,
                tm: 0,
            },
        ))));
        let watch = t.store.watch_state();
        let settings = t.store.test_settings();
        let snap = t
            .engine
            .test_snapshot(t.now as f64 / 1000.0, &watch, &settings);
        assert_eq!(
            (snap.phase, snap.watch, snap.bpm),
            (run::Phase::Countdown, run::WatchLine::InStep, Some(95))
        );
        t.now += 3000;
        let out = t
            .engine
            .handle(&t.store, Input::Test(run::Input::Frame), t.now);
        assert!(out.cues.contains(&Cue::Level), "{:?}", out.cues);
        // Stop: beeptest-stop.
        let out = t.engine.handle(
            &t.store,
            Input::Test(run::Input::Stop { cancel: true }),
            t.now,
        );
        assert_eq!(out.lines, [link::stop_line(true)]);
        assert!(!t.engine.test_active());
    }

    /// The history as a 0.0.11 watch sends it, each entry with the score
    /// edited on it (`el`, `es` and `ed`) when it has one.
    fn history_edited(entries: &[(Entry, Option<Score>)]) -> Vec<u8> {
        let items: Vec<String> = entries
            .iter()
            .map(|(e, edit)| {
                let mut item = String::from_utf8(history(std::slice::from_ref(e))).unwrap();
                item = item[1..item.len() - 2].to_string();
                if let Some(s) = edit {
                    let d = tables::total_shuttles(e.m, s.level, s.shuttle, e.p) * e.m;
                    item.push_str(&format!(
                        ",\"el\":{},\"es\":{},\"ed\":{d}",
                        s.level, s.shuttle
                    ));
                }
                item.push('}');
                item
            })
            .collect();
        format!("[{}]", items.join(",")).into_bytes()
    }

    /// A `state` from a watch that takes edits (`edit`, 0.0.11) or not,
    /// with `n` as given, and a test running or not.
    fn says_edit(hist: Hist, edit: bool, n: Option<&str>, run: Option<&str>) -> Input {
        let Input::Watch(WatchEvent::State(s)) = echoing(hist, run, &[], n) else {
            unreachable!()
        };
        Input::Watch(WatchEvent::State(State {
            version: if edit { "0.0.11" } else { "0.0.10" }.into(),
            edit,
            ..s
        }))
    }

    fn at(level: u32, shuttle: u32) -> Score {
        Score { level, shuttle }
    }

    /// The watch's history `h` taken in: fetched on a `state` from a
    /// watch that takes edits or not, its logs none (so the round ends).
    fn take_history(t: &mut T, h: &[u8], edit: bool, n: Option<&str>) {
        let hist = Hist::of(h);
        assert_eq!(
            t.go(says_edit(hist, edit, n, None)),
            [link::get_line(HISTORY, 0)]
        );
        t.go(piece(HISTORY, 0, h));
        t.go(end(HISTORY, h.len() as i64));
        for f in t.store.watch_history().listed {
            if matches!(t.store.log_state(&f), LogState::Missing) {
                t.go(end(&f, -1));
            }
        }
        assert!(matches!(t.engine.progress(), Progress::Done { .. }));
    }

    /// An edit goes to a watch that says `edit` at once, with a sync whose
    /// answer has the watch's history fetched, which settles it; a state
    /// that doesn't answer that sync has it sent again; its removal goes
    /// the same way. One the watch's history doesn't show yet stays the
    /// phone's.
    #[test]
    fn an_edit_goes_to_a_watch_that_takes_it_until_its_history_shows_it() {
        let mut t = T::new();
        let a = entry(A, 2);
        let b = entry(B, 1);
        take_history(&mut t, &history(&[a.clone(), b.clone()]), true, Some(""));
        assert!(t.store.watch_state().edit);
        // 1.5 for A: the line, then a sync with an n of its own.
        let lines = t.go(Input::Edit {
            f: A.into(),
            score: Some(at(1, 5)),
        });
        let n = t.now.to_string();
        assert_eq!(
            lines,
            [link::edit_line(A, Some(at(1, 5))), sync_line(&[], Some(&n))]
        );
        assert_eq!(t.store.pending_edits(), [(A.to_string(), Some(at(1, 5)))]);
        assert_eq!(t.store.result(A).unwrap().entry.d, 100);
        // The answer, with the watch's new history: fetched, and done.
        let h1 = history_edited(&[(a.clone(), Some(at(1, 5))), (b.clone(), None)]);
        take_history(&mut t, &h1, true, Some(&n));
        assert!(t.store.pending_edits().is_empty());
        let r = t.store.result(A).unwrap();
        assert_eq!((r.score(), r.recorded()), (at(1, 5), at(2, 1)));
        // Nothing more to say.
        assert_eq!(
            t.go(says_edit(Hist::of(&h1), true, Some(""), None)),
            Vec::<String>::new()
        );
        // Back to the recorded score: the edit taken off. The sync is
        // lost; the watch's next state (unasked) has it sent again.
        let lines = t.go(Input::Edit {
            f: A.into(),
            score: None,
        });
        assert_eq!(lines[0], link::edit_line(A, None));
        assert_eq!(lines.len(), 2);
        let lines = t.go(says_edit(Hist::of(&h1), true, Some(""), None));
        let n = t.now.to_string();
        assert_eq!(lines, [link::edit_line(A, None), sync_line(&[], Some(&n))]);
        // A history fetched before the watch had it doesn't undo it...
        assert_eq!(t.store.result(A).unwrap().edited, None);
        // ...the answer's does: done.
        let h2 = history(&[a.clone(), b.clone()]);
        take_history(&mut t, &h2, true, Some(&n));
        assert!(t.store.pending_edits().is_empty());
        assert_eq!(t.store.result(A).unwrap().edited, None);
        // An edit while the watch runs a test goes at once (the watch takes
        // it, as a delete); the states while it runs send nothing, the one
        // after it does.
        t.go(says_edit(
            Hist::of(&h2),
            true,
            Some(""),
            Some("beeptest.1781500000.csv"),
        ));
        let lines = t.go(Input::Edit {
            f: B.into(),
            score: Some(at(0, 0)),
        });
        assert_eq!(lines[0], link::edit_line(B, Some(at(0, 0))));
        assert_eq!(
            t.go(says_edit(
                Hist::of(&h2),
                true,
                Some(""),
                Some("beeptest.1781500000.csv")
            )),
            Vec::<String>::new()
        );
        let lines = t.go(says_edit(Hist::of(&h2), true, Some(""), None));
        assert_eq!(lines[0], link::edit_line(B, Some(at(0, 0))));
    }

    /// An older watch (no `edit` in its `state`) is never sent one: the
    /// edit stays on the phone, pending, however often it says `state`,
    /// and goes once it says `edit` (updated), then is settled by its
    /// history. A test the phone ran alone is never sent.
    #[test]
    fn an_older_watch_isnt_sent_an_edit_until_it_takes_them() {
        let mut t = T::new();
        let a = entry(A, 2);
        let b = entry(B, 1);
        let h0 = history(&[a.clone(), b.clone()]);
        take_history(&mut t, &h0, false, Some(""));
        assert_eq!(
            t.go(Input::Edit {
                f: A.into(),
                score: Some(at(2, 4)),
            }),
            Vec::<String>::new()
        );
        assert_eq!(t.store.result(A).unwrap().score(), at(2, 4));
        for _ in 0..5 {
            let lines = t.go(says_edit(Hist::of(&h0), false, Some(""), None));
            assert!(
                lines.iter().all(|l| !l.contains("beeptest-edit")),
                "{lines:?}"
            );
            assert_eq!(t.store.pending_edits().len(), 1);
        }
        // Its history fetched again (a test, say) doesn't undo it.
        let h1 = history(&[entry("beeptest.1781344900.csv", 3), a.clone(), b.clone()]);
        take_history(&mut t, &h1, false, Some(""));
        assert_eq!(t.store.result(A).unwrap().score(), at(2, 4));
        assert_eq!(t.store.pending_edits().len(), 1);
        // Updated: its state says edit, and the edit goes.
        let lines = t.go(says_edit(Hist::of(&h1), true, Some(""), None));
        let n = t.now.to_string();
        assert_eq!(
            lines,
            [link::edit_line(A, Some(at(2, 4))), sync_line(&[], Some(&n))]
        );
        let h2 = history_edited(&[
            (entry("beeptest.1781344900.csv", 3), None),
            (a.clone(), Some(at(2, 4))),
            (b.clone(), None),
        ]);
        take_history(&mut t, &h2, true, Some(&n));
        assert!(t.store.pending_edits().is_empty());
        assert_eq!(t.store.result(A).unwrap().score(), at(2, 4));

        // A test the phone ran alone: edited here, nothing sent.
        let phone = Entry {
            f: "beepphone.1781344800.csv".into(),
            ..entry("beepphone.1781344800.csv", 5)
        };
        t.store.add_phone_result(&phone, "start,5,0,20\n").unwrap();
        assert_eq!(
            t.go(Input::Edit {
                f: phone.f.clone(),
                score: Some(at(1, 2)),
            }),
            Vec::<String>::new()
        );
        assert_eq!(t.store.result(&phone.f).unwrap().score(), at(1, 2));
        assert!(t.store.pending_edits().is_empty());
        assert_eq!(
            t.go(says_edit(Hist::of(&h2), true, Some(""), None)),
            Vec::<String>::new()
        );
        // A score its test can't have changes nothing, and sends nothing.
        assert_eq!(
            t.go(Input::Edit {
                f: A.into(),
                score: Some(at(2, 9)),
            }),
            Vec::<String>::new()
        );
        assert_eq!(t.store.result(A).unwrap().score(), at(2, 4));
    }

    /// An older watch with a delete pending as well as an edit: the sync
    /// that carries the delete goes to it on its next `state`, and the
    /// edit doesn't (it can't take one), however the round goes.
    #[test]
    fn an_older_watch_sent_a_pending_delete_isnt_sent_the_pending_edits() {
        let mut t = T::new();
        let a = entry(A, 2);
        let b = entry(B, 1);
        let h0 = history(&[a.clone(), b.clone()]);
        take_history(&mut t, &h0, false, Some(""));
        assert!(
            t.go(Input::Edit {
                f: A.into(),
                score: Some(at(2, 4)),
            })
            .is_empty()
        );
        // B deleted while the watch is away: the sync with it is dropped.
        t.go(Input::Delete(B.into()));
        let lines = t.go(says_edit(Hist::of(&h0), false, Some(""), None));
        let n = t.now.to_string();
        assert_eq!(lines, [sync_line(&[B.to_string()], Some(&n))]);
        // Its answer, without B: the delete done, the edit still pending.
        let h1 = history(std::slice::from_ref(&a));
        take_history(&mut t, &h1, false, Some(&n));
        assert_eq!(t.store.tombstones()[B], Tombstone::Done);
        assert_eq!(t.store.pending_edits(), [(A.to_string(), Some(at(2, 4)))]);
        assert_eq!(t.store.result(A).unwrap().score(), at(2, 4));
    }

    /// An edit the watch already has when it gets it (one taken off again
    /// before the watch had it, or one made back to the watch's) leaves
    /// its history as it was, so the answer's `hist` is the one fetched
    /// last. The history is fetched again all the same, shows it and
    /// settles it: it isn't sent again on every `state` for ever.
    #[test]
    fn an_edit_the_watch_has_already_is_settled_by_its_unchanged_history() {
        let mut t = T::new();
        let a = entry(A, 2);
        let b = entry(B, 1);
        let h0 = history(&[a.clone(), b.clone()]);
        take_history(&mut t, &h0, true, Some(""));
        // Edited, then back to the recorded score, while the watch is
        // away: both lines dropped.
        t.go(Input::Edit {
            f: A.into(),
            score: Some(at(1, 5)),
        });
        t.go(Input::Edit {
            f: A.into(),
            score: None,
        });
        assert_eq!(t.store.pending_edits(), [(A.to_string(), None)]);
        let lines = t.go(says_edit(Hist::of(&h0), true, Some(""), None));
        let n = t.now.to_string();
        assert_eq!(lines, [link::edit_line(A, None), sync_line(&[], Some(&n))]);
        // The watch had no edit to take off: the same hist.
        take_history(&mut t, &h0, true, Some(&n));
        assert!(t.store.pending_edits().is_empty());
        assert_eq!(
            t.go(says_edit(Hist::of(&h0), true, Some(""), None)),
            Vec::<String>::new()
        );

        // The watch has 1.5 for A; edited to 1.3 and back to 1.5 while
        // it's away.
        let h1 = history_edited(&[(a.clone(), Some(at(1, 5))), (b.clone(), None)]);
        t.go(Input::Edit {
            f: A.into(),
            score: Some(at(1, 5)),
        });
        let n = t.now.to_string();
        take_history(&mut t, &h1, true, Some(&n));
        assert!(t.store.pending_edits().is_empty());
        for s in [at(1, 3), at(1, 5)] {
            t.go(Input::Edit {
                f: A.into(),
                score: Some(s),
            });
        }
        assert_eq!(t.store.pending_edits(), [(A.to_string(), Some(at(1, 5)))]);
        t.go(says_edit(Hist::of(&h1), true, Some(""), None));
        let n = t.now.to_string();
        take_history(&mut t, &h1, true, Some(&n));
        assert!(t.store.pending_edits().is_empty());
        assert_eq!(t.store.result(A).unwrap().score(), at(1, 5));
        assert_eq!(
            t.go(says_edit(Hist::of(&h1), true, Some(""), None)),
            Vec::<String>::new()
        );
    }
}
