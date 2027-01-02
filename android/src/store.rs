//! The phone's store: plain files in the app's files directory (on the
//! desktop `./beep-data`, or `$BEEP_DATA`). The phone is the long-term
//! store: the watch only remembers its last 30 results.
//!
//! | File | What |
//! | --- | --- |
//! | `results.json` | Every result (the watch's history entries, by log file name `f`, and the tests the phone ran alone), the tombstones of deleted ones, and the watch's history as last fetched whole (its `len:crc` and the names it listed, in its order). |
//! | `logs/<f>` | A result's log, complete. |
//! | `logs/<f>.part` | A log still arriving: the bytes so far, appended a piece at a time. |
//! | `watch.json` | What the watch last said ([`WatchState`]: version, course, GPS, speeds, whether it has the live link, running test, when), and the direct link's setting (`crate::watch_ble::Settings`), each owner writing only its own keys ([`update_json`]). |
//! | `test.json` | The phone's test settings ([`TestSettings`]: course, speeds, GPS speed, Beep on the phone, Test ring levels, Police role levels on the rings) and which of them are still to go to the watch ([`Pending`]). |
//! | `app.json` | The theme ([`Theme`]). |
//! | `health/` | When the watch was last heard from and last synced (`crate::health`). |
//! | `exports/` | TCX and CSV files made to share ([`Store::export`]); Android's share sheet reads them through the `FileProvider`. |
//!
//! `results.json` looks like
//!
//! ```json
//! {"results":[{"f":"beeptest.1764334800.csv","t":1764334800123,"m":20,"p":0,"l":9,"s":4,
//!   "d":1480,"dur":543,"max":187,"avg":160}],
//!  "tombstones":[{"f":"beeptest.1764248400.csv","state":"pending"}],
//!  "hist":"1234:3735928559","listed":["beeptest.1764334800.csv"]}
//! ```
//!
//! with `"nolog":true` on a result whose log the watch said it hasn't got,
//! and `"el":7,"es":3` on one whose score was edited (the recorded `l`,
//! `s` and `d` stay as they were), with `"ep":true` while that edit (or,
//! with no `el`, its removal) hasn't been seen on the watch yet, and
//! `"note":"Windy, wet grass"` on one with a note typed on the phone.
//! `p` is the speed progression's JSON form ([`crate::tables::Prog::json`]:
//! a preset's index, `[start, inc]`, or a custom table's string,
//! `"t8.5x7;9x8"`). A result kept before the phone
//! knew the speed progressions has no `p`, which reads as 0 (the standard
//! speeds, all the watch had then).
//!
//! **Tests the phone ran alone** (no watch: `crate::run`) are results too
//! ([`Store::add_phone_result`]): an entry and a log in the watch's CSV
//! format, named `beepphone.<start s>.csv` ([`crate::link::is_phone_log_name`])
//! so no name of the watch's is ever one of them. They never go to the
//! watch: deleting one leaves a *done* tombstone (for the server's sync,
//! `crate::server`), and the watch's sync never asks for one.
//! The tombstones are a list, oldest deletion first, so `beeptest-sync`
//! names them in that order. An entry that doesn't read (a hand edit) is
//! left out; a `results.json` that doesn't read at all reads as empty, and
//! is kept as `results.json.broken` before anything is written over it.
//!
//! Every write is atomic ([`write_atomic`]: a temp file, then a rename), so
//! a reader (the UI, on its own thread) sees the old file or the new one,
//! and the app being killed mid-write loses nothing. The sync engine
//! (`crate::sync`) is the only writer of `results.json`, the logs and
//! [`WatchState`], and runs one input at a time (`crate::platform::dispatch`);
//! the UI writes `app.json` and the direct link's setting. `watch.json` has
//! two writers, so its writes are read-modify-write under one lock
//! ([`update_json`]). A partial log is appended to in place: what's there
//! is always the start of the watch's file (each piece is checked before
//! it's appended), so a piece cut short by the app being killed is only
//! fetched again.
//!
//! **Edited scores.** A result's score can be edited on the phone
//! ([`Store::edit`]): to one its own test can score
//! ([`crate::tables::is_score`]), kept beside the recorded one for good.
//! Every result the store hands out ([`Store::results`], [`Store::result`],
//! [`Store::bests`]) has the edited score, and the distance it gives, in
//! its entry's `l`, `s` and `d`, so everything that shows or compares them
//! follows it; [`TestResult::edited`] has the recorded ones. The log is
//! never changed. On a result the watch has, the edit is *pending*
//! ([`Store::pending_edits`]: the sync sends it, `beeptest-edit`, to a
//! watch that takes it) until a history fetched whole shows it, or
//! doesn't list the result (the watch no longer has it); while it's
//! pending the phone's edit wins over the watch's entry. One that isn't
//! pending follows the watch's history (a phone whose data was lost gets
//! its edits back from it). A test the phone ran alone has no pending:
//! the watch never had it.
//!
//! **Notes.** A result can have a note, typed on its page
//! ([`Store::set_note`]): the phone's alone. It never goes to the watch
//! (which has no room to show it, nor keys to type it), so a history from
//! the watch leaves it as it is, and it goes with the result when that's
//! deleted. A TCX shared from the result carries it in its notes.
//!
//! **Deleting.** A result deleted on the phone ([`Store::delete`]) goes at
//! once, with its log, and leaves a *pending* tombstone: the watch hasn't
//! been seen without it yet, so the next `beeptest-sync` asks the watch to
//! delete it too. Once a history fetched whole no longer lists it, the
//! tombstone is *done* ([`Store::merge_history`]). A result deleted on the
//! watch (`state`'s `del`) is deleted here with a done tombstone
//! ([`Store::deleted_on_watch`]). Tombstones are kept for good: no history
//! ever brings back a result with one, pending or done (a watch restored
//! from a backup, say). There is no undo on the phone: the page asks first.
//!
//! Every file name that comes from the watch is checked
//! ([`crate::link::is_log_name`]) before it's made into a path: anything
//! else is no log, and nothing is written for it.

use crate::beeplog;
use crate::link::{self, Hist};
use crate::tables::{self, Alt, Intervals, Point, Prog, Score};
use crate::targets::Target;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A history entry, as the watch's `lib.js` `stop` writes it to
/// `beeptest.json`. The key is `f`: the result's `t` can move when the
/// watch's clock is set mid-test, the log's file name doesn't. `p` came
/// with the watch's Speeds setting: an entry from a watch app before it
/// has none, and ran the standard speeds (0).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The log's file name, `beeptest.<start s>.csv`.
    pub f: String,
    /// When the test started, ms since 1970.
    pub t: i64,
    /// The course, metres.
    pub m: u32,
    /// The speed progression: a preset (an index into
    /// [`crate::tables::PROGRESSIONS`], or the UK police test) or custom
    /// speeds.
    pub p: Prog,
    /// The result, `l.s`: the last fully completed shuttle.
    pub l: u32,
    pub s: u32,
    /// Distance run, metres.
    pub d: u32,
    /// How long the test lasted, seconds.
    pub dur: u32,
    /// Highest and average heart rate, bpm (0 when none was read).
    pub max: u32,
    pub avg: u32,
    /// The watch's turn detection stopped it (Auto stop): for this many
    /// beeps missed in a row (`late`, 0.0.15 on). The score is the last
    /// shuttle made in time.
    pub late: Option<u32>,
    /// Its treadmill setting (`tm`, 0.0.16 on), as the watch's `tm`: 0 when
    /// it ran between two lines, else `link::TM_ON` with `link::TM_BRAKE`
    /// and `link::TM_AIR` for the incline's options (no turns, each
    /// level's incline). A result saved by an earlier build as `tm` 1 reads
    /// as on with neither option.
    pub tm: u32,
}

/// A test type: a course, a speed progression and the treadmill setting
/// (0 off), as the Results page's filter, the chart's dots and Best keep
/// them apart: a result compares only with its own type's.
pub type Kind = (u32, Prog, u32);

/// Interval training's test type ([`Entry::kind`]).
pub const INTERVALS: Kind = (
    20,
    Prog::Intervals(Intervals {
        sets: 4,
        work: 240,
        rest: 180,
        warm: 0,
    }),
    0,
);

impl Entry {
    /// Its test type. Interval training is one type, however many and
    /// however long they were: it has no score to compare.
    pub fn kind(&self) -> Kind {
        if self.p.intervals().is_some() {
            return INTERVALS;
        }
        (self.m, self.p, link::tm_kind(self.tm))
    }

    /// Whether it ran on a treadmill.
    pub fn treadmill(&self) -> bool {
        self.tm & link::TM_ON != 0
    }

    /// How far it got: its score, and the shuttles run of a step back it
    /// was stopped in (alternating levels), by its distance.
    pub fn point(&self) -> Point {
        let score = Score {
            level: self.l,
            shuttle: self.s,
        };
        Point::of(self.m, self.p, score, self.d)
    }

    /// The result as `level.shuttle`, "9.4", or "7.10+3" stopped 3 shuttles
    /// into the step back after level 7 ([`Point::text`]). Interval
    /// training, how many were run: "4 intervals".
    pub fn score_text(&self) -> String {
        if let Some(n) = self.intervals_done() {
            return format!("{n} interval{}", if n == 1 { "" } else { "s" });
        }
        self.point()
            .text(&tables::shuttles(self.m, self.p), self.p.alt())
    }

    /// How many intervals were run to the end of their hard part, when it
    /// is interval training.
    pub fn intervals_done(&self) -> Option<u32> {
        self.p.intervals()?;
        Some(Intervals::done(Score {
            level: self.l,
            shuttle: self.s,
        }))
    }

    /// How many levels were run to their end, each step back of alternating
    /// levels one too; in interval training, how many intervals.
    pub fn levels_done(&self) -> u32 {
        if let Some(n) = self.intervals_done() {
            return n;
        }
        let run = self.point().total(self.m, self.p);
        let mut end = 0;
        tables::stages(self.m, self.p)
            .iter()
            .take_while(|s| {
                end += s.shuttles;
                end <= run
            })
            .count() as u32
    }

    /// Shuttles completed in all (`crate::tables::total_shuttles`).
    pub fn total_shuttles(&self) -> u32 {
        crate::tables::total_shuttles(self.m, self.l, self.s, self.p)
    }

    /// Where its score is in levels (`crate::tables::level_position`):
    /// what the progress chart plots.
    pub fn level_position(&self) -> f64 {
        crate::tables::level_position(self.m, self.l, self.s, self.p)
    }

    /// The speeds it ran, "8.0, 8.5, 9.0... km/h", or "UK police test",
    /// when they aren't the standard ones (as the watch's result screen
    /// says them).
    pub fn speeds(&self) -> Option<String> {
        (self.p != Prog::STANDARD).then(|| crate::tables::speeds_text(self.p))
    }

    /// Whether the phone ran it alone, without the watch (so with no heart
    /// rate): its log is `beepphone.<digits>.csv`.
    pub fn on_phone(&self) -> bool {
        link::is_phone_log_name(&self.f)
    }

    /// The entry as JSON, as `results.json` keeps it (without the phone's
    /// own fields): what the server's `results.entry` holds
    /// ([`crate::server`]).
    pub fn json(&self) -> Value {
        self.to_json(false)
    }

    /// An entry from its [`Entry::json`], `None` when it isn't one.
    pub fn from_value(v: &Value) -> Option<Entry> {
        Entry::from_json(v)
    }

    fn to_json(&self, nolog: bool) -> Value {
        let mut v = json!({
            "f": self.f, "t": self.t, "m": self.m, "p": self.p.json(), "l": self.l, "s": self.s,
            "d": self.d, "dur": self.dur, "max": self.max, "avg": self.avg,
        });
        if nolog {
            v["nolog"] = true.into();
        }
        if let Some(late) = self.late {
            v["late"] = late.into();
        }
        if self.treadmill() {
            v["tm"] = self.tm.into();
        }
        v
    }

    fn from_json(v: &Value) -> Option<Entry> {
        let small = |key: &str| v[key].as_u64().and_then(|n| u32::try_from(n).ok());
        Some(
            Entry {
                f: v["f"]
                    .as_str()
                    .filter(|f| link::is_result_name(f))?
                    .to_string(),
                t: v["t"].as_i64()?,
                m: small("m")?,
                // Absent in a results.json from before the speeds: the standard.
                p: match v.get("p") {
                    None => Prog::STANDARD,
                    // A whole number (not 1.0), custom speeds or a table.
                    Some(p) if p.is_u64() || p.is_array() || p.is_string() => Prog::from_json(p)?,
                    Some(_) => return None,
                },
                l: small("l")?,
                s: small("s")?,
                d: small("d")?,
                dur: small("dur")?,
                max: small("max")?,
                avg: small("avg")?,
                late: small("late").filter(|&n| n > 0),
                tm: tm_entry(small("tm")),
            }
            .canonical(),
        )
    }

    /// With its score as [`crate::tables::result`] gives it: a level run
    /// to its end read as the next level's 0 (`6.9` is `7.0`), as a watch
    /// app before 0.0.19 and the phone before it scored it.
    pub fn canonical(mut self) -> Entry {
        let s = tables::canonical(
            self.m,
            Score {
                level: self.l,
                shuttle: self.s,
            },
            self.p,
        );
        (self.l, self.s) = (s.level, s.shuttle);
        self
    }
}

/// A result's `tm` as it's kept: the setting, on, 0 for anything else.
pub(crate) fn tm_entry(n: Option<u32>) -> u32 {
    n.filter(|&n| link::tm_ok(n) && n & link::TM_ON != 0)
        .unwrap_or(0)
}

/// How much of a result's log the phone has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogState {
    /// `logs/<f>`: all of it.
    Complete,
    /// `logs/<f>.part`: this many bytes so far.
    Partial(u64),
    /// None of it yet.
    Missing,
    /// The watch said it hasn't got it (`logend` with `len` `-1`): it was
    /// deleted there, or never written. Not asked for again.
    NoLog,
}

/// A result on the phone: its history entry and how much of its log is
/// here. An edited score is in the entry (`l`, `s`, and `d` the distance
/// it gives), the recorded one in `edited`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestResult {
    pub entry: Entry,
    pub log: LogState,
    /// With a score edited on the phone: the recorded one.
    pub edited: Option<Edited>,
    /// The note typed on the phone ([`Store::set_note`]), empty when none.
    pub note: String,
}

impl TestResult {
    /// The score shown: the edited one when there is one.
    pub fn score(&self) -> Score {
        Score {
            level: self.entry.l,
            shuttle: self.entry.s,
        }
    }

    /// The score the test recorded, edited or not.
    pub fn recorded(&self) -> Score {
        self.edited.map_or_else(|| self.score(), |e| e.score)
    }

    /// The entry as the test recorded it: with the recorded score and
    /// distance when the score was edited.
    pub fn recorded_entry(&self) -> Entry {
        let mut entry = self.entry.clone();
        if let Some(e) = self.edited {
            (entry.l, entry.s, entry.d) = (e.score.level, e.score.shuttle, e.d);
        }
        entry
    }

    /// The edited score, `None` when it isn't edited.
    pub fn edit(&self) -> Option<Score> {
        self.edited.map(|_| self.score())
    }
}

/// What a result with an edited score recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edited {
    /// The score the test recorded (`l` and `s` in the watch's history).
    pub score: Score,
    /// The distance it recorded, metres.
    pub d: u32,
    /// The edit isn't on the watch yet ([`Store::pending_edits`]).
    pub pending: bool,
}

/// A result as `results.json` keeps it: the entry as recorded, and an
/// edited score beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rec {
    entry: Entry,
    /// The watch said it hasn't got its log.
    nolog: bool,
    /// The score edited on the phone (or taken from the watch's history).
    edit: Option<Score>,
    /// `edit` (or, `None`, the edit taken off) was made on the phone and
    /// hasn't been seen on the watch yet.
    pending: bool,
    /// The note typed on the phone, empty when none.
    note: String,
}

impl Rec {
    fn new(entry: Entry) -> Rec {
        Rec {
            entry,
            nolog: false,
            edit: None,
            pending: false,
            note: String::new(),
        }
    }

    fn to_json(&self) -> Value {
        let mut v = self.entry.to_json(self.nolog);
        if let Some(e) = self.edit {
            v["el"] = e.level.into();
            v["es"] = e.shuttle.into();
        }
        if self.pending {
            v["ep"] = true.into();
        }
        if !self.note.is_empty() {
            v["note"] = self.note.clone().into();
        }
        v
    }

    fn from_json(v: &Value) -> Option<Rec> {
        let entry = Entry::from_json(v)?;
        let small = |key: &str| v[key].as_u64().and_then(|n| u32::try_from(n).ok());
        let edit = match (small("el"), small("es")) {
            (Some(level), Some(shuttle)) => Some(Score { level, shuttle }),
            _ => None,
        }
        .filter(|s| tables::is_score(entry.m, *s, entry.p))
        .map(|s| tables::canonical(entry.m, s, entry.p));
        Some(Rec {
            nolog: v["nolog"].as_bool().unwrap_or(false),
            pending: v["ep"].as_bool().unwrap_or(false) && link::is_log_name(&entry.f),
            note: v["note"].as_str().map(tidy_note).unwrap_or_default(),
            entry,
            edit,
        })
    }

    /// The result as the store hands it out: the edited score (and the
    /// distance it gives) in the entry.
    fn shown(&self, log: LogState) -> TestResult {
        let mut entry = self.entry.clone();
        let edited = self.edit.map(|s| {
            let e = Edited {
                score: Score {
                    level: entry.l,
                    shuttle: entry.s,
                },
                d: entry.d,
                pending: self.pending,
            };
            entry.l = s.level;
            entry.s = s.shuttle;
            entry.d = edited_distance(entry.m, s, entry.p);
            e
        });
        TestResult {
            entry,
            log,
            edited,
            note: self.note.clone(),
        }
    }
}

/// The most a note keeps, in characters.
pub const NOTE_MAX: usize = 2000;

/// A note as it's kept: without the blank space and lines at its start and
/// end, and no longer than [`NOTE_MAX`] characters.
pub fn tidy_note(note: &str) -> String {
    let kept: String = note.trim().chars().take(NOTE_MAX).collect();
    kept.trim_end().to_string()
}

/// The metres score `s` gives on an `m` metre course with progression `p`
/// (the police test's on its own 15 m, as the watch's `ed`): the shuttles
/// of the levels before it, and its own. A level's 0 with alternating
/// levels is once the step back before it is run ([`Point::text`]).
pub fn edited_distance(m: u32, s: Score, p: Prog) -> u32 {
    let m = tables::course_for(m, p);
    let back = tables::step_back(m, p, s).unwrap_or(0);
    (tables::total_shuttles(m, s.level, s.shuttle, p) + back) * m
}

/// A deleted result's tombstone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tombstone {
    /// Deleted on the phone; the watch hasn't been seen without it yet.
    Pending,
    /// Gone from the watch too.
    Done,
}

impl Tombstone {
    fn key(self) -> &'static str {
        match self {
            Tombstone::Pending => "pending",
            Tombstone::Done => "done",
        }
    }
}

/// The watch's history as last fetched whole: what `state`'s `hist` is
/// compared with, and which logs to fetch (in the watch's order, newest
/// first). `Hist` `0:0` and nothing listed before the first fetch.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchHistory {
    pub hist: Hist,
    pub listed: Vec<String>,
}

/// What [`Store::merge_history`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Merged {
    /// Results new to the phone.
    pub added: usize,
    /// Known results whose entry changed.
    pub updated: usize,
    /// Pending tombstones the watch no longer lists, now done.
    pub settled: usize,
}

impl Merged {
    /// Whether anything the UI shows changed.
    pub fn changed(&self) -> bool {
        self.added + self.updated > 0
    }
}

/// What the watch last said in a `state` event, kept in `watch.json`
/// (keys `version`, `m`, `gps`, `p`, `live`, `presets`, `police`, `table`, `alt`, `iv`,
/// `edit`, `shift`, `pause`, `miss`, `tm`, `mt`, `mw`, `cd`, `sn`, `bat`, `chg`, `run`, `heard`). All `None` (`live` false, `presets` 0) until it has said
/// anything; `p` stays `None` while
/// the watch's app has no Speeds setting (its `state` has no `p`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchState {
    /// The watch app's version.
    pub version: Option<String>,
    /// The watch's course, metres.
    pub m: Option<u32>,
    /// Whether the watch records GPS speed.
    pub gps: Option<bool>,
    /// The watch's speed progression, when it has the Speeds setting.
    pub p: Option<Prog>,
    /// Its last `state` said it has the live link (`live` `"1"`, 0.0.7 on):
    /// the phone may send it `beeptest-live`, `-start` and `-stop`, a course
    /// other than 20 or 15, and custom speeds.
    pub live: bool,
    /// How many presets its last `state` said it has
    /// ([`crate::link::State::presets`]): 4 has the UK police 15 m test (p
    /// 3, 0.0.8 on), 5 8.5, 9.0, 9.5... too (p 4, 0.0.9 on); the phone may
    /// send it a preset below this. 0 until a `state` (the first three,
    /// which every watch app with the Speeds setting has, need none).
    pub presets: u32,
    /// Its last `state` said it runs custom tables (`table` `"1"`, 0.0.10
    /// on): the phone may send it one.
    pub table: bool,
    /// Its last `state` said it runs alternating levels (`alt` `"1"`,
    /// 0.0.27 on), with a step back this long at most, percent
    /// (`altmax`): the phone may send it them. 0 for none.
    pub alt: u8,
    /// Its last `state` said it runs interval training (`iv` `"1"`, 0.0.37
    /// on): the phone may send it them.
    pub iv: bool,
    /// Its last `state` said it keeps a score edited on the phone (`edit`
    /// `"1"`, 0.0.11 on): the phone may send it `beeptest-edit`.
    pub edit: bool,
    /// Its last `state` said it moves a test's start when asked (`shift`
    /// `"1"`, 0.0.14 on): the phone may send it `beeptest-shift`, and a
    /// test started on the phone keeps the phone's time (`crate::run`).
    pub shift: bool,
    /// Its last `state` said it can pause a test (`pause` `"1"`, 0.0.33 on).
    pub pause: bool,
    /// Its Auto stop setting (`miss`, 0.0.15 on: beeps missed in a row
    /// that stop a test, 0 off); `None` while its app has no turn
    /// detection.
    pub miss: Option<u8>,
    /// Its treadmill setting (`tm`, 0.0.16 on: [`link::TM_ON`] and its
    /// options added up); `None` while its app hasn't got it.
    pub tm: Option<u32>,
    /// How its Auto stop counts (`mt`, `mw`, 0.0.17 on); `None` while its
    /// app hasn't got them.
    pub mt: Option<bool>,
    pub mw: Option<bool>,
    /// Its countdown before a test, s (`cd`, 0.0.29 on); `None` while its
    /// app hasn't got the setting.
    pub cd: Option<u32>,
    /// The last `beeptest-set` of a phone's it had taken (`sn`, 0.0.25
    /// on: [`link::State::sn`]), `""` for none; `None` while its app
    /// doesn't say. With it the phone names each change it sends
    /// ([`link::tagged`]).
    pub sn: Option<String>,
    /// Its battery at `heard` (`bat` and `chg`, 0.0.30 on); `None` while
    /// its app doesn't say.
    pub battery: Option<link::Battery>,
    /// The running test's log file name, while one runs.
    pub run: Option<String>,
    /// When the phone got that `state`, Unix seconds. (`crate::health`'s
    /// watch time is the last message of any kind.)
    pub heard: Option<i64>,
}

impl WatchState {
    /// Whether the watch's app can run a test on an `m` metre course with
    /// progression `p` ([`crate::tables::watch_takes`]): a course other
    /// than 20 or 15 m and custom speeds need the live link, a preset past
    /// the first three needs `presets` to have it, a custom table `table`.
    pub fn takes(&self, m: u32, p: Prog) -> bool {
        crate::tables::watch_takes(m, p, self.can())
    }

    /// What its app can run ([`crate::tables::Can`]).
    pub fn can(&self) -> crate::tables::Can {
        crate::tables::Can {
            live: self.live,
            presets: self.presets,
            table: self.table,
            alt: self.alt,
            iv: self.iv,
        }
    }
}

/// The phone's test settings (`test.json`): the course and speeds its own
/// tests run, and the watch's too (they go to it with `beeptest-set`), the
/// watch's GPS speed setting, whether the phone beeps, how many levels
/// the Test page's whole-test ring shows, whether its rings name the
/// police roles' standards, whether a bell rings at each, and what the
/// phone says at each new level, and the runner's own targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestSettings {
    /// The course, metres ([`crate::tables::is_course`]).
    pub m: u32,
    pub p: Prog,
    /// How [`TestSettings::p`] alternates levels, or did last: what
    /// Settings' Alternating levels switch turns on ([`Alt::default`] at
    /// first). The phone's alone (the watch has what `p` says). In
    /// `test.json` as `"alt"`, `"2x50"`.
    pub alt: Alt,
    /// The intervals [`TestSettings::p`] is, or was last: what Settings'
    /// Interval training switch turns on ([`Intervals::default`] at first).
    /// The phone's alone. In `test.json` as `"iv"`, `"i4x240x180"`.
    pub iv: Intervals,
    /// The speeds [`TestSettings::p`] is, or was before interval training:
    /// what the switch turned off goes back to. In `test.json` as
    /// `"speeds"`.
    pub speeds: Prog,
    /// The watch records GPS speed.
    pub gps: bool,
    /// Beep on the phone (Settings' switch, on by default; the phone's
    /// alone).
    pub beep: bool,
    /// Test ring levels (Settings' stepper, 10 by default; the
    /// phone's alone).
    pub ring: RingLevels,
    /// Police role levels on the rings (Settings' switch, with any speeds;
    /// off at first, turned on by choosing the UK police test: `crate::sync`;
    /// the phone's alone): the Test page's rings name the standard each
    /// police role needs (`crate::police`). In `test.json` as `"labels"`;
    /// a file from before has `"roles"`, the switch as it was when only the
    /// police test showed it: it's read as on with that test alone.
    pub roles: bool,
    /// Bell at each target (Settings' switch, under Police role levels
    /// on the rings, on by default; the phone's alone): a bell as the test
    /// completes each target, and as it passes the personal best
    /// (`crate::run::Cue::Role`). In `test.json` as `"bell"`.
    pub bell: bool,
    /// Rounder test buttons (Technical settings' switch, on by default;
    /// the phone's alone): the Test page's buttons, in the corners round
    /// the rings, have all their corners as round as the outer one
    /// (`crate::ui::ring_buttons`). In `test.json` as `"round"`.
    pub round: bool,
    /// Say at each new level (Settings' three switches, all on by default;
    /// the phone's alone). In `test.json` as `"say"`.
    pub say: Say,
    /// Auto stop (Settings' Off, 1 to 5; the watch's turn detection): a
    /// test on the watch stops after this many beeps missed in a row, 0
    /// off. [`link::DEFAULT_MISS`] at first. Goes to the watch.
    pub miss: u8,
    /// Treadmill mode (Settings' switch, off at first, and the two under
    /// it: [`link::TM_ON`], [`link::TM_BRAKE`] and [`link::TM_AIR`] added
    /// up, [`link::DEFAULT_TM`] at first): on, no turns, so no turn
    /// detection (Auto stop is off, whatever `miss` says), and the Test
    /// page shows each level's incline ([`crate::tables::incline`]) with
    /// its options. Goes to the watch.
    pub tm: u32,
    /// Auto stop counts late beeps in the whole test, not in a row
    /// (Settings' "Count late"). Goes to the watch.
    pub mt: bool,
    /// Auto stop only warns (Settings' "Warn only"): a late beep is cued,
    /// the test goes on. Goes to the watch.
    pub mw: bool,
    /// The countdown before a test, s (Technical settings' stepper, 1 to
    /// [`link::MAX_COUNTDOWN`], [`link::COUNTDOWN`] at first): the phone's
    /// tests' and the watch's. Goes to the watch.
    pub cd: u32,
    /// The runner's own targets (the Levels pop-up's; `crate::targets`),
    /// in order. The phone's alone. In `test.json` as `"targets"`.
    pub targets: Vec<Target>,
}

/// A treadmill setting in `test.json` or `watch.json`: 0 to
/// [`link::MAX_TM`]; true or false (a build's before the options) is on
/// or off with [`link::DEFAULT_TM`]'s.
fn tm_json(v: &Value) -> Option<u32> {
    match v {
        Value::Bool(on) => Some(link::DEFAULT_TM | if *on { link::TM_ON } else { 0 }),
        v => v
            .as_u64()
            .filter(|&n| n <= u64::from(link::MAX_TM) && link::tm_ok(n as u32))
            .map(|n| n as u32),
    }
}

impl TestSettings {
    /// Treadmill mode is on.
    pub fn treadmill(&self) -> bool {
        self.tm & link::TM_ON != 0
    }

    /// The phone says something during a test: at each new level, or as
    /// a target is reached or the personal best passed. It gets its voice
    /// ready for one then.
    pub fn speaks(&self) -> bool {
        self.say.any() || self.says_reached() || self.coaches()
    }

    /// Interval training says each part as it starts, and to go faster or
    /// ease off (`crate::run`).
    pub fn coaches(&self) -> bool {
        self.say.coach && self.p.intervals().is_some()
    }

    /// The targets the test just completed, and a personal best passed,
    /// are said (`crate::run::Reached`).
    pub fn says_reached(&self) -> bool {
        self.say.role
    }

    /// There are targets on the rings: the police roles' (with the switch
    /// on) or the runner's own.
    pub fn has_targets(&self) -> bool {
        self.roles || !self.targets.is_empty()
    }

    /// The targets on the rings, a label a point of the test
    /// ([`crate::targets::labels`]).
    pub fn labels(&self) -> Vec<crate::targets::Label> {
        crate::targets::labels(self.roles, &self.targets)
    }
}

impl Default for TestSettings {
    fn default() -> TestSettings {
        TestSettings {
            m: 20,
            p: Prog::STANDARD,
            alt: Alt::default(),
            iv: Intervals::default(),
            speeds: Prog::STANDARD,
            gps: false,
            beep: true,
            ring: RingLevels::default(),
            roles: false,
            bell: true,
            round: true,
            say: Say::default(),
            miss: link::DEFAULT_MISS,
            tm: link::DEFAULT_TM,
            mt: false,
            mw: false,
            cd: link::COUNTDOWN,
            targets: Vec::new(),
        }
    }
}

/// What the phone says as each new level of a test begins
/// (`crate::run::NewLevel::words`): the level, its speed, and the heart
/// rate over the level before, each on or off. In `test.json` as `"say"`,
/// `{"level": true, "speed": true, "bpm": true}`; what isn't there, or
/// isn't true or false, is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Say {
    /// "The level".
    pub level: bool,
    /// "Its speed".
    pub speed: bool,
    /// "Heart rate over the last level".
    pub bpm: bool,
    /// "Say each target reached", under Police role levels on the rings:
    /// the targets the test just completed, and a personal best passed
    /// (`crate::run::Reached::words`), with the bell. In
    /// `test.json`'s `"say"` as `"role"`.
    pub role: bool,
    /// Interval training's "Spoken prompts": each hard part and recovery as
    /// it starts, and going faster or easing off to keep the heart rate in
    /// its range. In `test.json`'s `"say"` as `"coach"`.
    pub coach: bool,
}

impl Default for Say {
    fn default() -> Say {
        Say {
            level: true,
            speed: true,
            bpm: true,
            role: true,
            coach: true,
        }
    }
}

impl Say {
    /// Any of the three at each new level is on.
    pub fn any(self) -> bool {
        self.level || self.speed || self.bpm
    }

    /// As `test.json` has it.
    pub fn json(self) -> Value {
        json!({"level": self.level, "speed": self.speed, "bpm": self.bpm, "role": self.role, "coach": self.coach})
    }

    /// From `test.json`'s value: each part that isn't true or false is on.
    pub fn from_json(v: &Value) -> Say {
        let on = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(true);
        Say {
            level: on("level"),
            speed: on("speed"),
            bpm: on("bpm"),
            role: on("role"),
            coach: on("coach"),
        }
    }
}

/// How many levels the Test page's innermost ring (the whole test, a
/// segment a level) shows, before it grows past them: a number of levels,
/// or **My best**, the highest level reached so far
/// (`crate::ui::test::ring_levels` works that out). In `test.json` as
/// `"ring"`: the number, or `"best"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingLevels {
    Best,
    /// 1 to [`RingLevels::MAX`].
    Levels(u32),
}

impl Default for RingLevels {
    fn default() -> RingLevels {
        RingLevels::Levels(RingLevels::DEFAULT)
    }
}

impl RingLevels {
    /// Ten, unless set.
    pub const DEFAULT: u32 = 10;
    /// The stepper's highest: the most levels a test has.
    pub const MAX: u32 = tables::LEVELS;

    /// One stop along the stepper (`dir` -1 or 1): My best, 1, 2 ... 21,
    /// staying within them.
    pub fn step(self, dir: i32) -> RingLevels {
        let at = match self {
            RingLevels::Best => 0,
            RingLevels::Levels(n) => i64::from(n.clamp(1, RingLevels::MAX)),
        };
        match (at + i64::from(dir.signum())).clamp(0, i64::from(RingLevels::MAX)) {
            0 => RingLevels::Best,
            n => RingLevels::Levels(n as u32),
        }
    }

    /// As `test.json` has it.
    pub fn json(self) -> Value {
        match self {
            RingLevels::Best => "best".into(),
            RingLevels::Levels(n) => n.into(),
        }
    }

    /// From `test.json`'s value; `None` for anything else.
    pub fn from_json(v: &Value) -> Option<RingLevels> {
        match v {
            Value::String(s) if s == "best" => Some(RingLevels::Best),
            _ => v
                .as_u64()
                .filter(|n| (1..=u64::from(RingLevels::MAX)).contains(n))
                .map(|n| RingLevels::Levels(n as u32)),
        }
    }
}

/// Which of the [`TestSettings`] were changed on the phone and haven't been
/// seen on the watch yet (`test.json`'s `pending`): they go to the watch
/// when it's there, and a `state` saying them clears them
/// (`crate::sync`'s "pending set").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pending {
    pub m: bool,
    pub p: bool,
    pub gps: bool,
    pub miss: bool,
    pub tm: bool,
    /// `mt` and `mw` (they go together: [`link::late_line`]).
    pub late: bool,
    pub cd: bool,
}

/// A countdown in `test.json` or `watch.json`: 1 to
/// [`link::MAX_COUNTDOWN`] s.
fn cd_json(v: &serde_json::Map<String, Value>) -> Option<u32> {
    v.get("cd")
        .and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| (1..=link::MAX_COUNTDOWN).contains(n))
}

impl Pending {
    pub fn any(self) -> bool {
        self.m || self.p || self.gps || self.miss || self.tm || self.late || self.cd
    }
}

/// Which theme to show (`app.json`, key `theme`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Whatever the phone is set to.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    /// What `app.json` says: "system", "light", "dark".
    pub fn key(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    /// The theme `key` names; `None` for anything else.
    pub fn from_key(key: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.key() == key)
    }
}

/// A file to share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    Tcx,
    Csv,
}

impl Export {
    /// "tcx", "csv".
    pub fn extension(self) -> &'static str {
        match self {
            Export::Tcx => "tcx",
            Export::Csv => "csv",
        }
    }

    /// The file's type for the share sheet, as `interface.html` saves it.
    pub fn mime(self) -> &'static str {
        match self {
            Export::Tcx => "application/vnd.garmin.tcx+xml",
            Export::Csv => "text/csv",
        }
    }
}

/// `results.json`, read.
#[derive(Debug, Default)]
struct Data {
    /// Each result, in no order.
    results: Vec<Rec>,
    /// Oldest deletion first.
    tombstones: Vec<(String, Tombstone)>,
    hist: Hist,
    listed: Vec<String>,
}

impl Data {
    fn from_json(v: &Value) -> Data {
        let list = |key: &str| v[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let mut data = Data::default();
        for r in list("results") {
            match Rec::from_json(r) {
                Some(rec) if data.find(&rec.entry.f).is_none() => data.results.push(rec),
                _ => log::warn!("results.json: left out {r}"),
            }
        }
        for t in list("tombstones") {
            let state = match t["state"].as_str() {
                Some("pending") => Tombstone::Pending,
                Some("done") => Tombstone::Done,
                _ => continue,
            };
            // (The watch never had a test the phone ran alone: nothing to ask
            // it for.)
            let known = |f: &&str| {
                link::is_log_name(f) || (link::is_result_name(f) && state == Tombstone::Done)
            };
            if let Some(f) = t["f"].as_str().filter(known)
                && data.tombstone(f).is_none()
            {
                data.tombstones.push((f.to_string(), state));
            }
        }
        data.hist = v["hist"].as_str().and_then(Hist::parse).unwrap_or_default();
        data.listed = list("listed")
            .iter()
            .filter_map(Value::as_str)
            .filter(|f| link::is_log_name(f))
            .map(str::to_string)
            .collect();
        data
    }

    fn to_json(&self) -> Value {
        json!({
            "results": self.results.iter().map(Rec::to_json).collect::<Vec<_>>(),
            "tombstones": self.tombstones.iter()
                .map(|(f, t)| json!({"f": f, "state": t.key()}))
                .collect::<Vec<_>>(),
            "hist": self.hist.to_string(),
            "listed": self.listed,
        })
    }

    fn find(&self, f: &str) -> Option<usize> {
        self.results.iter().position(|r| r.entry.f == f)
    }

    fn tombstone(&self, f: &str) -> Option<Tombstone> {
        self.tombstones
            .iter()
            .find(|(t, _)| t == f)
            .map(|(_, s)| *s)
    }

    /// Pending tombstones the watch's history doesn't list (`listed`)
    /// become done, of those in `asked` (all of them when `None`): the
    /// watch has been seen without them. How many.
    fn settle(&mut self, listed: &[String], asked: Option<&[String]>) -> usize {
        let mut settled = 0;
        for (f, t) in &mut self.tombstones {
            if *t == Tombstone::Pending
                && !listed.contains(f)
                && asked.is_none_or(|a| a.contains(f))
            {
                *t = Tombstone::Done;
                settled += 1;
            }
        }
        settled
    }

    /// Pending edits of results the watch's history doesn't list
    /// (`listed`): the watch hasn't got them any more (it ignores an edit of
    /// one), so there's nothing to send. How many.
    fn settle_edits(&mut self, listed: &[String]) -> usize {
        let mut settled = 0;
        for r in &mut self.results {
            if r.pending && !listed.contains(&r.entry.f) {
                r.pending = false;
                settled += 1;
            }
        }
        settled
    }

    /// Marks `f` deleted as `state`: a done tombstone stays done.
    fn set_tombstone(&mut self, f: &str, state: Tombstone) {
        match self.tombstones.iter_mut().find(|(t, _)| t == f) {
            Some((_, s)) => {
                if *s == Tombstone::Pending {
                    *s = state;
                }
            }
            None => self.tombstones.push((f.to_string(), state)),
        }
    }
}

/// The store, opened on a directory. One per process on the phone
/// (`crate::platform::open`); tests open their own on temp directories.
/// `Sync`: the UI reads it while the engine writes.
#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    /// Held across each read-modify-write of `results.json`.
    lock: Mutex<()>,
}

impl Store {
    /// Opens the store in `dir`, making `dir`, `logs/`, `health/` and
    /// `exports/` if they aren't there. Reads nothing yet: a missing or
    /// unreadable `results.json` reads as empty.
    pub fn open(dir: &Path) -> io::Result<Store> {
        for sub in ["logs", "health", "exports"] {
            std::fs::create_dir_all(dir.join(sub))?;
        }
        Ok(Store {
            dir: dir.to_path_buf(),
            lock: Mutex::new(()),
        })
    }

    /// The directory the store is in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn results_path(&self) -> PathBuf {
        self.dir.join("results.json")
    }

    fn watch_path(&self) -> PathBuf {
        self.dir.join("watch.json")
    }

    fn app_path(&self) -> PathBuf {
        self.dir.join("app.json")
    }

    fn test_path(&self) -> PathBuf {
        self.dir.join("test.json")
    }

    /// `results.json` as it is, and the bytes it was read from (`None`
    /// when there's no file; an `Err` when there's one that doesn't read).
    fn read(&self) -> (Data, Result<Option<Vec<u8>>, ()>) {
        match std::fs::read(self.results_path()) {
            Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
                Ok(v) if v.is_object() => (Data::from_json(&v), Ok(Some(bytes))),
                _ => {
                    log::error!("results.json doesn't read: taken as empty");
                    (Data::default(), Err(()))
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Data::default(), Ok(None)),
            Err(e) => {
                log::error!("results.json: {e}");
                (Data::default(), Err(()))
            }
        }
    }

    fn data(&self) -> Data {
        self.read().0
    }

    /// Reads `results.json`, lets `change` change it, and writes it back
    /// if it changed, all under the store's lock.
    fn change<R>(&self, change: impl FnOnce(&mut Data) -> R) -> io::Result<R> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let (mut data, was) = self.read();
        let out = change(&mut data);
        let bytes = data.to_json().to_string().into_bytes();
        match was {
            Ok(Some(old)) if old == bytes => return Ok(out),
            Err(()) => {
                // Keep what didn't read, once, rather than lose it.
                let broken = self.dir.join("results.json.broken");
                if !broken.exists() {
                    let _ = std::fs::copy(self.results_path(), broken);
                }
            }
            _ => {}
        }
        write_atomic(&self.results_path(), &bytes)?;
        Ok(out)
    }

    /// What's in `logs/`: each log's state by its result's name (complete
    /// files, and the partials' sizes).
    fn logs_here(&self) -> BTreeMap<String, LogState> {
        let mut out = BTreeMap::new();
        let Ok(dir) = std::fs::read_dir(self.dir.join("logs")) else {
            return out;
        };
        for entry in dir.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if let Some(f) = name.strip_suffix(".part") {
                let len = entry.metadata().map_or(0, |m| m.len());
                // A complete log wins over a partial left beside it.
                out.entry(f.to_string()).or_insert(LogState::Partial(len));
            } else {
                out.insert(name, LogState::Complete);
            }
        }
        out
    }

    fn state_of(logs: &BTreeMap<String, LogState>, f: &str, nolog: bool) -> LogState {
        match logs.get(f) {
            Some(LogState::Complete) => LogState::Complete,
            _ if nolog => LogState::NoLog,
            Some(s) => *s,
            None => LogState::Missing,
        }
    }

    /// Every result, newest first (by `t`, then by `f`), each with its log
    /// state.
    pub fn results(&self) -> Vec<TestResult> {
        let data = self.data();
        let logs = self.logs_here();
        let mut out: Vec<TestResult> = data
            .results
            .iter()
            .map(|r| r.shown(Self::state_of(&logs, &r.entry.f, r.nolog)))
            .collect();
        out.sort_by(|a, b| (b.entry.t, &b.entry.f).cmp(&(a.entry.t, &a.entry.f)));
        out
    }

    /// The result whose log is `f`.
    pub fn result(&self, f: &str) -> Option<TestResult> {
        let data = self.data();
        let r = data.results.into_iter().find(|r| r.entry.f == f)?;
        let log = self.log_state_with(f, r.nolog);
        Some(r.shown(log))
    }

    /// The best result on each course and speed progression, by (course
    /// in metres, `p`) to its `f`: the furthest distance (`d`, an edited
    /// score's), the earlier one on a tie. A result on one progression
    /// isn't compared with another's: a 9.1 on 8.5, 9.5... km/h isn't one
    /// on the standard speeds.
    pub fn bests(&self) -> BTreeMap<Kind, String> {
        self.best_entries()
            .into_iter()
            .map(|(k, e)| (k, e.f))
            .collect()
    }

    /// The personal best on tests of `kind`: how far its best result got
    /// ([`Store::bests`], an edited score's), `None` with none.
    pub fn personal_best(&self, kind: Kind) -> Option<Point> {
        Some(self.best_entries().remove(&kind)?.point())
    }

    /// [`Store::bests`]' entries.
    fn best_entries(&self) -> BTreeMap<Kind, Entry> {
        let mut best: BTreeMap<Kind, Entry> = BTreeMap::new();
        for r in self.data().results {
            let e = r.shown(LogState::Missing).entry;
            let key = e.kind();
            // (Interval training has no score, so no best.)
            if key == INTERVALS {
                continue;
            }
            let better = best.get(&key).is_none_or(|b| {
                (e.d, std::cmp::Reverse((e.t, &e.f))) > (b.d, std::cmp::Reverse((b.t, &b.f)))
            });
            if better {
                best.insert(key, e);
            }
        }
        best
    }

    /// Every tombstone, by log file name.
    pub fn tombstones(&self) -> BTreeMap<String, Tombstone> {
        self.data().tombstones.into_iter().collect()
    }

    /// The pending tombstones' names, for `beeptest-sync`'s `del`, oldest
    /// deletion first.
    pub fn pending_deletes(&self) -> Vec<String> {
        self.data()
            .tombstones
            .into_iter()
            .filter(|(_, t)| *t == Tombstone::Pending)
            .map(|(f, _)| f)
            .collect()
    }

    /// The watch's history as last fetched whole.
    pub fn watch_history(&self) -> WatchHistory {
        let data = self.data();
        WatchHistory {
            hist: data.hist,
            listed: data.listed,
        }
    }

    /// Takes in the watch's history, fetched whole, as `hist`: `entries`
    /// in the watch's order ([`crate::link::parse_history`]). New results
    /// are added and known ones updated, by `f`; results the watch no
    /// longer lists are kept; none with a tombstone is added back; pending
    /// tombstones the watch no longer lists become done; and `hist` with
    /// the names listed becomes [`Store::watch_history`]. One write.
    pub fn merge_history(&self, entries: &[Entry], hist: Hist) -> io::Result<Merged> {
        let entries: Vec<(Entry, Option<Score>)> =
            entries.iter().map(|e| (e.clone(), None)).collect();
        self.merge(&entries, hist, None)
    }

    /// [`Store::merge_history`], but of the pending tombstones the watch no
    /// longer lists only those in `asked` become done: the deletes the
    /// watch was sent before this history (the sync engine's), not one
    /// made on the phone since, which a history fetched before it can't
    /// say anything about.
    pub fn merge_history_asked(
        &self,
        entries: &[Entry],
        hist: Hist,
        asked: &[String],
    ) -> io::Result<Merged> {
        let entries: Vec<(Entry, Option<Score>)> =
            entries.iter().map(|e| (e.clone(), None)).collect();
        self.merge(&entries, hist, Some(asked))
    }

    /// [`Store::merge_history_asked`] (all pending tombstones when `asked`
    /// is `None`), with the score the watch keeps edited on each entry
    /// ([`crate::link::parse_history_edited`]). A result whose edit is
    /// pending keeps the phone's, and is pending no more once the watch's
    /// is the same; any other takes the watch's (none, when it has none).
    /// Pending edits of results the history doesn't list are settled: the
    /// watch hasn't got them.
    pub fn merge_history_edited(
        &self,
        entries: &[(Entry, Option<Score>)],
        hist: Hist,
        asked: Option<&[String]>,
    ) -> io::Result<Merged> {
        self.merge(entries, hist, asked)
    }

    fn merge(
        &self,
        entries: &[(Entry, Option<Score>)],
        hist: Hist,
        asked: Option<&[String]>,
    ) -> io::Result<Merged> {
        self.change(|data| {
            let mut merged = Merged::default();
            let mut listed: Vec<String> = Vec::new();
            for (e, edit) in entries {
                if !link::is_log_name(&e.f) || listed.contains(&e.f) {
                    continue;
                }
                listed.push(e.f.clone());
                if data.tombstone(&e.f).is_some() {
                    continue;
                }
                let edit = edit.filter(|s| tables::is_score(e.m, *s, e.p));
                match data.find(&e.f) {
                    Some(i) => {
                        let r = &mut data.results[i];
                        let was = r.clone();
                        r.entry = e.clone();
                        if !r.pending {
                            r.edit = edit;
                        } else if r.edit == edit {
                            r.pending = false;
                        }
                        // (A recorded score edited to itself is no edit.)
                        if r.edit
                            == Some(Score {
                                level: e.l,
                                shuttle: e.s,
                            })
                            && !r.pending
                        {
                            r.edit = None;
                        }
                        if *r != was {
                            merged.updated += 1;
                        }
                    }
                    None => {
                        data.results.push(Rec {
                            edit: edit.filter(|s| (s.level, s.shuttle) != (e.l, e.s)),
                            ..Rec::new(e.clone())
                        });
                        merged.added += 1;
                    }
                }
            }
            merged.settled = data.settle(&listed, asked);
            merged.updated += data.settle_edits(&listed);
            data.hist = hist;
            data.listed = listed;
            merged
        })
    }

    /// The watch's history is still the one last fetched whole (its `hist`
    /// is the same): pending tombstones in `asked` (the deletes the watch
    /// was sent) that it doesn't list become done, as
    /// [`Store::merge_history_asked`] would make them. That's a delete on
    /// the phone of a result the watch had already forgotten, which leaves
    /// its history as it was. How many.
    pub fn settle_unlisted(&self, asked: &[String]) -> io::Result<usize> {
        self.change(|data| {
            let listed = std::mem::take(&mut data.listed);
            let settled = data.settle(&listed, Some(asked));
            data.settle_edits(&listed);
            data.listed = listed;
            settled
        })
    }

    /// Deletes result `f` on the phone (the user, after confirming): the
    /// result and its log (complete or partial) go, and a pending tombstone
    /// stays (a done one stays done; one the phone ran alone has a done one
    /// at once, as the watch never had it), which is also how the server
    /// sync knows it was deleted ([`crate::server`]). False if there was no
    /// such result.
    pub fn delete(&self, f: &str) -> io::Result<bool> {
        if !link::is_result_name(f) {
            return Ok(false);
        }
        let had = self.change(|data| {
            let Some(i) = data.find(f) else {
                return false;
            };
            data.results.remove(i);
            let state = if link::is_log_name(f) {
                Tombstone::Pending
            } else {
                Tombstone::Done
            };
            data.set_tombstone(f, state);
            true
        })?;
        if had {
            self.remove_logs(f)?;
        }
        Ok(had)
    }

    /// Edits result `f`'s score on the phone (the user, on its page): to
    /// `score`, or with `None` (or the recorded score) back to the one it
    /// recorded. The recorded score, the duration, the heart rates and the
    /// log stay as they were. A score its own test can't have
    /// ([`crate::tables::is_score`]) is refused, as is a result the store
    /// hasn't got: false, and nothing written. On a result the watch has
    /// it's pending until the watch's history shows it
    /// ([`Store::pending_edits`]); one the phone ran alone is done at once.
    /// True when it changed anything (the same edit again doesn't).
    pub fn edit(&self, f: &str, score: Option<Score>) -> io::Result<bool> {
        if !link::is_result_name(f) {
            return Ok(false);
        }
        self.change(|data| {
            let Some(i) = data.find(f) else {
                return false;
            };
            let r = &mut data.results[i];
            let e = &r.entry;
            if score.is_some_and(|s| !tables::is_score(e.m, s, e.p)) {
                return false;
            }
            let score = score.map(|s| tables::canonical(e.m, s, e.p));
            let score = score.filter(|s| (s.level, s.shuttle) != (e.l, e.s));
            if r.edit == score {
                return false;
            }
            r.edit = score;
            r.pending = link::is_log_name(f);
            true
        })
    }

    /// Sets result `f`'s note (the user, on its page) to `note`
    /// ([`tidy_note`]: an empty one takes it off). The phone's alone:
    /// nothing goes to the watch. False, and nothing written, when it's
    /// the note already, or the store hasn't got the result.
    pub fn set_note(&self, f: &str, note: &str) -> io::Result<bool> {
        if !link::is_result_name(f) {
            return Ok(false);
        }
        let note = tidy_note(note);
        self.change(|data| {
            let Some(i) = data.find(f) else {
                return false;
            };
            let r = &mut data.results[i];
            if r.note == note {
                return false;
            }
            r.note = note;
            true
        })
    }

    /// The edits made on the phone the watch hasn't been seen with yet, by
    /// log file name: the score, or `None` for an edit taken off. What the
    /// sync sends a watch that takes them (`beeptest-edit`), a level's 0
    /// as the level before's last shuttle, as every such watch takes it
    /// ([`tables::sent`]).
    pub fn pending_edits(&self) -> Vec<(String, Option<Score>)> {
        let mut out: Vec<(String, Option<Score>)> = self
            .data()
            .results
            .into_iter()
            .filter(|r| r.pending)
            .map(|r| {
                let sent = r.edit.map(|s| tables::sent(r.entry.m, s, r.entry.p));
                (r.entry.f, sent)
            })
            .collect();
        out.sort();
        out
    }

    /// The watch says `names` were deleted there: each result and its log
    /// go, with a done tombstone. How many results there were to delete.
    pub fn deleted_on_watch(&self, names: &[String]) -> io::Result<usize> {
        let names: Vec<&String> = names.iter().filter(|f| link::is_log_name(f)).collect();
        if names.is_empty() {
            return Ok(0);
        }
        let gone = self.change(|data| {
            let mut gone = Vec::new();
            for f in &names {
                if let Some(i) = data.find(f) {
                    data.results.remove(i);
                    gone.push(f.to_string());
                }
                // Done, so a history that still lists it (one fetched
                // before the delete, say) can't bring it back.
                match data.tombstones.iter_mut().find(|(t, _)| t == *f) {
                    Some((_, s)) => *s = Tombstone::Done,
                    None => data.tombstones.push((f.to_string(), Tombstone::Done)),
                }
            }
            gone
        })?;
        for f in &gone {
            self.remove_logs(f)?;
        }
        Ok(gone.len())
    }

    fn remove_logs(&self, f: &str) -> io::Result<()> {
        remove_if_there(&self.log_path(f))?;
        remove_if_there(&self.part_path(f))
    }

    /// How much of `f`'s log is here.
    pub fn log_state(&self, f: &str) -> LogState {
        let nolog = self
            .data()
            .results
            .iter()
            .any(|r| r.entry.f == f && r.nolog);
        self.log_state_with(f, nolog)
    }

    fn log_state_with(&self, f: &str, nolog: bool) -> LogState {
        if !link::is_result_name(f) {
            return LogState::Missing;
        }
        if self.log_path(f).is_file() {
            LogState::Complete
        } else if nolog {
            LogState::NoLog
        } else {
            match std::fs::metadata(self.part_path(f)) {
                Ok(m) => LogState::Partial(m.len()),
                Err(_) => LogState::Missing,
            }
        }
    }

    /// Where `f`'s complete log is (`logs/<f>`), whether it's there or not.
    /// For a name that isn't a log's, `logs/not-a-log`, which no log is.
    pub fn log_path(&self, f: &str) -> PathBuf {
        let name = if link::is_result_name(f) {
            f
        } else {
            "not-a-log"
        };
        self.dir.join("logs").join(name)
    }

    fn part_path(&self, f: &str) -> PathBuf {
        let mut path = self.log_path(f).into_os_string();
        path.push(".part");
        PathBuf::from(path)
    }

    /// The size of `f`'s partial log (`logs/<f>.part`), 0 with none: where
    /// the next `beeptest-get` starts.
    pub fn part_len(&self, f: &str) -> u64 {
        if !link::is_log_name(f) {
            return 0;
        }
        std::fs::metadata(self.part_path(f)).map_or(0, |m| m.len())
    }

    /// Appends a piece to `f`'s partial log, making it if need be. Returns
    /// the partial's new size. An error for a name that isn't a log's.
    pub fn append_part(&self, f: &str, bytes: &[u8]) -> io::Result<u64> {
        check_name(f)?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.part_path(f))?;
        file.write_all(bytes)?;
        Ok(file.metadata()?.len())
    }

    /// Throws `f`'s partial log away (the watch's file is shorter than it:
    /// start again from 0).
    pub fn drop_part(&self, f: &str) -> io::Result<()> {
        check_name(f)?;
        remove_if_there(&self.part_path(f))
    }

    /// `f`'s partial log is all of it: renames `logs/<f>.part` to
    /// `logs/<f>` (an empty log when there's no partial: the watch's file
    /// was empty).
    pub fn finish_log(&self, f: &str) -> io::Result<()> {
        check_name(f)?;
        let part = self.part_path(f);
        if !part.exists() {
            std::fs::File::create(&part)?;
        }
        std::fs::File::open(&part)?.sync_all()?;
        std::fs::rename(part, self.log_path(f))?;
        // Here after all, so not "no log" any more.
        self.change(|data| {
            if let Some(i) = data.find(f) {
                data.results[i].nolog = false;
            }
        })
    }

    /// The watch hasn't got `f`'s log: marks the result [`LogState::NoLog`]
    /// so it isn't asked for again, and drops any partial.
    pub fn set_no_log(&self, f: &str) -> io::Result<()> {
        check_name(f)?;
        self.change(|data| {
            if let Some(i) = data.find(f) {
                data.results[i].nolog = true;
            }
        })?;
        self.drop_part(f)
    }

    /// `f`'s complete log, read ([`crate::beeplog::parse`]); `None` until
    /// it's all here.
    pub fn log(&self, f: &str) -> Option<beeplog::Log> {
        if !link::is_result_name(f) {
            return None;
        }
        let bytes = std::fs::read(self.log_path(f)).ok()?;
        // Each byte a char, as the watch's strings are (the logs are ASCII).
        let text: String = bytes.iter().map(|&b| char::from(b)).collect();
        Some(beeplog::parse(&text))
    }

    /// Writes `f`'s log as TCX (leaving out heart rate readings below
    /// `min_confidence`) or CSV to `exports/<file base>.<ext>`
    /// ([`crate::beeplog::file_base`]), for the share sheet, and returns
    /// where. An error to show when the log isn't all here yet or has no
    /// samples.
    pub fn export(&self, f: &str, kind: Export, min_confidence: f64) -> Result<PathBuf, String> {
        let log = self
            .log(f)
            .ok_or_else(|| "The log hasn't come from the watch yet".to_string())?;
        // An edited score is the TCX's summary (its notes), and the note
        // follows it there; the laps, the samples and the CSV's rows are
        // the log's, as recorded.
        let result = self.result(f);
        let summary = result
            .as_ref()
            .filter(|r| r.edited.is_some())
            .map(|r| beeplog::Summary {
                level: r.entry.l,
                shuttle: r.entry.s,
                dist: r.entry.d,
            });
        let note = result.map(|r| r.note).unwrap_or_default();
        let text = match kind {
            Export::Tcx => beeplog::to_tcx_noted(&log, min_confidence, summary, &note)?,
            Export::Csv => beeplog::to_csv(&log)?,
        };
        let path = self.dir.join("exports").join(format!(
            "{}.{}",
            beeplog::file_base(&log)?,
            kind.extension()
        ));
        write_atomic(&path, text.as_bytes())
            .map_err(|e| format!("Couldn't write the file: {e}"))?;
        Ok(path)
    }

    /// What the watch last said.
    pub fn watch_state(&self) -> WatchState {
        let v = read_object(&self.watch_path());
        WatchState {
            version: v.get("version").and_then(Value::as_str).map(str::to_string),
            m: v.get("m")
                .and_then(Value::as_u64)
                .and_then(|m| u32::try_from(m).ok()),
            gps: v.get("gps").and_then(Value::as_bool),
            p: v.get("p").and_then(Prog::from_json),
            live: v.get("live").and_then(Value::as_bool).unwrap_or(false),
            // (A watch.json from before presets has police: 4.)
            presets: v
                .get("presets")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(if v.get("police").and_then(Value::as_bool) == Some(true) {
                    crate::tables::POLICE + 1
                } else {
                    0
                }),
            table: v.get("table").and_then(Value::as_bool).unwrap_or(false),
            // (`true` from before it was how long.)
            alt: match v.get("alt") {
                Some(Value::Bool(true)) => Alt::PCT_AT_FIRST,
                n => n
                    .and_then(Value::as_u64)
                    .and_then(|n| u8::try_from(n).ok())
                    .unwrap_or(0),
            },
            iv: v.get("iv").and_then(Value::as_bool).unwrap_or(false),
            edit: v.get("edit").and_then(Value::as_bool).unwrap_or(false),
            shift: v.get("shift").and_then(Value::as_bool).unwrap_or(false),
            pause: v.get("pause").and_then(Value::as_bool).unwrap_or(false),
            miss: v
                .get("miss")
                .and_then(Value::as_u64)
                .filter(|&n| n <= link::MAX_MISS as u64)
                .map(|n| n as u8),
            tm: v.get("tm").and_then(tm_json),
            mt: v.get("mt").and_then(Value::as_bool),
            mw: v.get("mw").and_then(Value::as_bool),
            cd: cd_json(&v),
            sn: v.get("sn").and_then(Value::as_str).map(str::to_string),
            battery: v
                .get("bat")
                .and_then(Value::as_u64)
                .filter(|&n| n <= 100)
                .map(|n| link::Battery {
                    percent: n as u8,
                    charging: v.get("chg").and_then(Value::as_bool).unwrap_or(false),
                }),
            run: v
                .get("run")
                .and_then(Value::as_str)
                .filter(|f| link::is_log_name(f))
                .map(str::to_string),
            heard: v.get("heard").and_then(Value::as_i64),
        }
    }

    /// Saves what the watch said, leaving `watch.json`'s other keys (the
    /// direct link's) as they are.
    pub fn save_watch_state(&self, state: &WatchState) -> io::Result<()> {
        update_json(&self.watch_path(), |o| {
            let mut put = |key: &str, value: Option<Value>| match value {
                Some(v) => {
                    o.insert(key.into(), v);
                }
                None => {
                    o.remove(key);
                }
            };
            put("version", state.version.clone().map(Value::from));
            put("m", state.m.map(Value::from));
            put("gps", state.gps.map(Value::from));
            put("p", state.p.map(Prog::json));
            put("live", state.live.then_some(Value::from(true)));
            put(
                "presets",
                (state.presets > 0).then_some(Value::from(state.presets)),
            );
            put(
                "police",
                (state.presets > crate::tables::POLICE).then_some(Value::from(true)),
            );
            put("table", state.table.then_some(Value::from(true)));
            put("alt", (state.alt > 0).then_some(Value::from(state.alt)));
            put("iv", state.iv.then_some(Value::from(true)));
            put("edit", state.edit.then_some(Value::from(true)));
            put("shift", state.shift.then_some(Value::from(true)));
            put("pause", state.pause.then_some(Value::from(true)));
            put("miss", state.miss.map(Value::from));
            put("tm", state.tm.map(Value::from));
            put("mt", state.mt.map(Value::from));
            put("mw", state.mw.map(Value::from));
            put("cd", state.cd.map(Value::from));
            put("sn", state.sn.clone().map(Value::from));
            put("bat", state.battery.map(|b| Value::from(b.percent)));
            put("chg", state.battery.map(|b| Value::from(b.charging)));
            put("run", state.run.clone().map(Value::from));
            put("heard", state.heard.map(Value::from));
        })
    }

    /// Keeps a result that came from the server ([`crate::server`]): its
    /// entry as recorded, the edited score, the note and the log (when the
    /// server has it). Nothing changes, and false, when the phone has it
    /// already or deleted it (a tombstone). An edit of a watch's result is
    /// pending, so it goes to this phone's watch, if the result's from it,
    /// and the watch's own score doesn't replace it.
    pub fn add_synced(
        &self,
        entry: &Entry,
        edit: Option<Score>,
        note: &str,
        log: Option<&str>,
    ) -> io::Result<bool> {
        check_result_name(&entry.f)?;
        let f = entry.f.clone();
        if self.data().find(&f).is_some() {
            return Ok(false);
        }
        if let Some(log) = log {
            self.put_log(&f, log)?;
        }
        let edit = edit
            .filter(|s| tables::is_score(entry.m, *s, entry.p))
            .map(|s| tables::canonical(entry.m, s, entry.p))
            .filter(|s| (s.level, s.shuttle) != (entry.l, entry.s));
        let added = self.change(|data| {
            if data.find(&f).is_some() || data.tombstone(&f).is_some() {
                return false;
            }
            let mut rec = Rec::new(entry.clone());
            rec.edit = edit;
            rec.pending = edit.is_some() && link::is_log_name(&f);
            rec.note = tidy_note(note);
            data.results.push(rec);
            true
        })?;
        if !added && log.is_some() && self.data().find(&f).is_none() {
            let _ = remove_if_there(&self.log_path(&f));
        }
        Ok(added)
    }

    /// Keeps `text` as `f`'s complete log, from the server, unless the
    /// phone has all of it already: any partial goes. False when it was
    /// here.
    pub fn put_log(&self, f: &str, text: &str) -> io::Result<bool> {
        check_result_name(f)?;
        if self.log_path(f).is_file() {
            return Ok(false);
        }
        write_atomic(&self.log_path(f), text.as_bytes())?;
        remove_if_there(&self.part_path(f))?;
        self.change(|data| {
            if let Some(i) = data.find(f) {
                data.results[i].nolog = false;
            }
        })?;
        Ok(true)
    }

    /// `f`'s complete log as text, `None` until all of it is here.
    pub fn log_text(&self, f: &str) -> Option<String> {
        if !link::is_result_name(f) {
            return None;
        }
        std::fs::read_to_string(self.log_path(f)).ok()
    }

    /// Keeps a test the phone ran alone (`crate::run`): its log, `log` in
    /// the watch's CSV format, at `logs/<f>`, then its entry. `entry.f` must
    /// be a phone log's name ([`crate::link::is_phone_log_name`]); one that's
    /// there already is replaced.
    pub fn add_phone_result(&self, entry: &Entry, log: &str) -> io::Result<()> {
        if !link::is_phone_log_name(&entry.f) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("not a phone log's name: {:?}", entry.f),
            ));
        }
        write_atomic(&self.log_path(&entry.f), log.as_bytes())?;
        self.change(|data| match data.find(&entry.f) {
            Some(i) => data.results[i] = Rec::new(entry.clone()),
            None => data.results.push(Rec::new(entry.clone())),
        })
    }

    /// The phone's test settings, and which are still to go to the watch.
    /// Defaults (20 m, the standard speeds, no GPS speed, beeping, 10
    /// levels on the test ring, role levels on the rings with a bell, all
    /// of each new level said) for what `test.json` hasn't got or has
    /// wrong.
    pub fn test_settings_pending(&self) -> (TestSettings, Pending) {
        let v = read_object(&self.test_path());
        let d = TestSettings::default();
        let p = v.get("p").and_then(Prog::from_json).unwrap_or(d.p);
        // The switch as it was before it was shown with any speeds: on at
        // first, and with the police test alone.
        let old_roles = || v.get("roles").and_then(Value::as_bool).unwrap_or(true) && p.is_police();
        let mut settings = TestSettings {
            m: v.get("m")
                .and_then(Value::as_u64)
                .and_then(|m| u32::try_from(m).ok())
                .filter(|m| tables::is_course(*m))
                .unwrap_or(d.m),
            p,
            alt: p
                .alt()
                .or_else(|| v.get("alt").and_then(Value::as_str).and_then(Alt::parse))
                .unwrap_or_default(),
            iv: p
                .intervals()
                .or_else(|| {
                    v.get("iv")
                        .and_then(Value::as_str)
                        .and_then(Intervals::parse)
                })
                .unwrap_or_default(),
            speeds: Some(p)
                .filter(|p| p.intervals().is_none())
                .or_else(|| v.get("speeds").and_then(Prog::from_json))
                .filter(|p| p.intervals().is_none())
                .unwrap_or(d.speeds),
            gps: v.get("gps").and_then(Value::as_bool).unwrap_or(d.gps),
            beep: v.get("beep").and_then(Value::as_bool).unwrap_or(d.beep),
            ring: v
                .get("ring")
                .and_then(RingLevels::from_json)
                .unwrap_or(d.ring),
            roles: v
                .get("labels")
                .and_then(Value::as_bool)
                .unwrap_or_else(old_roles),
            bell: v.get("bell").and_then(Value::as_bool).unwrap_or(d.bell),
            round: v.get("round").and_then(Value::as_bool).unwrap_or(d.round),
            say: v.get("say").map_or(d.say, Say::from_json),
            miss: v
                .get("miss")
                .and_then(Value::as_u64)
                .filter(|&n| n <= link::MAX_MISS as u64)
                .map_or(d.miss, |n| n as u8),
            tm: v.get("tm").and_then(tm_json).unwrap_or(d.tm),
            mt: v.get("mt").and_then(Value::as_bool).unwrap_or(d.mt),
            mw: v.get("mw").and_then(Value::as_bool).unwrap_or(d.mw),
            cd: cd_json(&v).unwrap_or(d.cd),
            targets: crate::targets::from_json(v.get("targets")),
        };
        // The police test is on 15 m, whatever the file says.
        settings.m = tables::course_for(settings.m, settings.p);
        let pending = v.get("pending").cloned().unwrap_or_default();
        let flag = |k: &str| pending.get(k).and_then(Value::as_bool).unwrap_or(false);
        let pending = Pending {
            m: flag("m"),
            p: flag("p"),
            gps: flag("gps"),
            miss: flag("miss"),
            tm: flag("tm"),
            late: flag("late"),
            cd: flag("cd"),
        };
        (settings, pending)
    }

    /// The phone's test settings ([`Store::test_settings_pending`]).
    pub fn test_settings(&self) -> TestSettings {
        self.test_settings_pending().0
    }

    /// Saves the phone's test settings and what's still to go to the
    /// watch. (The sync engine's to write: through
    /// `crate::sync::Input::SetTest`.)
    /// The police test is saved with `m` 15, whatever `s.m` says.
    pub fn save_test_settings(&self, s: &TestSettings, pending: Pending) -> io::Result<()> {
        update_json(&self.test_path(), |o| {
            o.insert("m".into(), tables::course_for(s.m, s.p).into());
            o.insert("p".into(), s.p.json());
            o.insert("alt".into(), s.p.alt().unwrap_or(s.alt).text().into());
            o.insert("iv".into(), s.p.intervals().unwrap_or(s.iv).text().into());
            let speeds = if s.p.intervals().is_some() {
                s.speeds
            } else {
                s.p
            };
            o.insert("speeds".into(), speeds.json());
            o.insert("gps".into(), s.gps.into());
            o.insert("beep".into(), s.beep.into());
            o.insert("ring".into(), s.ring.json());
            o.insert("labels".into(), s.roles.into());
            o.remove("roles");
            o.insert("bell".into(), s.bell.into());
            o.insert("round".into(), s.round.into());
            o.insert("say".into(), s.say.json());
            o.insert("miss".into(), s.miss.into());
            o.insert("tm".into(), s.tm.into());
            o.insert("mt".into(), s.mt.into());
            o.insert("mw".into(), s.mw.into());
            o.insert("cd".into(), s.cd.into());
            o.insert("targets".into(), crate::targets::json(&s.targets));
            o.insert(
                "pending".into(),
                json!({"m": pending.m, "p": pending.p, "gps": pending.gps, "miss": pending.miss, "tm": pending.tm, "late": pending.late, "cd": pending.cd}),
            );
        })
    }

    /// The theme chosen in Settings.
    pub fn theme(&self) -> Theme {
        read_object(&self.app_path())
            .get("theme")
            .and_then(Value::as_str)
            .and_then(Theme::from_key)
            .unwrap_or_default()
    }

    pub fn set_theme(&self, theme: Theme) -> io::Result<()> {
        update_json(&self.app_path(), |o| {
            o.insert("theme".into(), theme.key().into());
        })
    }
}

/// As [`check_name`], for a test the phone ran alone too.
fn check_result_name(f: &str) -> io::Result<()> {
    if link::is_result_name(f) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("not a result's name: {f:?}"),
        ))
    }
}

fn check_name(f: &str) -> io::Result<()> {
    if link::is_log_name(f) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("not a log's name: {f:?}"),
        ))
    }
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The JSON object in `path`; empty if it's missing or isn't one.
pub(crate) fn read_object(path: &Path) -> Map<String, Value> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| match v {
            Value::Object(o) => Some(o),
            _ => None,
        })
        .unwrap_or_default()
}

/// Writes `bytes` to `path` atomically: to `<path>.tmp` first (flushed to
/// the disk), then renamed over it.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let written = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

static JSON_LOCK: Mutex<()> = Mutex::new(());

/// Changes some keys of the JSON object in `path`: reads it (an empty
/// object if it's missing or isn't one), lets `change` edit it, and writes
/// it back atomically. One process-wide lock is held throughout, so two
/// writers of the same file (`watch.json`) can't lose each other's keys.
pub fn update_json(path: &Path, change: impl FnOnce(&mut Map<String, Value>)) -> io::Result<()> {
    let _guard = JSON_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut object = read_object(path);
    change(&mut object);
    write_atomic(path, Value::Object(object).to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(f: &str, t: i64, m: u32, d: u32) -> Entry {
        Entry {
            f: f.into(),
            t,
            m,
            p: Prog::STANDARD,
            l: 3,
            s: 2,
            d,
            dur: 200,
            max: 170,
            avg: 150,
            late: None,
            tm: 0,
        }
    }

    const A: &str = "beeptest.1781344800.csv";
    const B: &str = "beeptest.1781258400.csv";
    const C: &str = "beeptest.1781172000.csv";

    fn names(store: &Store) -> Vec<String> {
        store.results().into_iter().map(|r| r.entry.f).collect()
    }

    #[test]
    fn merges_the_watchs_history() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(store.results(), vec![]);
        assert_eq!(store.watch_history(), WatchHistory::default());
        let hist = Hist { len: 10, crc: 99 };
        let m = store
            .merge_history(
                &[
                    entry(A, 3000, 20, 500),
                    entry(B, 2000, 15, 300),
                    entry(C, 1000, 20, 900),
                ],
                hist,
            )
            .unwrap();
        assert_eq!(
            m,
            Merged {
                added: 3,
                updated: 0,
                settled: 0
            }
        );
        assert!(m.changed());
        assert_eq!(names(&store), vec![A, B, C]);
        assert_eq!(store.watch_history().listed, vec![A, B, C]);
        assert_eq!(store.watch_history().hist, hist);
        assert_eq!(store.result(A).unwrap().log, LogState::Missing);

        // The watch dropped C (it keeps 30) and its clock moved A's t: C is
        // kept, A updated.
        let m = store
            .merge_history(&[entry(A, 3500, 20, 500), entry(B, 2000, 15, 300)], hist)
            .unwrap();
        assert_eq!((m.added, m.updated), (0, 1));
        assert_eq!(names(&store), vec![A, B, C]);
        assert_eq!(store.result(A).unwrap().entry.t, 3500);
        assert_eq!(store.watch_history().listed, vec![A, B]);
        // The same again changes nothing.
        assert!(
            !store
                .merge_history(&[entry(A, 3500, 20, 500)], hist)
                .unwrap()
                .changed()
        );

        // Bests: the furthest on each course, the earlier on a tie.
        store
            .merge_history(&[entry("beeptest.5.csv", 5000, 20, 900)], hist)
            .unwrap();
        assert_eq!(
            store.bests(),
            BTreeMap::from([
                ((15, Prog::STANDARD, 0), B.to_string()),
                ((20, Prog::STANDARD, 0), C.to_string())
            ])
        );
        // On other speeds, a best of their own, even when it's shorter: a
        // result on one progression isn't compared with another's.
        let fast = |f: &str, p, d| Entry {
            p: Prog::Preset(p),
            ..entry(f, 6000, 20, d)
        };
        store
            .merge_history(
                &[
                    fast("beeptest.6.csv", 2, 400),
                    fast("beeptest.7.csv", 2, 1200),
                    fast("beeptest.8.csv", 1, 100),
                ],
                hist,
            )
            .unwrap();
        assert_eq!(
            store.bests(),
            BTreeMap::from([
                ((15, Prog::STANDARD, 0), B.to_string()),
                ((20, Prog::STANDARD, 0), C.to_string()),
                ((20, Prog::Preset(1), 0), "beeptest.8.csv".to_string()),
                ((20, Prog::Preset(2), 0), "beeptest.7.csv".to_string()),
            ])
        );
        assert_eq!(
            store.result("beeptest.8.csv").unwrap().entry.p,
            Prog::Preset(1)
        );
        // Any course and custom speeds: each a best of its own.
        let custom = Prog::custom(8.5, 0.25).unwrap();
        store
            .merge_history(
                &[
                    Entry {
                        p: custom,
                        ..entry("beeptest.9.csv", 7000, 18, 300)
                    },
                    entry("beeptest.10.csv", 7000, 18, 100),
                ],
                hist,
            )
            .unwrap();
        let bests = store.bests();
        assert_eq!(bests[&(18, custom, 0)], "beeptest.9.csv");
        assert_eq!(bests[&(18, Prog::STANDARD, 0)], "beeptest.10.csv");
        assert_eq!(store.result("beeptest.9.csv").unwrap().entry.p, custom);
        // A new store on the same directory reads the same.
        let again = Store::open(dir.path()).unwrap();
        assert_eq!(again.results(), store.results());
        assert_eq!(again.watch_history(), store.watch_history());
    }

    #[test]
    fn tombstones_both_ways() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let h = Hist::default();
        let all = [entry(A, 3, 20, 1), entry(B, 2, 20, 1), entry(C, 1, 20, 1)];
        store.merge_history(&all, h).unwrap();
        store.append_part(A, b"start").unwrap();
        store.append_part(B, b"whole").unwrap();
        store.finish_log(B).unwrap();

        // Deleted on the phone: gone with its log, pending until the watch
        // is seen without it, and a history listing it doesn't bring it back.
        assert!(store.delete(A).unwrap());
        assert!(!store.delete(A).unwrap());
        assert!(!store.delete("../../etc/passwd").unwrap());
        assert_eq!(store.part_len(A), 0);
        assert_eq!(store.pending_deletes(), vec![A]);
        store.merge_history(&all, h).unwrap();
        assert_eq!(names(&store), vec![B, C]);
        assert_eq!(store.pending_deletes(), vec![A]);
        assert!(store.delete(C).unwrap());
        assert_eq!(store.pending_deletes(), vec![A, C]);
        // The watch no longer lists A: done. C still listed: pending.
        let m = store.merge_history(&all[1..], h).unwrap();
        assert_eq!(m.settled, 1);
        assert_eq!(store.pending_deletes(), vec![C]);
        assert_eq!(store.tombstones()[A], Tombstone::Done);
        // A watch restored from a backup lists A again: it stays deleted.
        store.merge_history(&all, h).unwrap();
        assert_eq!(names(&store), vec![B]);
        assert_eq!(store.tombstones()[A], Tombstone::Done);

        // Deleted on the watch: gone here with its log, done.
        assert_eq!(store.log_state(B), LogState::Complete);
        assert_eq!(
            store
                .deleted_on_watch(&[B.into(), "beeptest.77.csv".into(), "../x".into()])
                .unwrap(),
            1
        );
        assert_eq!(names(&store), Vec::<String>::new());
        assert!(!store.log_path(B).exists());
        assert_eq!(store.tombstones()[B], Tombstone::Done);
        assert_eq!(store.tombstones()["beeptest.77.csv"], Tombstone::Done);
        assert!(!store.tombstones().contains_key("../x"));
        // The watch deleting one the phone deleted first: done.
        store.deleted_on_watch(&[C.into()]).unwrap();
        assert_eq!(store.pending_deletes(), Vec::<String>::new());
        // Nothing comes back.
        store.merge_history(&all, h).unwrap();
        assert!(store.results().is_empty());
    }

    #[test]
    fn logs_arrive_in_pieces() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        store
            .merge_history(&[entry(A, 1, 20, 1), entry(B, 2, 20, 1)], Hist::default())
            .unwrap();
        assert_eq!(store.part_len(A), 0);
        assert_eq!(
            store
                .append_part(A, b"start,1781344800000,-60,20\n")
                .unwrap(),
            27
        );
        assert_eq!(store.append_part(A, b"0.0,100,95,1,0,0.0\n").unwrap(), 46);
        assert_eq!(store.log_state(A), LogState::Partial(46));
        assert_eq!(store.result(A).unwrap().log, LogState::Partial(46));
        assert_eq!(store.log(A), None);
        assert!(store.export(A, Export::Csv, 0.0).is_err());
        store.finish_log(A).unwrap();
        assert_eq!(store.log_state(A), LogState::Complete);
        assert_eq!(store.part_len(A), 0);
        assert_eq!(store.log(A).unwrap().samples.len(), 1);

        // Exports, with beeplog's name.
        let csv = store.export(A, Export::Csv, 0.0).unwrap();
        assert_eq!(
            csv,
            dir.path().join("exports/beeptest-20m-2026-06-13-11-00.csv")
        );
        assert!(std::fs::read_to_string(&csv).unwrap().starts_with("time,"));
        let tcx = store.export(A, Export::Tcx, 50.0).unwrap();
        assert!(tcx.ends_with("beeptest-20m-2026-06-13-11-00.tcx"));

        // No log on the watch: marked, and the partial dropped.
        store.append_part(B, b"x").unwrap();
        store.set_no_log(B).unwrap();
        assert_eq!(store.log_state(B), LogState::NoLog);
        assert_eq!(store.part_len(B), 0);
        assert_eq!(
            store.results().iter().map(|r| r.log).collect::<Vec<_>>(),
            vec![LogState::NoLog, LogState::Complete]
        );
        // A partial dropped starts again from 0.
        store.append_part(C, b"abc").unwrap();
        store.drop_part(C).unwrap();
        assert_eq!(store.part_len(C), 0);
        // An empty log is a log.
        store.finish_log(C).unwrap();
        assert_eq!(store.log_state(C), LogState::Complete);
    }

    #[test]
    fn names_never_leave_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("data")).unwrap();
        for bad in ["../x", "../../x.csv", "/tmp/x", "beeptest.json", "", ".."] {
            assert!(store.append_part(bad, b"x").is_err(), "{bad}");
            assert!(store.finish_log(bad).is_err(), "{bad}");
            assert!(store.set_no_log(bad).is_err(), "{bad}");
            assert!(store.drop_part(bad).is_err(), "{bad}");
            assert_eq!(store.part_len(bad), 0);
            assert_eq!(store.log_state(bad), LogState::Missing);
            assert!(
                store
                    .log_path(bad)
                    .starts_with(dir.path().join("data/logs"))
            );
            assert_eq!(store.log(bad), None);
            assert!(store.export(bad, Export::Tcx, 0.0).is_err());
        }
        // A history with a bad name is left alone.
        store
            .merge_history(&[entry("../x", 1, 20, 1)], Hist::default())
            .unwrap();
        assert!(store.results().is_empty());
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            1,
            "only data/"
        );
    }

    #[test]
    fn a_broken_results_file_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        std::fs::write(dir.path().join("results.json"), "{not json").unwrap();
        assert!(store.results().is_empty());
        store
            .merge_history(&[entry(A, 1, 20, 1)], Hist::default())
            .unwrap();
        assert_eq!(names(&store), vec![A]);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("results.json.broken")).unwrap(),
            "{not json"
        );
        // An entry that doesn't read is left out (a speed progression the
        // phone doesn't know among them); the rest stay, one without a `p`
        // (from before the speeds) on the standard ones.
        std::fs::write(
            dir.path().join("results.json"),
            r#"{"results":[{"f":"x"},{"f":"beeptest.1.csv","t":1,"m":20,"l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0,"nolog":true},{"f":"beeptest.4.csv","t":1,"m":20,"p":6,"l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0},{"f":"beeptest.5.csv","t":1,"m":20,"p":"1","l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0}],"tombstones":[{"f":"beeptest.2.csv","state":"pending"},{"f":"y","state":"done"},{"f":"beeptest.3.csv","state":"maybe"}],"hist":"5:6","listed":["beeptest.1.csv",7,"../z"]}"#,
        )
        .unwrap();
        assert_eq!(names(&store), vec!["beeptest.1.csv"]);
        assert_eq!(
            store.result("beeptest.1.csv").unwrap().entry.p,
            Prog::STANDARD
        );
        assert_eq!(store.log_state("beeptest.1.csv"), LogState::NoLog);
        assert_eq!(store.pending_deletes(), vec!["beeptest.2.csv"]);
        assert_eq!(store.tombstones().len(), 1);
        assert_eq!(
            store.watch_history(),
            WatchHistory {
                hist: Hist { len: 5, crc: 6 },
                listed: vec!["beeptest.1.csv".into()]
            }
        );
    }

    /// The server's `TestType.completed` has the same.
    #[test]
    fn levels_done_count_each_step_back_run() {
        let done = |shuttles: u32, l, s, p: &str| {
            Entry {
                f: "beeptest.1.csv".into(),
                t: 1000,
                m: 20,
                p: Prog::parse_text(p).unwrap(),
                l,
                s,
                d: shuttles * 20,
                dur: 60,
                max: 0,
                avg: 0,
                late: None,
                tm: 0,
            }
            .levels_done()
        };
        assert_eq!(done(40, 5, 0, "a2x50:0"), 6);
        assert_eq!(done(43, 5, 0, "a2x50:0"), 6);
        assert_eq!(done(44, 5, 0, "a2x50:0"), 7);
        assert_eq!(done(45, 5, 1, "a2x50:0"), 7);
        assert_eq!(done(7, 2, 0, "a2x50:0"), 1);
        assert_eq!(done(32, 5, 0, "0"), 4);
        assert_eq!(done(3, 1, 3, "0"), 0);
        assert_eq!(done(0, 5, 1, "i4x240x180x600"), 5);
    }

    /// `watch.json` from before it had how long a step back the watch takes.
    #[test]
    fn a_watch_that_alternates_from_before_takes_a_whole_level() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        for (json, want) in [
            (r#"{"v":"0.0.27","alt":true}"#, 100),
            (r#"{"v":"0.0.32","alt":200}"#, 200),
            (r#"{"v":"0.0.26"}"#, 0),
        ] {
            std::fs::write(dir.path().join("watch.json"), json).unwrap();
            assert_eq!(store.watch_state().alt, want, "{json}");
            store.save_watch_state(&store.watch_state()).unwrap();
            assert_eq!(store.watch_state().alt, want, "{json}, saved");
        }
    }

    #[test]
    fn watch_state_and_theme_keep_other_keys() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(store.watch_state(), WatchState::default());
        assert_eq!(store.theme(), Theme::System);
        update_json(&dir.path().join("watch.json"), |o| {
            o.insert("direct".into(), true.into());
        })
        .unwrap();
        let s = WatchState {
            mt: None,
            mw: None,
            cd: Some(12),
            version: Some("0.0.6".into()),
            m: Some(15),
            gps: Some(true),
            p: Some(Prog::Preset(2)),
            live: false,
            presets: 0,
            table: false,
            alt: 0,
            iv: false,
            edit: true,
            shift: true,
            pause: true,
            miss: Some(4),
            run: Some(A.into()),
            heard: Some(1_781_344_800),
            tm: None,
            sn: Some("1781344800123".into()),
            battery: Some(link::Battery {
                percent: 82,
                charging: true,
            }),
        };
        store.save_watch_state(&s).unwrap();
        assert_eq!(store.watch_state(), s);
        let none = WatchState {
            run: None,
            ..s.clone()
        };
        store.save_watch_state(&none).unwrap();
        assert_eq!(store.watch_state(), none);
        let file = read_object(&dir.path().join("watch.json"));
        assert_eq!(file["direct"], true);
        assert!(!file.contains_key("run"));
        assert_eq!(file["p"], 2);
        // One with the live link, on custom speeds and another course.
        let live = WatchState {
            m: Some(18),
            p: Prog::custom(8.5, 0.25),
            live: true,
            ..none.clone()
        };
        store.save_watch_state(&live).unwrap();
        assert_eq!(store.watch_state(), live);
        let file = read_object(&dir.path().join("watch.json"));
        assert_eq!(file["p"], serde_json::json!([8.5, 0.25]));
        assert_eq!(file["live"], true);
        // One with the police test, on it (0.0.8: 4 presets).
        let police = WatchState {
            m: Some(15),
            p: Some(Prog::POLICE),
            live: true,
            presets: 4,
            ..none.clone()
        };
        store.save_watch_state(&police).unwrap();
        assert_eq!(store.watch_state(), police);
        let file = read_object(&dir.path().join("watch.json"));
        assert_eq!(
            (&file["p"], &file["presets"], &file["police"]),
            (
                &serde_json::json!(3),
                &serde_json::json!(4),
                &serde_json::json!(true)
            )
        );
        // One on 8.5, 9.0, 9.5... (0.0.9: 5 presets).
        let five = WatchState {
            m: Some(20),
            p: Some(Prog::Preset(4)),
            presets: 5,
            ..police.clone()
        };
        store.save_watch_state(&five).unwrap();
        assert_eq!(store.watch_state(), five);
        assert!(five.takes(20, Prog::Preset(4)) && !police.takes(20, Prog::Preset(4)));
        // A watch.json from the police build (police, no presets): 4.
        update_json(&dir.path().join("watch.json"), |o| {
            o.remove("presets");
        })
        .unwrap();
        assert_eq!(store.watch_state().presets, 4);
        store.save_watch_state(&none).unwrap();
        let file = read_object(&dir.path().join("watch.json"));
        assert!(
            !file.contains_key("live")
                && !file.contains_key("police")
                && !file.contains_key("presets")
        );
        // A watch without the Speeds setting, or its battery: neither kept.
        let old = WatchState {
            p: None,
            battery: None,
            ..none
        };
        store.save_watch_state(&old).unwrap();
        assert_eq!(store.watch_state(), old);
        assert!(!read_object(&dir.path().join("watch.json")).contains_key("p"));
        // A watch.json from before the speeds (or with one the phone doesn't
        // know) reads, without one.
        std::fs::write(
            dir.path().join("watch.json"),
            r#"{"version":"0.0.6","m":20,"gps":false,"heard":5,"direct":true}"#,
        )
        .unwrap();
        assert_eq!(
            store.watch_state(),
            WatchState {
                version: Some("0.0.6".into()),
                m: Some(20),
                gps: Some(false),
                heard: Some(5),
                ..WatchState::default()
            }
        );
        std::fs::write(dir.path().join("watch.json"), r#"{"p":6}"#).unwrap();
        assert_eq!(store.watch_state().p, None);

        store.set_theme(Theme::Dark).unwrap();
        assert_eq!(store.theme(), Theme::Dark);
        std::fs::write(dir.path().join("app.json"), r#"{"theme":"purple"}"#).unwrap();
        assert_eq!(store.theme(), Theme::System);
        assert_eq!(Theme::from_key("light"), Some(Theme::Light));
        assert_eq!(Export::Tcx.mime(), "application/vnd.garmin.tcx+xml");
    }

    #[test]
    fn writes_are_atomic() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.json");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert!(!dir.path().join("f.json.tmp").exists());
        // A write that can't happen leaves the file as it was.
        assert!(write_atomic(&dir.path().join("no/such/dir"), b"x").is_err());
        // update_json over something that isn't an object starts afresh.
        std::fs::write(&path, "[1]").unwrap();
        update_json(&path, |o| {
            o.insert("a".into(), 1.into());
        })
        .unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), r#"{"a":1}"#);
        // Two writers of one file keep each other's keys.
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for n in 0..20 {
                        update_json(&path, |o| {
                            o.insert(format!("k{i}"), n.into());
                        })
                        .unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(read_object(&path).len(), 9);
    }

    #[test]
    fn scores() {
        let e = Entry {
            l: 9,
            s: 4,
            ..entry(A, 1, 20, 1)
        };
        assert_eq!(e.score_text(), "9.4");
        assert_eq!(
            e.total_shuttles(),
            crate::tables::total_shuttles(20, 9, 4, Prog::STANDARD)
        );
        assert_eq!(e.speeds(), None);
        let e = Entry {
            p: Prog::Preset(1),
            ..e
        };
        assert_eq!(e.total_shuttles(), 73);
        assert_eq!(e.speeds().as_deref(), Some("8.0, 8.5, 9.0... kmh"));
        assert!(!e.on_phone());
    }

    const PHONE: &str = "beepphone.1781344800.csv";

    #[test]
    fn tests_run_on_the_phone_are_results_the_watch_never_hears_of() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let e = Entry {
            f: PHONE.into(),
            p: Prog::custom(8.5, 0.25).unwrap(),
            max: 0,
            avg: 0,
            ..entry(PHONE, 1_781_344_800_000, 18, 216)
        };
        let log = "start,1781344800000,-60,18,8.5+0.25\n0.0,0,0,1,0,0.0\nend,0.0,0,0,0,0,0\n";
        store.add_phone_result(&e, log).unwrap();
        assert!(e.on_phone());
        assert_eq!(names(&store), vec![PHONE]);
        assert_eq!(store.result(PHONE).unwrap().log, LogState::Complete);
        assert_eq!(store.result(PHONE).unwrap().entry, e);
        let read = store.log(PHONE).unwrap();
        assert_eq!((read.course, read.progression), (18.0, e.p));
        assert!(store.export(PHONE, Export::Csv, 0.0).is_ok());
        // A new store reads it back.
        assert_eq!(Store::open(dir.path()).unwrap().results(), store.results());
        // Only a phone log's name.
        assert!(store.add_phone_result(&entry(A, 1, 20, 1), "x").is_err());
        // The watch never had it: deleting leaves a done tombstone (for the
        // server), and the sync has nothing to tell the watch.
        assert!(store.delete(PHONE).unwrap());
        assert!(store.results().is_empty());
        assert!(!store.log_path(PHONE).exists());
        assert_eq!(store.tombstones()[PHONE], Tombstone::Done);
        assert!(store.pending_deletes().is_empty());
        let again = Store::open(dir.path()).unwrap();
        assert_eq!(again.tombstones()[PHONE], Tombstone::Done);
        // A watch's history can't name one.
        store
            .merge_history(&[entry(PHONE, 1, 20, 1)], Hist::default())
            .unwrap();
        assert!(store.results().is_empty());
    }

    /// A result recorded 8.1 on the standard 20 m test (62 shuttles).
    fn eight_one(f: &str, t: i64) -> Entry {
        Entry {
            l: 8,
            s: 1,
            d: 1240,
            ..entry(f, t, 20, 1240)
        }
    }

    fn at(level: u32, shuttle: u32) -> Score {
        Score { level, shuttle }
    }

    #[test]
    fn an_edited_score_is_kept_beside_the_recorded_one() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let hist = Hist { len: 10, crc: 99 };
        store
            .merge_history(&[eight_one(A, 2_000), eight_one(B, 1_000)], hist)
            .unwrap();
        assert_eq!(
            store.bests()[&(20, Prog::STANDARD, 0)],
            B,
            "the earlier, on a tie"
        );
        // 7.3: 54 shuttles, 1080 m.
        assert!(store.edit(A, Some(at(7, 3))).unwrap());
        let r = store.result(A).unwrap();
        assert_eq!((r.entry.l, r.entry.s, r.entry.d), (7, 3, 1080));
        assert_eq!(r.score(), at(7, 3));
        assert_eq!(r.recorded(), at(8, 1));
        assert_eq!(
            r.edited,
            Some(Edited {
                score: at(8, 1),
                d: 1240,
                pending: true
            })
        );
        assert_eq!((r.entry.dur, r.entry.max, r.entry.avg), (200, 170, 150));
        assert_eq!(r.entry.total_shuttles(), 54);
        assert_eq!(store.pending_edits(), vec![(A.to_string(), Some(at(7, 3)))]);
        // Kept: a new store reads it, and results.json has the recorded
        // score beside it.
        let again = Store::open(dir.path()).unwrap();
        assert_eq!(again.results(), store.results());
        let file = std::fs::read_to_string(dir.path().join("results.json")).unwrap();
        let v: Value = serde_json::from_str(&file).unwrap();
        let a = v["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["f"] == A)
            .unwrap();
        assert_eq!(
            (&a["l"], &a["s"], &a["d"], &a["el"], &a["es"], &a["ep"]),
            (
                &json!(8),
                &json!(1),
                &json!(1240),
                &json!(7),
                &json!(3),
                &json!(true)
            )
        );
        // Best goes by the edited distance: B's 8.1 now.
        assert_eq!(store.bests()[&(20, Prog::STANDARD, 0)], B);
        assert!(store.edit(A, Some(at(9, 2))).unwrap());
        assert_eq!(store.bests()[&(20, Prog::STANDARD, 0)], A);
        // The same again changes nothing; a score the test can't have is
        // refused; so is a result that isn't there.
        assert!(!store.edit(A, Some(at(9, 2))).unwrap());
        for bad in [at(1, 0), at(9, 12), at(22, 1), at(0, 1), at(21, 17)] {
            assert!(!store.edit(A, Some(bad)).unwrap(), "{}", bad.text());
        }
        assert_eq!(store.result(A).unwrap().score(), at(9, 2));
        // Level 10 reached is 10.0 here, 9.11 the same, and goes to the
        // watch as 9.11, as every watch with edits takes it.
        assert!(store.edit(A, Some(at(10, 0))).unwrap());
        assert!(!store.edit(A, Some(at(9, 11))).unwrap());
        assert_eq!(store.result(A).unwrap().score(), at(10, 0));
        assert!(
            store
                .pending_edits()
                .contains(&(A.to_string(), Some(at(9, 11))))
        );
        assert!(store.edit(A, Some(at(9, 2))).unwrap());
        assert!(!store.edit(C, Some(at(1, 1))).unwrap());
        // 0.0 and 21.16 are its lowest and highest.
        assert!(store.edit(A, Some(at(0, 0))).unwrap());
        assert_eq!(store.result(A).unwrap().entry.d, 0);
        assert!(store.edit(A, Some(at(21, 16))).unwrap());
        assert_eq!(store.result(A).unwrap().entry.d, 247 * 20);
        // Back to the recorded score: no edit, but still to go to the watch
        // (its removal).
        assert!(store.edit(A, None).unwrap());
        let r = store.result(A).unwrap();
        assert_eq!((r.score(), r.entry.d, r.edited), (at(8, 1), 1240, None));
        assert_eq!(store.pending_edits(), vec![(A.to_string(), None)]);
        // The recorded score as an edit is no edit.
        assert!(store.edit(A, Some(at(7, 3))).unwrap());
        assert!(store.edit(A, Some(at(8, 1))).unwrap());
        assert_eq!(store.result(A).unwrap().edited, None);
        // The log is never changed.
        assert_eq!(store.log_state(A), LogState::Missing);
    }

    /// An edited score's distance is on its own test's course and table,
    /// as the watch's `ed`: the police test's on 15 m whatever `m` says, a
    /// custom table's on its own levels.
    #[test]
    fn an_edited_distance_is_on_the_results_own_test() {
        let table = Prog::parse_text("t12x2;14.4x1;18x2").unwrap();
        assert_eq!(
            edited_distance(20, at(5, 4), Prog::POLICE),
            (7 + 8 + 8 + 8 + 4) * 15
        );
        assert_eq!(
            edited_distance(15, at(5, 4), Prog::POLICE),
            (7 + 8 + 8 + 8 + 4) * 15
        );
        assert_eq!(edited_distance(10, at(3, 2), table), 50);
        assert_eq!(edited_distance(10, at(0, 0), table), 0);
        assert_eq!(edited_distance(20, at(7, 3), Prog::STANDARD), 1080);
        // Alternating levels: 5.0 is after the step back (4) after level 4.
        let alt = Prog::STANDARD.with_alt(Alt::new(2, 50));
        assert_eq!(edited_distance(20, at(5, 0), alt), 44 * 20);
        assert_eq!(edited_distance(20, at(5, 1), alt), 45 * 20);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let police = Entry {
            l: 9,
            s: 2,
            p: Prog::POLICE,
            ..entry(A, 2_000, 15, 1395)
        };
        store
            .merge_history(&[police], Hist { len: 1, crc: 1 })
            .unwrap();
        assert!(!store.edit(A, Some(at(13, 13))).unwrap(), "past its 13.12");
        assert!(store.edit(A, Some(at(13, 12))).unwrap());
        assert_eq!(store.result(A).unwrap().entry.d, 1875);
    }

    #[test]
    fn the_watchs_history_doesnt_undo_an_edit_until_it_has_it() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let h1 = Hist { len: 1, crc: 1 };
        let h2 = Hist { len: 2, crc: 2 };
        store
            .merge_history(&[eight_one(A, 2_000), eight_one(B, 1_000)], h1)
            .unwrap();
        store.edit(A, Some(at(7, 3))).unwrap();
        // The watch's history fetched again, without the edit (it hasn't
        // had it): the phone's stays, pending.
        let m = store
            .merge_history_edited(
                &[(eight_one(A, 2_000), None), (eight_one(B, 1_000), None)],
                h1,
                None,
            )
            .unwrap();
        assert!(!m.changed());
        let r = store.result(A).unwrap();
        assert_eq!((r.score(), r.edited.unwrap().pending), (at(7, 3), true));
        // ...or with another (a phone's before): still the phone's.
        store
            .merge_history_edited(&[(eight_one(A, 2_000), Some(at(6, 1)))], h1, None)
            .unwrap();
        assert_eq!(store.result(A).unwrap().score(), at(7, 3));
        assert_eq!(store.pending_edits().len(), 1);
        // With it: done, and the same from then on.
        let m = store
            .merge_history_edited(
                &[
                    (eight_one(A, 2_000), Some(at(7, 3))),
                    (eight_one(B, 1_000), None),
                ],
                h2,
                None,
            )
            .unwrap();
        assert!(m.changed(), "no longer pending");
        let r = store.result(A).unwrap();
        assert_eq!((r.score(), r.edited.unwrap().pending), (at(7, 3), false));
        assert!(store.pending_edits().is_empty());
        // The recorded score from the watch stays as it was beside it.
        assert_eq!(r.recorded(), at(8, 1));

        // A phone that lost its data gets the edit back from the watch.
        let dir2 = tempfile::tempdir().unwrap();
        let fresh = Store::open(dir2.path()).unwrap();
        fresh
            .merge_history_edited(
                &[
                    (eight_one(A, 2_000), Some(at(7, 3))),
                    (eight_one(B, 1_000), None),
                ],
                h2,
                None,
            )
            .unwrap();
        assert_eq!(fresh.result(A), store.result(A));
        assert!(fresh.pending_edits().is_empty());
        // One the watch takes off (or another phone changed) is followed
        // when this phone's isn't pending...
        fresh
            .merge_history_edited(&[(eight_one(A, 2_000), Some(at(6, 2)))], h1, None)
            .unwrap();
        assert_eq!(fresh.result(A).unwrap().score(), at(6, 2));
        fresh
            .merge_history_edited(&[(eight_one(A, 2_000), None)], h2, None)
            .unwrap();
        assert_eq!(fresh.result(A).unwrap().edited, None);
        // ...level 9 reached as the watch keeps it (8.11) is 9.0...
        fresh
            .merge_history_edited(&[(eight_one(A, 2_000), Some(at(8, 11)))], h1, None)
            .unwrap();
        assert_eq!(fresh.result(A).unwrap().score(), at(9, 0));
        // ...and one the watch has that its test can't score is none.
        fresh
            .merge_history_edited(&[(eight_one(A, 2_000), Some(at(9, 12)))], h2, None)
            .unwrap();
        assert_eq!(fresh.result(A).unwrap().edited, None);

        // A removal pending stays one until the watch has none.
        store.edit(A, None).unwrap();
        store
            .merge_history_edited(&[(eight_one(A, 2_000), Some(at(7, 3)))], h2, None)
            .unwrap();
        assert_eq!(store.result(A).unwrap().edited, None);
        assert_eq!(store.pending_edits(), vec![(A.to_string(), None)]);
        store
            .merge_history_edited(&[(eight_one(A, 2_000), None)], h1, None)
            .unwrap();
        assert!(store.pending_edits().is_empty());

        // An edit of a result the watch no longer lists: nothing to send.
        store.edit(B, Some(at(1, 1))).unwrap();
        assert_eq!(store.pending_edits().len(), 1);
        store
            .merge_history_edited(&[(eight_one(A, 2_000), None)], h2, None)
            .unwrap();
        assert!(store.pending_edits().is_empty());
        assert_eq!(
            store.result(B).unwrap().score(),
            at(1, 1),
            "kept on the phone"
        );
        // ...also when the watch's history is still the one fetched last.
        store.edit(B, Some(at(1, 2))).unwrap();
        assert_eq!(store.settle_unlisted(&[]).unwrap(), 0);
        assert!(store.pending_edits().is_empty());
    }

    #[test]
    fn a_test_run_on_the_phone_is_edited_on_the_phone_only() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let e = eight_one(PHONE, 1_781_344_800_000);
        let log = "start,1781344800000,-60,20\n0.0,0,0,1,0,0.0\nend,9.0,8,1,1240,0,0\n";
        store.add_phone_result(&e, log).unwrap();
        assert!(store.edit(PHONE, Some(at(7, 3))).unwrap());
        let r = store.result(PHONE).unwrap();
        assert_eq!((r.score(), r.entry.d), (at(7, 3), 1080));
        assert!(!r.edited.unwrap().pending, "the watch never had it");
        assert!(store.pending_edits().is_empty());
        // Its TCX's notes say the edited score; its laps and samples (and
        // the CSV) stay as the log has them.
        let tcx = std::fs::read_to_string(store.export(PHONE, Export::Tcx, 0.0).unwrap()).unwrap();
        assert!(
            tcx.contains("<Notes>20m beep test result 7.3, 1080 m</Notes>"),
            "{tcx}"
        );
        let csv = std::fs::read_to_string(store.export(PHONE, Export::Csv, 0.0).unwrap()).unwrap();
        assert_eq!(csv, beeplog::to_csv(&store.log(PHONE).unwrap()).unwrap());
        store.edit(PHONE, None).unwrap();
        let tcx = std::fs::read_to_string(store.export(PHONE, Export::Tcx, 0.0).unwrap()).unwrap();
        assert!(
            tcx.contains("<Notes>20m beep test result 8.1, 1240 m</Notes>"),
            "{tcx}"
        );
        assert!(store.pending_edits().is_empty());
    }

    #[test]
    fn a_note_is_the_phones_alone_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let hist = Hist { len: 10, crc: 99 };
        store
            .merge_history(&[eight_one(A, 2_000), eight_one(B, 1_000)], hist)
            .unwrap();
        assert_eq!(store.result(A).unwrap().note, "");
        // Kept tidy: no blank space or lines at either end.
        assert!(store.set_note(A, "\n  Windy,\nwet grass  \n\n").unwrap());
        assert_eq!(store.result(A).unwrap().note, "Windy,\nwet grass");
        assert!(!store.set_note(A, "Windy,\nwet grass").unwrap(), "the same");
        assert!(!store.set_note(C, "no such result").unwrap());
        assert!(!store.set_note("../x", "not a name").unwrap());
        // Nothing for the watch: no pending edit, and its history (with
        // or without an edit) leaves the note alone.
        assert!(store.pending_edits().is_empty());
        let h2 = Hist { len: 11, crc: 98 };
        store
            .merge_history_edited(&[(eight_one(A, 2_000), Some(at(7, 3)))], h2, None)
            .unwrap();
        let r = store.result(A).unwrap();
        assert_eq!(
            (r.score(), r.note.as_str()),
            (at(7, 3), "Windy,\nwet grass")
        );
        // Kept in results.json, and read back.
        let file = std::fs::read_to_string(dir.path().join("results.json")).unwrap();
        let v: Value = serde_json::from_str(&file).unwrap();
        let a = v["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["f"] == A)
            .unwrap();
        assert_eq!(a["note"], "Windy,\nwet grass");
        assert!(file.matches("\"note\"").count() == 1, "none on B: {file}");
        assert_eq!(Store::open(dir.path()).unwrap().results(), store.results());
        // As long as it may be, and no longer.
        let long = "a".repeat(NOTE_MAX + 50);
        assert!(store.set_note(A, &long).unwrap());
        assert_eq!(store.result(A).unwrap().note.chars().count(), NOTE_MAX);
        // An empty one takes it off.
        assert!(store.set_note(A, " \n ").unwrap());
        assert_eq!(store.result(A).unwrap().note, "");
        let file = std::fs::read_to_string(dir.path().join("results.json")).unwrap();
        assert!(!file.contains("\"note\""), "{file}");
        // It goes with its result.
        store.set_note(B, "gone soon").unwrap();
        store.delete(B).unwrap();
        assert!(store.result(B).is_none());
    }

    #[test]
    fn a_notes_in_its_tcx() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let e = eight_one(PHONE, 1_781_344_800_000);
        let log = "start,1781344800000,-60,20\n0.0,0,0,1,0,0.0\nend,9.0,8,1,1240,0,0\n";
        store.add_phone_result(&e, log).unwrap();
        store
            .set_note(PHONE, "Sports hall <A&B>\nfelt good")
            .unwrap();
        let tcx = std::fs::read_to_string(store.export(PHONE, Export::Tcx, 0.0).unwrap()).unwrap();
        assert!(
            tcx.contains(
                "<Notes>20m beep test result 8.1, 1240 m\nSports hall &lt;A&amp;B&gt;\nfelt good</Notes>"
            ),
            "{tcx}"
        );
        // After an edited score too.
        store.edit(PHONE, Some(at(7, 3))).unwrap();
        let tcx = std::fs::read_to_string(store.export(PHONE, Export::Tcx, 0.0).unwrap()).unwrap();
        assert!(
            tcx.contains("<Notes>20m beep test result 7.3, 1080 m\nSports hall"),
            "{tcx}"
        );
        // The CSV is the log's, as recorded.
        let csv = std::fs::read_to_string(store.export(PHONE, Export::Csv, 0.0).unwrap()).unwrap();
        assert!(!csv.contains("Sports hall"));
    }

    /// The treadmill setting: one the watch takes kept (`link::tm_ok`:
    /// options, a fixed incline, a weight); true or false (a build's
    /// before its options) is on or off with braking and air; anything
    /// else the default.
    #[test]
    fn the_treadmill_setting_reads_numbers_and_the_old_switch() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        for (v, want) in [
            (json!(5), 5),
            (json!(0), 0),
            (json!(true), 7),
            (json!(false), 6),
            (json!(8), 8),
            (json!(7 + 8 * 21 + 2048 * 80), 7 + 8 * 21 + 2048 * 80),
            (json!(8 * 160), 6),
            (json!(2048 * 20 + 7), 6),
            (json!(2048 * 201 + 7), 6),
            (
                json!(link::TM_QUIET + 7 + 2048 * 80),
                link::TM_QUIET + 7 + 2048 * 80,
            ),
            (json!(link::TM_BRAKES * 10 + 5), link::TM_BRAKES * 10 + 5),
            (json!(link::TM_BRAKES * 21 + 5), 6),
            (json!(link::TM_BRAKES * 10 + 3), link::TM_BRAKES * 10 + 3),
            (json!(link::TM_BRAKES * 20 + 3), 6),
            (json!("1"), 6),
        ] {
            std::fs::write(store.test_path(), json!({ "tm": v }).to_string()).unwrap();
            assert_eq!(store.test_settings().tm, want, "{v}");
        }
    }

    #[test]
    fn test_settings_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        assert_eq!(
            store.test_settings_pending(),
            (TestSettings::default(), Pending::default())
        );
        assert!(TestSettings::default().beep);
        let s = TestSettings {
            mt: false,
            mw: false,
            cd: 45,
            m: 18,
            p: Prog::custom(8.5, 0.25).unwrap(),
            alt: Alt::new(3, 40).unwrap(),
            iv: Intervals::new(5, 480, 120).unwrap(),
            speeds: Prog::custom(8.5, 0.25).unwrap(),
            gps: true,
            beep: false,
            ring: RingLevels::Best,
            roles: false,
            bell: false,
            round: false,
            targets: vec![crate::targets::Target::new(9, 5, "PB").unwrap()],
            miss: 3,
            say: Say {
                level: false,
                speed: true,
                bpm: false,
                role: false,
                coach: false,
            },
            tm: 0,
        };
        let pending = Pending {
            late: false,
            cd: true,
            m: true,
            p: false,
            gps: true,
            miss: false,
            tm: false,
        };
        store.save_test_settings(&s, pending).unwrap();
        assert_eq!(store.test_settings_pending(), (s.clone(), pending));
        assert_eq!(store.test_settings(), s);
        assert!(pending.any() && !Pending::default().any());
        // Interval training keeps the speeds it took the place of, and
        // its own once it's off.
        let mut iv = s.clone();
        iv.p = Prog::Intervals(Intervals::new(4, 480, 180).unwrap());
        store.save_test_settings(&iv, pending).unwrap();
        let back = store.test_settings();
        assert_eq!((back.p, back.speeds), (iv.p, s.p));
        assert_eq!(Prog::Intervals(back.iv), iv.p);
        let off = TestSettings { p: s.p, ..back };
        store.save_test_settings(&off, pending).unwrap();
        assert_eq!(Prog::Intervals(store.test_settings().iv), iv.p);
        // The police test is saved on 15 m, whatever course it's given.
        let police = TestSettings {
            m: 20,
            p: Prog::POLICE,
            ..s.clone()
        };
        store.save_test_settings(&police, pending).unwrap();
        let raw: Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("test.json")).unwrap()).unwrap();
        assert_eq!((raw["m"].as_u64(), raw["p"].as_u64()), (Some(15), Some(3)));
        // What doesn't read is the default.
        std::fs::write(
            dir.path().join("test.json"),
            r#"{"m":3,"p":[1,1],"gps":"yes","beep":true,"pending":7}"#,
        )
        .unwrap();
        assert_eq!(
            store.test_settings_pending(),
            (TestSettings::default(), Pending::default())
        );
    }

    #[test]
    fn the_test_rings_levels_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let path = dir.path().join("test.json");
        // A settings file from before the setting: 10.
        std::fs::write(&path, r#"{"m":15,"p":0,"gps":false,"beep":false}"#).unwrap();
        let s = store.test_settings();
        assert_eq!((s.m, s.beep), (15, false));
        assert_eq!(s.ring, RingLevels::Levels(10));
        assert_eq!(RingLevels::default(), RingLevels::Levels(10));
        // A number, and My best, saved and read back, beside the rest.
        for ring in [
            RingLevels::Levels(21),
            RingLevels::Levels(1),
            RingLevels::Best,
        ] {
            store
                .save_test_settings(&TestSettings { ring, ..s.clone() }, Pending::default())
                .unwrap();
            assert_eq!(store.test_settings(), TestSettings { ring, ..s.clone() });
        }
        let raw: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(raw["ring"], "best");
        // What isn't one is 10.
        for bad in [
            r#""ring":0"#,
            r#""ring":22"#,
            r#""ring":"7""#,
            r#""ring":true"#,
        ] {
            std::fs::write(&path, format!("{{{bad}}}")).unwrap();
            assert_eq!(store.test_settings().ring, RingLevels::Levels(10), "{bad}");
        }
        // The stepper's stops: My best below 1, 21 the most.
        assert_eq!(RingLevels::Levels(1).step(-1), RingLevels::Best);
        assert_eq!(RingLevels::Best.step(-1), RingLevels::Best);
        assert_eq!(RingLevels::Best.step(1), RingLevels::Levels(1));
        assert_eq!(RingLevels::Levels(10).step(1), RingLevels::Levels(11));
        assert_eq!(RingLevels::Levels(21).step(1), RingLevels::Levels(21));
    }

    #[test]
    fn role_levels_on_the_rings_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let path = dir.path().join("test.json");
        // Off at first.
        assert!(!TestSettings::default().roles && !store.test_settings().roles);
        // A settings file from before the setting: on with the police test
        // (as the switch was at first), off with any other.
        std::fs::write(&path, r#"{"m":15,"p":3,"gps":false,"beep":true,"ring":12}"#).unwrap();
        let s = store.test_settings();
        assert_eq!(
            (s.p, s.ring, s.roles),
            (Prog::POLICE, RingLevels::Levels(12), true)
        );
        std::fs::write(&path, r#"{"m":20,"p":0}"#).unwrap();
        assert!(!store.test_settings().roles);
        // From before it was shown with any speeds: its "roles", with the
        // police test alone.
        for (file, on) in [
            (r#"{"m":15,"p":3,"roles":true}"#, true),
            (r#"{"m":15,"p":3,"roles":false}"#, false),
            (r#"{"m":20,"p":0,"roles":true}"#, false),
            (r#"{"m":15,"p":3,"roles":null}"#, true),
            (r#"{"m":20,"p":0,"roles":"true"}"#, false),
        ] {
            std::fs::write(&path, file).unwrap();
            assert_eq!(store.test_settings().roles, on, "{file}");
        }
        // Off and on, saved and read back beside the rest, with any speeds,
        // as "labels" (the old "roles" gone).
        std::fs::write(&path, r#"{"m":15,"p":3,"roles":true}"#).unwrap();
        for p in [Prog::POLICE, Prog::STANDARD] {
            for roles in [false, true, false, true] {
                let set = TestSettings {
                    p,
                    speeds: p,
                    roles,
                    ..s.clone()
                };
                store.save_test_settings(&set, Pending::default()).unwrap();
                assert_eq!(store.test_settings(), set);
                let raw: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
                assert_eq!(
                    (&raw["labels"], raw.get("roles")),
                    (&Value::from(roles), None)
                );
            }
        }
        // What isn't true or false is as if it weren't there.
        for (bad, p, on) in [
            (r#""labels":0"#, 0, false),
            (r#""labels":"true""#, 0, false),
            (r#""labels":null"#, 3, true),
            (r#""labels":[],"roles":false"#, 3, false),
        ] {
            std::fs::write(&path, format!("{{\"p\":{p},{bad}}}")).unwrap();
            assert_eq!(store.test_settings().roles, on, "{bad}");
        }
    }

    #[test]
    fn the_bell_at_each_roles_level_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let path = dir.path().join("test.json");
        // On at first, and in a settings file from before the setting.
        assert!(TestSettings::default().bell && store.test_settings().bell);
        std::fs::write(&path, r#"{"m":15,"p":3,"beep":false,"roles":false}"#).unwrap();
        let s = store.test_settings();
        assert_eq!(
            (s.p, s.beep, s.roles, s.bell),
            (Prog::POLICE, false, false, true)
        );
        // Off, saved and read back beside the rest, and on again.
        for bell in [false, true, false] {
            store
                .save_test_settings(&TestSettings { bell, ..s.clone() }, Pending::default())
                .unwrap();
            assert_eq!(store.test_settings(), TestSettings { bell, ..s.clone() });
        }
        let raw: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            (&raw["bell"], &raw["labels"]),
            (&json!(false), &json!(false))
        );
        // What isn't true or false is on.
        for bad in [r#""bell":0"#, r#""bell":"false""#, r#""bell":null"#] {
            std::fs::write(&path, format!("{{{bad}}}")).unwrap();
            assert!(store.test_settings().bell, "{bad}");
        }
    }

    #[test]
    fn rounder_test_buttons_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let path = dir.path().join("test.json");
        // On at first, in a settings file from before it, and for what
        // isn't true or false.
        assert!(store.test_settings().round);
        for text in [r#"{"m":15}"#, r#"{"round":0}"#, r#"{"round":null}"#] {
            std::fs::write(&path, text).unwrap();
            assert!(store.test_settings().round, "{text}");
        }
        for round in [false, true] {
            let s = TestSettings {
                round,
                ..TestSettings::default()
            };
            store.save_test_settings(&s, Pending::default()).unwrap();
            assert_eq!(store.test_settings(), s);
        }
    }

    #[test]
    fn what_is_said_at_each_new_level_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let path = dir.path().join("test.json");
        // All on at first, and in a settings file from before the setting.
        let all = Say::default();
        assert!(all.level && all.speed && all.bpm && all.role && all.any());
        assert_eq!(store.test_settings().say, all);
        std::fs::write(&path, r#"{"m":15,"p":3,"beep":false,"bell":false}"#).unwrap();
        let s = store.test_settings();
        assert_eq!(
            (s.p, s.beep, s.bell, s.say),
            (Prog::POLICE, false, false, all)
        );
        // Each off on its own, all off, and back on: saved and read back
        // beside the rest.
        let off = Say {
            level: false,
            speed: false,
            bpm: false,
            role: false,
            coach: false,
        };
        assert!(!off.any());
        for say in [
            Say {
                level: false,
                ..all
            },
            Say {
                speed: false,
                ..all
            },
            Say { bpm: false, ..all },
            Say { role: false, ..all },
            Say { role: true, ..off },
            Say { coach: true, ..off },
            off,
            all,
        ] {
            store
                .save_test_settings(&TestSettings { say, ..s.clone() }, Pending::default())
                .unwrap();
            assert_eq!(store.test_settings(), TestSettings { say, ..s.clone() });
        }
        store
            .save_test_settings(
                &TestSettings {
                    say: off,
                    ..s.clone()
                },
                Pending::default(),
            )
            .unwrap();
        let raw: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            (&raw["say"], &raw["bell"]),
            (
                &json!({"level": false, "speed": false, "bpm": false, "role": false, "coach": false}),
                &json!(false)
            )
        );
        // A part that isn't true or false is on; the others as they are.
        for (bad, want) in [
            (
                r#""say":{"level":0,"speed":false,"bpm":false,"role":false,"coach":false}"#,
                Say { level: true, ..off },
            ),
            (
                r#""say":{"speed":"false","bpm":false}"#,
                Say { bpm: false, ..all },
            ),
            (
                r#""say":{"level":false,"speed":false,"bpm":null,"role":false,"coach":false}"#,
                Say { bpm: true, ..off },
            ),
            // A file from before Say each role reached: on.
            (
                r#""say":{"level":false,"speed":false,"bpm":false,"coach":false}"#,
                Say { role: true, ..off },
            ),
            (r#""say":{"role":"no"}"#, all),
            (r#""say":7"#, all),
            (r#""say":null"#, all),
        ] {
            std::fs::write(&path, format!("{{{bad}}}")).unwrap();
            assert_eq!(store.test_settings().say, want, "{bad}");
        }
    }

    #[test]
    fn a_score_edited_on_another_phone_isnt_put_back_by_the_watch() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let e = entry(A, 1_000, 20, 1080);
        let edit = Score {
            level: 8,
            shuttle: 1,
        };
        store.add_synced(&e, Some(edit), "", None).unwrap();
        // It goes to the watch, whose history has the recorded score still.
        assert_eq!(store.pending_edits().len(), 1);
        let hist = |of: &str| Hist::of(of.as_bytes());
        store
            .merge_history_edited(&[(e.clone(), None)], hist("1"), None)
            .unwrap();
        assert_eq!(store.result(&e.f).unwrap().edit(), Some(edit));
        store
            .merge_history_edited(&[(e.clone(), Some(edit))], hist("2"), None)
            .unwrap();
        assert_eq!(store.result(&e.f).unwrap().edit(), Some(edit));
        assert!(store.pending_edits().is_empty());
    }
}
