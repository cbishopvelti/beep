//! Installing or updating Beep Test on the watch from the phone, so the
//! watch never needs a computer's App Loader (ported from blink's
//! `watch_app.rs`).
//!
//! **What's sent.** Beep has no server: the app carries the watch app of
//! the same commit, `src/watch-app.json`, which `npm run watch-app` writes
//! from the repo's watch files (`tools/install.js` `installJson`) and the
//! emulator tests check is up to date. It's `{id, version, code}`: `code` is
//! console lines, which go the way every other line goes
//! (`crate::platform::send_line`: through Gadgetbridge's
//! `com.banglejs.uart.tx`, or the direct link), all of a send in one call so
//! Gadgetbridge keeps them in order with the watch's flow control. The code
//! brings its own installer, so it works on a watch with any earlier Beep
//! Test (none of which has the sync module) or none at all.
//!
//! **How it gets there.** Bluetooth loses bytes now and then, and the update
//! is ~50 kB, so the code is a set-up line, base64 pieces (each with its
//! CRC, written to one spare file, `beeptest.upd`) and a last line that
//! installs only if every piece arrived. The watch answers `updated`
//! ([`crate::link::Updated`]): installed (`ok`), the lines to send again
//! (`resend`), which [`Updater`] sends with the last line, up to
//! [`MAX_TRIES`] sends in all, or why it won't (`why`: a test is running,
//! or Storage is too full). A watch that says nothing at all (the set-up
//! line was lost or damaged, which it checks with its own CRC, or a lost
//! byte left the console waiting for a closing bracket) gets [`CLEAR`] and
//! the whole update again, up to [`SILENT_TRIES`] sends if it has never
//! answered (nothing is listening). The page can stop it
//! ([`Updater::stop`]). A watch left waiting deletes the spare file and
//! keeps what it had: it is never left half-installed.
//!
//! **Where it runs.** [`Updater`] is pure (it takes the time, and returns
//! what to send), like the sync engine. `crate::platform` holds the
//! process's one, beside the engine and under its lock, so an update's
//! lines and a sync's never interleave: while an update is on its way, the
//! sync's own lines aren't sent, and a sync goes once it ends. The watch's
//! answer comes like any event (on `WatchReceiver`'s thread through
//! Gadgetbridge, or the direct link's), but the waits run on
//! [`crate::sync::Input::Tick`], which only comes while the app is open:
//! an update needs the app open until it's done.

use crate::link::Updated;
use std::cmp::Ordering;
use std::sync::OnceLock;

/// The update this app carries (`npm run watch-app` writes it).
const WATCH_APP: &str = include_str!("watch-app.json");

/// Ctrl-C on its own: the watch's console drops anything half typed, such
/// as a line that lost its closing bracket on the way and is waiting for it
/// (which would swallow the update). It goes in a send of its own: the
/// console drops the bytes that arrive with a Ctrl-C.
pub const CLEAR: &str = " \u{3}";
/// How many times an update is sent (all of it, or the lines the watch asks
/// for again) before the page says it failed.
pub const MAX_TRIES: u32 = 8;
/// How many times all of it goes to a watch that has said nothing about it
/// at all before the page says it didn't answer: nothing is listening
/// (Gadgetbridge with "Allow Intents" off, or not connected to it, or the
/// direct link down), which [`MAX_TRIES`] sends would take a quarter of an
/// hour to say, with the sync held back. A watch that has answered once
/// gets them all.
pub const SILENT_TRIES: u32 = 2;
/// How long after [`CLEAR`] the update goes, ms.
pub const CLEAR_MS: i64 = 1000;
/// How long after the watch says the update didn't arrive whole (it reloads
/// 4 s later) it goes again, ms.
pub const AGAIN_MS: i64 = 6000;
/// How long after the watch says it's installed the phone syncs, ms: the
/// watch reloads, rebuilding its boot code, before it can answer (it also
/// says `state` by itself once it's up).
pub const SYNC_MS: i64 = 6000;

/// How long the watch gets to answer `bytes` of update, ms: Gadgetbridge
/// gets a few kB a second through, and the watch writes them to flash as
/// they come (blink's).
pub fn answer_ms(bytes: usize) -> i64 {
    (30 + bytes as i64 / 400) * 1000
}

/// An update: the version, and its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    pub version: String,
    /// The code's lines, each with its `\n`. The watch numbers them from 0.
    pub lines: Vec<String>,
}

impl Payload {
    /// Reads `src/watch-app.json` (`{id, version, code}`). None unless the
    /// version is there and the code is ASCII (Gadgetbridge sends lines as
    /// ISO-8859-1), ends with a newline and has at least two lines.
    pub fn parse(json: &str) -> Option<Payload> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        let version = v["version"].as_str()?.to_string();
        let code = v["code"].as_str()?;
        if version.is_empty() || !code.is_ascii() || !code.ends_with('\n') {
            return None;
        }
        let lines: Vec<String> = code.split_inclusive('\n').map(str::to_string).collect();
        (lines.len() >= 2).then_some(Payload { version, lines })
    }

    /// All of it.
    pub fn text(&self) -> String {
        self.lines.concat()
    }

    /// Its size, bytes.
    pub fn len(&self) -> usize {
        self.lines.iter().map(String::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The lines numbered in `resend` (the watch's answer), then the last
    /// line, which checks them and installs. Numbers past the pieces (the
    /// set-up line, 0, included: it would start the update again) and
    /// repeats are left out; None when that leaves none (an answer to
    /// another update's code).
    pub fn resend_text(&self, resend: &[usize]) -> Option<String> {
        let last = self.lines.len().checked_sub(1)?;
        let mut picked: Vec<usize> = resend
            .iter()
            .copied()
            .filter(|&n| n > 0 && n < last)
            .collect();
        picked.sort_unstable();
        picked.dedup();
        if picked.is_empty() {
            return None;
        }
        picked.push(last);
        Some(picked.into_iter().map(|n| self.lines[n].as_str()).collect())
    }
}

/// When the watch app this app carries was made, Unix seconds (0 when the
/// build couldn't say): `build.rs`'s `BEEP_WATCH_APP_BUILT`.
pub fn built() -> i64 {
    env!("BEEP_WATCH_APP_BUILT").parse().unwrap_or(0)
}

/// When watch app `version` was made, Unix seconds: this app's own from
/// [`built`], any other this repository has carried from `build.rs`'s
/// `BEEP_WATCH_APP_HISTORY`. None for one it never carried (a build from
/// the App Loader, say) or when the build couldn't say.
pub fn built_of(version: &str) -> Option<i64> {
    if carried().is_some_and(|ours| same(version, &ours.version)) && built() > 0 {
        return Some(built());
    }
    history(env!("BEEP_WATCH_APP_HISTORY"), version)
}

/// `version`'s time in a `0.0.23=1797503456,…` history: the latest of any
/// that are the same version ([`same`]).
fn history(list: &str, version: &str) -> Option<i64> {
    list.split(',')
        .filter_map(|e| e.split_once('='))
        .filter(|(v, _)| same(v, version))
        .filter_map(|(_, t)| t.parse::<i64>().ok())
        .max()
}

/// The update this app carries; None only if `src/watch-app.json` were
/// broken (a test checks it isn't).
pub fn carried() -> Option<&'static Payload> {
    static PAYLOAD: OnceLock<Option<Payload>> = OnceLock::new();
    PAYLOAD.get_or_init(|| Payload::parse(WATCH_APP)).as_ref()
}

/// A watch app version's numbers, major.minor.patch (and any parts the
/// App Loader adds after them: `0.0.6.42` is main's build 42), or None
/// when it isn't a version at all ("", junk). Versions used to be written
/// with two parts (`0.05`); one of those reads as `0.0.5`, as does one with
/// the App Loader's build after it (`0.05.42` is `0.0.5.42`): two parts, or
/// a second part with a leading zero, are the old style.
pub fn parse(v: &str) -> Option<Vec<u64>> {
    let text: Vec<&str> = v.split('.').collect();
    if text
        .iter()
        .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let mut parts = text
        .iter()
        .map(|p| p.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    if parts.len() == 2
        || text
            .get(1)
            .is_some_and(|p| p.len() > 1 && p.starts_with('0'))
    {
        parts.insert(1, 0);
    }
    Some(parts)
}

/// A version as the pages write it, in the new form (`0.05` shows as
/// `0.0.5`); one that isn't a version, as it is.
pub fn shown(v: &str) -> String {
    parse(v).map_or_else(
        || v.to_string(),
        |p| p.iter().map(u64::to_string).collect::<Vec<_>>().join("."),
    )
}

/// Compares two versions ([`parse`]) a number at a time, a missing one
/// counting as 0 (`0.0.10` is after `0.0.9`, `0.1.0` after `0.0.9`, and
/// `0.05` is `0.0.5`). None when either isn't a version.
pub fn compare(a: &str, b: &str) -> Option<Ordering> {
    let (a, b) = (parse(a)?, parse(b)?);
    let at = |v: &[u64], i: usize| v.get(i).copied().unwrap_or(0);
    Some(
        (0..a.len().max(b.len()))
            .map(|i| at(&a, i).cmp(&at(&b, i)))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal),
    )
}

/// Whether version `a` is after `b` ([`compare`]). A version is after one
/// that isn't known ("", junk); one that isn't known is after nothing.
pub fn newer(a: &str, b: &str) -> bool {
    match (parse(a).is_some(), parse(b).is_some()) {
        (true, false) => true,
        _ => compare(a, b) == Some(Ordering::Greater),
    }
}

/// Whether `a` and `b` are the same version (`0.05` and `0.0.5` are).
pub fn same(a: &str, b: &str) -> bool {
    compare(a, b) == Some(Ordering::Equal)
}

/// Why an update didn't install. The watch kept what it had each time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// A test is running on the watch (`why` `test`).
    TestRunning,
    /// Storage hasn't room for the spare file and the copies (`why`
    /// `storage`).
    Storage,
    /// The watch didn't answer, after this many sends.
    NoAnswer { tries: u32 },
    /// Some of it kept going missing, after this many sends.
    NotWhole { tries: u32 },
    /// Stopped from the page ([`Updater::stop`]).
    Stopped,
    /// The watch said no for a reason this app doesn't know.
    Refused(String),
}

/// How the update is going, for the pages.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Update {
    /// None since the app started.
    #[default]
    None,
    /// On its way: `tries` sends so far (counting the one about to go;
    /// past 1 with `missing` 0, it's all going again), `missing` the lines
    /// the watch asked for again (0 for a whole send).
    Sending {
        version: String,
        tries: u32,
        missing: usize,
    },
    /// The watch says it's installed.
    Installed { version: String },
    Failed {
        version: String,
        /// The version the watch had said it had when it started (None:
        /// not known): the pages say it's over once the watch has this
        /// version after all, unless it had it already.
        had: Option<String>,
        why: Failure,
    },
}

impl Update {
    /// Whether one is on its way.
    pub fn in_flight(&self) -> bool {
        matches!(self, Update::Sending { .. })
    }

    /// What the pages say: "Sending 0.0.6 to the watch...", "Sending 3 lines
    /// again (try 2 of 8)...", "Installed 0.0.6", or why it didn't install.
    pub fn words(&self) -> String {
        match self {
            Update::None => String::new(),
            Update::Sending {
                version,
                tries: 1,
                missing: 0,
                ..
            } => format!("Sending {} to the watch...", shown(version)),
            Update::Sending {
                tries, missing: 0, ..
            } => format!("Sending it all again (try {tries} of {MAX_TRIES})..."),
            Update::Sending { tries, missing, .. } => format!(
                "Sending {missing} line{} again (try {tries} of {MAX_TRIES})...",
                if *missing == 1 { "" } else { "s" }
            ),
            Update::Installed { version } => format!("Installed {}", shown(version)),
            Update::Failed { version, why, .. } => match why {
                Failure::TestRunning => {
                    format!(
                        "Not installed: a test is running on the watch. Send {} once it ends.",
                        shown(version)
                    )
                }
                Failure::Storage => {
                    "Not installed: the watch hasn't the room for it. Delete an app \
                                     or two on the watch, then try again."
                        .into()
                }
                Failure::NoAnswer { tries } => format!(
                    "The watch didn't answer after {tries} tries, so it kept the Beep Test it had. \
                     Is it connected?"
                ),
                Failure::NotWhole { tries } => format!(
                    "{} didn't reach the watch whole after {tries} tries, so it kept the \
                     Beep Test it had. Is it close to the phone? Try again.",
                    shown(version)
                ),
                Failure::Refused(why) => {
                    format!("The watch didn't take it ({why}), so it kept the Beep Test it had.")
                }
                Failure::Stopped => "Stopped. Unless the watch had all of it already, it \
                                     keeps the Beep Test it had."
                    .into(),
            },
        }
    }
}

/// What [`Updater`] says to do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Output {
    /// Texts for the watch, in order, each in one send (a text is one or
    /// more lines, or [`CLEAR`]).
    pub texts: Vec<String>,
    /// The update is over: sync now.
    pub sync: bool,
}

/// Where a send is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// No update on its way.
    Idle,
    /// [`CLEAR`] goes `ms` after `since`.
    Clear { since: i64, ms: i64 },
    /// All of it goes `ms` after `since`.
    Send { since: i64, ms: i64 },
    /// Sent at `since`; the watch has `ms` to answer.
    Wait { since: i64, ms: i64 },
}

/// The phone's side of an update, from [`Updater::start`] to the watch's
/// last answer: what to send when, given the time (Unix ms). See the
/// module's docs.
#[derive(Debug)]
pub struct Updater {
    payload: Payload,
    update: Update,
    phase: Phase,
    /// Sends so far (all of it, or the lines asked for again).
    tries: u32,
    /// Whether the watch has answered this update at all.
    heard: bool,
    /// Which version the watch had said it had when it started.
    had: Option<String>,
    /// When to sync after it ended, ms.
    sync_at: Option<i64>,
}

impl Updater {
    pub fn new(payload: Payload) -> Updater {
        Updater {
            payload,
            update: Update::None,
            phase: Phase::Idle,
            tries: 0,
            heard: false,
            had: None,
            sync_at: None,
        }
    }

    /// The update it sends.
    pub fn payload(&self) -> &Payload {
        &self.payload
    }

    /// How it's going.
    pub fn status(&self) -> &Update {
        &self.update
    }

    /// Whether one is on its way (the sync's lines wait).
    pub fn in_flight(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// Starts sending the update: [`CLEAR`] now, the rest a moment later
    /// ([`Updater::tick`]), to a watch that says it has `had` (None: not
    /// known). Nothing while one is on its way.
    pub fn start(&mut self, now_ms: i64, had: Option<&str>) -> Output {
        if self.in_flight() {
            return Output::default();
        }
        self.tries = 0;
        self.heard = false;
        self.had = had.map(str::to_string);
        self.sync_at = None;
        self.phase = Phase::Clear {
            since: now_ms,
            ms: 0,
        };
        self.sending(1, 0);
        self.tick(now_ms)
    }

    /// About a second has gone by: the next step, if it's due. A wait that
    /// started after `now_ms` (the clock was set back) starts now.
    pub fn tick(&mut self, now_ms: i64) -> Output {
        let mut out = Output::default();
        match &mut self.phase {
            Phase::Idle => {
                if self.sync_at.is_some_and(|at| now_ms >= at) {
                    self.sync_at = None;
                    out.sync = true;
                }
                return out;
            }
            Phase::Clear { since, .. } | Phase::Send { since, .. } | Phase::Wait { since, .. } => {
                *since = (*since).min(now_ms);
            }
        }
        match self.phase.clone() {
            Phase::Clear { since, ms } if now_ms - since >= ms => {
                out.texts.push(CLEAR.to_string());
                self.phase = Phase::Send {
                    since: now_ms,
                    ms: CLEAR_MS,
                };
            }
            Phase::Send { since, ms } if now_ms - since >= ms => {
                let text = self.payload.text();
                self.tries += 1;
                log::info!(
                    "watch app: sending {} ({} bytes, try {})",
                    self.payload.version,
                    text.len(),
                    self.tries
                );
                self.phase = Phase::Wait {
                    since: now_ms,
                    ms: answer_ms(text.len()),
                };
                self.sending(self.tries, 0);
                out.texts.push(text);
            }
            Phase::Wait { since, ms } if now_ms - since >= ms => {
                if self.tries >= MAX_TRIES || (!self.heard && self.tries >= SILENT_TRIES) {
                    log::warn!("watch app: no answer after {} tries", self.tries);
                    self.fail(Failure::NoAnswer { tries: self.tries }, &mut out);
                } else {
                    log::warn!("watch app: no answer (try {}): all of it again", self.tries);
                    self.phase = Phase::Clear {
                        since: now_ms,
                        ms: 0,
                    };
                    self.sending(self.tries + 1, 0);
                    return self.tick(now_ms);
                }
            }
            _ => {}
        }
        out
    }

    /// The watch's `updated`. Only an answer about this update's version
    /// while it's on its way counts; any other is logged and dropped.
    pub fn answer(&mut self, u: &Updated, now_ms: i64) -> Output {
        let mut out = Output::default();
        if u.version != self.payload.version || !self.in_flight() {
            log::info!(
                "watch app: an answer about {} (ok={}) with {} on its way: ignored",
                u.version,
                u.ok,
                if self.in_flight() {
                    self.payload.version.as_str()
                } else {
                    "none"
                }
            );
            return out;
        }
        self.heard = true;
        log::info!(
            "watch app: the watch says {} ok={} resend={:?} why={:?}",
            u.version,
            u.ok,
            u.resend,
            u.why
        );
        if u.ok {
            self.phase = Phase::Idle;
            self.update = Update::Installed {
                version: self.payload.version.clone(),
            };
            self.sync_at = Some(now_ms + SYNC_MS);
            return out;
        }
        match u.why.as_str() {
            "" => {}
            "test" => {
                self.fail(Failure::TestRunning, &mut out);
                return out;
            }
            "storage" => {
                self.fail(Failure::Storage, &mut out);
                return out;
            }
            other => {
                self.fail(Failure::Refused(other.to_string()), &mut out);
                return out;
            }
        }
        // Lines went missing: only an answer to what was sent (not while
        // it's all about to go again) asks for them.
        if !matches!(self.phase, Phase::Wait { .. }) {
            return out;
        }
        if self.tries >= MAX_TRIES {
            self.fail(Failure::NotWhole { tries: self.tries }, &mut out);
            return out;
        }
        match self.payload.resend_text(&u.resend) {
            Some(text) => {
                let missing = text.matches('\n').count() - 1;
                self.tries += 1;
                log::info!(
                    "watch app: sending {missing} lines again (try {})",
                    self.tries
                );
                self.phase = Phase::Wait {
                    since: now_ms,
                    ms: answer_ms(text.len()),
                };
                self.sending(self.tries, missing);
                out.texts.push(text);
            }
            None => {
                // Every piece came but the whole didn't check out (or the
                // lines it names aren't this update's): all of it again,
                // once the watch has reloaded.
                self.phase = Phase::Clear {
                    since: now_ms,
                    ms: if u.resend.is_empty() { AGAIN_MS } else { 0 },
                };
                self.sending(self.tries + 1, 0);
            }
        }
        out
    }

    /// Stops the update on its way (the page's Stop): nothing more is sent,
    /// and the sync goes again. A watch that had all of it may still
    /// install it; one waiting for more deletes the spare file and keeps
    /// what it had. Nothing when none is on its way.
    pub fn stop(&mut self) -> Output {
        let mut out = Output::default();
        if self.in_flight() {
            log::info!("watch app: stopped after {} tries", self.tries);
            self.fail(Failure::Stopped, &mut out);
        }
        out
    }

    /// On its way: send `tries` (counting from 1), with `missing` lines.
    fn sending(&mut self, tries: u32, missing: usize) {
        self.update = Update::Sending {
            version: self.payload.version.clone(),
            tries,
            missing,
        };
    }

    /// It's over without installing: say why, and sync now (the watch has
    /// what it had).
    fn fail(&mut self, why: Failure, out: &mut Output) {
        self.phase = Phase::Idle;
        self.update = Update::Failed {
            version: self.payload.version.clone(),
            had: self.had.clone(),
            why,
        };
        self.sync_at = None;
        out.sync = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As tools/install.js lays it out: the set-up, three pieces, the end.
    fn payload() -> Payload {
        Payload::parse(
            r#"{"id":"beeptest","version":"0.0.6","code":"\u0010(setup)\n\u0010BU.p=\"0 a QQ==\"\n\u0010BU.p=\"1 b Qg==\"\n\u0010BU.p=\"2 c Qw==\"\n\u0010BU.e=1\n"}"#,
        )
        .unwrap()
    }

    fn answer(ok: bool, version: &str, resend: &[usize], why: &str) -> Updated {
        Updated {
            ok,
            version: version.into(),
            resend: resend.to_vec(),
            why: why.into(),
        }
    }

    fn texts(o: &Output) -> Vec<&str> {
        o.texts.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_version_is_dated_from_the_history() {
        let list = "0.0.22=100,0.0.23=300,0.0.5=50,0.0.23=200";
        assert_eq!(history(list, "0.0.23"), Some(300));
        assert_eq!(history(list, "0.05"), Some(50));
        assert_eq!(history(list, "0.0.9"), None);
        assert_eq!(history("", "0.0.23"), None);
        // This app's own, from BEEP_WATCH_APP_BUILT.
        let ours = &carried().unwrap().version;
        assert_eq!(built_of(ours), Some(built()));
    }

    #[test]
    fn the_carried_update_is_the_watch_apps() {
        let p = carried().expect("src/watch-app.json reads");
        let meta: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../metadata.json"))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            p.version, meta["version"],
            "src/watch-app.json is metadata.json's version (npm run watch-app)"
        );
        assert!(p.lines.iter().all(|l| l.starts_with('\u{10}')), "echo off");
        assert_eq!(p.lines.last().map(String::as_str), Some("\u{10}BU.e=1\n"));
        assert!(
            p.lines[1].starts_with("\u{10}BU.p=\"0 "),
            "piece 0 is line 1"
        );
        assert!(p.len() > 10_000 && p.len() < 100_000, "{} bytes", p.len());
    }

    #[test]
    fn reads_an_update_and_refuses_a_broken_one() {
        let p = payload();
        assert_eq!(p.version, "0.0.6");
        assert_eq!(p.lines.len(), 5);
        assert_eq!(p.text().len(), p.len());
        for bad in [
            r#"{"version":"0.0.6"}"#,
            r#"{"version":"","code":"a\nb\n"}"#,
            r#"{"version":"1","code":"a\nb"}"#,
            r#"{"version":"1","code":"a\n"}"#,
            r#"{"version":"1","code":"café\nb\n"}"#,
            "not json",
        ] {
            assert_eq!(Payload::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn picks_the_lines_the_watch_asks_for_again() {
        let p = payload();
        assert_eq!(
            p.resend_text(&[3, 1]).as_deref(),
            Some("\u{10}BU.p=\"0 a QQ==\"\n\u{10}BU.p=\"2 c Qw==\"\n\u{10}BU.e=1\n")
        );
        // The set-up and the end are never sent this way, nor numbers past
        // them; with nothing left, None.
        assert_eq!(
            p.resend_text(&[0, 2, 2, 4, 9]).as_deref(),
            Some("\u{10}BU.p=\"1 b Qg==\"\n\u{10}BU.e=1\n")
        );
        assert_eq!(p.resend_text(&[]), None);
        assert_eq!(p.resend_text(&[0, 4, 99]), None);
    }

    #[test]
    fn gives_a_big_update_longer_to_arrive() {
        assert_eq!(answer_ms(0), 30_000);
        assert_eq!(answer_ms(33_000), 112_000);
        assert!(CLEAR.contains('\u{3}') && CLEAR.len() == 2);
    }

    #[test]
    fn compares_versions_part_by_part() {
        // The old style (two parts) reads as 0.0.x.
        assert!(newer("0.0.6", "0.05"), "a watch on 0.05 is offered 0.0.6");
        assert_eq!(compare("0.05", "0.0.6"), Some(Ordering::Less));
        assert!(same("0.0.5", "0.05"));
        assert!(same("0.03", "0.0.3"));
        assert!(same("0.5", "0.0.5"));
        assert_eq!(compare("0.0.6", "0.0.10"), Some(Ordering::Less));
        assert_eq!(compare("0.0.9", "0.1.0"), Some(Ordering::Less));
        assert_eq!(compare("0.10", "0.0.9"), Some(Ordering::Greater));
        // Edited scores came with 0.0.11: a watch on 0.0.10 is offered it,
        // and one on it says edit "1".
        assert_eq!(compare("0.0.10", "0.0.11"), Some(Ordering::Less));
        assert!(newer("0.0.11", "0.0.10"));
        assert!(newer("0.0.11", "0.0.9.40"));
        assert!(!newer("0.0.10.40", "0.0.11"));
        assert!(newer("0.0.5", "0.03"));
        assert!(!newer("0.0.5", "0.0.5"));
        assert!(!newer("0.03", "0.0.5"));
        assert!(newer("1.0.0", "0.99.99"));
        assert!(same("0.0.6", "0.0.6.0"));
        // The App Loader's builds: main's 0.0.6.42, a preview's 0.0.6.42.3;
        // an old one's 0.05.42 is 0.0.5.42.
        assert!(newer("0.0.6.42", "0.0.6"));
        assert!(newer("0.0.6.42.3", "0.0.6.42"));
        assert!(newer("0.0.6", "0.05.42"));
        assert!(newer("0.0.6", "0.04.40"));
        assert_eq!(parse("0.05.42"), Some(vec![0, 0, 5, 42]));
        // Junk and "" are not known: not before, after or the same as any.
        for junk in [
            "", "x", "0.x", "0..6", ".0.6", "0.0.6.", " 0.0.6", "0.0.6\n", "-1.0.0",
        ] {
            assert_eq!(parse(junk), None, "{junk:?}");
            assert_eq!(compare(junk, "0.0.6"), None, "{junk:?}");
            assert_eq!(compare("0.0.6", junk), None, "{junk:?}");
            assert!(!same(junk, junk), "{junk:?}");
            assert!(!newer(junk, "0.0.6"), "{junk:?}");
            assert!(
                newer("0.0.6", junk),
                "{junk:?}: a known version is after it"
            );
        }
        assert_eq!(compare("", ""), None);
        assert!(!newer("", ""));
        assert!(newer("0.0.6.10", "0.0.6.9"));
    }

    #[test]
    fn shows_old_style_versions_in_the_new_form() {
        assert_eq!(shown("0.05"), "0.0.5");
        assert_eq!(shown("0.03"), "0.0.3");
        assert_eq!(shown("0.0.6"), "0.0.6");
        assert_eq!(shown("0.10"), "0.0.10");
        assert_eq!(shown("0.05.42"), "0.0.5.42");
        assert_eq!(shown("0.0.6.42.3"), "0.0.6.42.3");
        assert_eq!(shown("junk"), "junk");
        assert_eq!(shown(""), "");
    }

    #[test]
    fn the_first_send_clears_the_console_then_sends_it_all() {
        let mut u = Updater::new(payload());
        let o = u.start(1000, None);
        assert_eq!(texts(&o), [CLEAR]);
        assert!(u.in_flight());
        assert_eq!(u.status().words(), "Sending 0.0.6 to the watch...");
        // A second press does nothing.
        assert_eq!(u.start(1100, None), Output::default());
        // Not yet.
        assert_eq!(u.tick(1500), Output::default());
        let o = u.tick(2000);
        assert_eq!(texts(&o), [payload().text().as_str()]);
        assert_eq!(
            u.status(),
            &Update::Sending {
                version: "0.0.6".into(),
                tries: 1,
                missing: 0,
            }
        );
        // Waiting for the answer.
        assert_eq!(
            u.tick(2000 + answer_ms(payload().len()) - 1),
            Output::default()
        );
    }

    #[test]
    fn installed_then_a_sync() {
        let mut u = Updater::new(payload());
        u.start(0, None);
        u.tick(1000);
        let o = u.answer(&answer(true, "0.0.6", &[], ""), 5000);
        assert_eq!(o, Output::default());
        assert!(!u.in_flight());
        assert_eq!(
            u.status(),
            &Update::Installed {
                version: "0.0.6".into()
            }
        );
        assert_eq!(u.status().words(), "Installed 0.0.6");
        // The sync waits for the watch to reload.
        assert!(!u.tick(5000 + SYNC_MS - 1).sync);
        assert!(u.tick(5000 + SYNC_MS).sync);
        assert!(!u.tick(5000 + SYNC_MS + 1000).sync, "once");
        // It can go again.
        assert_eq!(texts(&u.start(20_000, None)), [CLEAR]);
    }

    #[test]
    fn the_lines_asked_for_go_again_with_the_end() {
        let mut u = Updater::new(payload());
        u.start(0, None);
        u.tick(1000);
        let o = u.answer(&answer(false, "0.0.6", &[1, 3], ""), 5000);
        assert_eq!(
            texts(&o),
            ["\u{10}BU.p=\"0 a QQ==\"\n\u{10}BU.p=\"2 c Qw==\"\n\u{10}BU.e=1\n"]
        );
        assert_eq!(u.status().words(), "Sending 2 lines again (try 2 of 8)...");
        let o = u.answer(&answer(false, "0.0.6", &[3], ""), 6000);
        assert_eq!(texts(&o), ["\u{10}BU.p=\"2 c Qw==\"\n\u{10}BU.e=1\n"]);
        assert_eq!(u.status().words(), "Sending 1 line again (try 3 of 8)...");
        u.answer(&answer(true, "0.0.6", &[], ""), 7000);
        assert_eq!(u.status().words(), "Installed 0.0.6");
    }

    #[test]
    fn no_answer_clears_and_sends_it_all_again() {
        let mut u = Updater::new(payload());
        u.start(0, None);
        u.tick(1000);
        let wait = answer_ms(payload().len());
        let o = u.tick(1000 + wait);
        assert_eq!(texts(&o), [CLEAR]);
        assert_eq!(u.status().words(), "Sending it all again (try 2 of 8)...");
        let o = u.tick(2000 + wait);
        assert_eq!(texts(&o), [payload().text().as_str()]);
        assert_eq!(
            u.status(),
            &Update::Sending {
                version: "0.0.6".into(),
                tries: 2,
                missing: 0,
            }
        );
        // A late answer to the first send while it's about to go again:
        // asked-for lines aren't sent (all of it is going), installed is.
        let mut v = Updater::new(payload());
        v.start(0, None);
        v.tick(1000);
        v.tick(1000 + wait);
        assert_eq!(
            v.answer(&answer(false, "0.0.6", &[2], ""), 1000 + wait),
            Output::default()
        );
        v.answer(&answer(true, "0.0.6", &[], ""), 1500 + wait);
        assert_eq!(v.status().words(), "Installed 0.0.6");
    }

    /// Ticks a second at a time from `now` until it's over; the whole
    /// sends, and when it ended.
    fn run_out(u: &mut Updater, mut now: i64) -> (usize, i64) {
        let mut sends = 0;
        while u.in_flight() {
            now += 1000;
            let o = u.tick(now);
            sends += o.texts.iter().filter(|t| t.as_str() != CLEAR).count();
            assert!(now < 10_000_000);
        }
        (sends, now)
    }

    #[test]
    fn a_watch_that_never_answers_gets_it_twice_not_eight_times() {
        // Nothing listening (Allow Intents off, say): two whole sends, then
        // it says so, in under 4 minutes rather than a quarter of an hour.
        let mut u = Updater::new(payload());
        u.start(0, None);
        let (sends, ended) = run_out(&mut u, 0);
        assert_eq!(sends, SILENT_TRIES as usize);
        assert!(
            ended <= i64::from(SILENT_TRIES) * (answer_ms(payload().len()) + CLEAR_MS) + 1000,
            "{ended} ms"
        );
        assert_eq!(
            u.status(),
            &Update::Failed {
                version: "0.0.6".into(),
                had: None,
                why: Failure::NoAnswer { tries: 2 }
            }
        );
        assert!(u.status().words().contains("didn't answer after 2 tries"));
        // Started again, it's silent twice again (heard is this update's).
        u.start(ended, None);
        assert_eq!(run_out(&mut u, ended).0, SILENT_TRIES as usize);
    }

    #[test]
    fn gives_up_after_the_tries() {
        // A watch that answered once, then nothing: all the tries.
        let mut u = Updater::new(payload());
        u.start(0, None);
        u.tick(1000);
        u.answer(&answer(false, "0.0.6", &[2], ""), 2000);
        let (sends, _) = run_out(&mut u, 2000);
        assert_eq!(
            sends + 2,
            MAX_TRIES as usize,
            "the first, the resend, then whole ones"
        );
        assert_eq!(
            u.status(),
            &Update::Failed {
                version: "0.0.6".into(),
                had: None,
                why: Failure::NoAnswer { tries: MAX_TRIES }
            }
        );
        assert!(u.status().words().contains("didn't answer after 8 tries"));
        // Lines missing every time.
        let mut u = Updater::new(payload());
        u.start(0, None);
        u.tick(1000);
        let mut tries = 1;
        loop {
            let o = u.answer(&answer(false, "0.0.6", &[2], ""), 2000 + i64::from(tries));
            if !u.in_flight() {
                assert!(o.sync, "a sync once it's over");
                break;
            }
            assert_eq!(o.texts.len(), 1);
            tries += 1;
        }
        assert_eq!(tries, MAX_TRIES);
        assert_eq!(
            u.status(),
            &Update::Failed {
                version: "0.0.6".into(),
                had: None,
                why: Failure::NotWhole { tries: MAX_TRIES }
            }
        );
        assert!(
            u.status()
                .words()
                .contains("didn't reach the watch whole after 8 tries")
        );
    }

    #[test]
    fn a_watch_that_says_no_keeps_what_it_has() {
        for (why, failure, words) in [
            (
                "test",
                Failure::TestRunning,
                "a test is running on the watch",
            ),
            ("storage", Failure::Storage, "hasn't the room"),
            ("later", Failure::Refused("later".into()), "(later)"),
        ] {
            let mut u = Updater::new(payload());
            u.start(0, None);
            u.tick(1000);
            let o = u.answer(&answer(false, "0.0.6", &[], why), 2000);
            assert_eq!(o.texts, Vec::<String>::new(), "{why}: nothing more sent");
            assert!(o.sync, "{why}: the sync goes on");
            assert!(!u.in_flight());
            assert_eq!(
                u.status(),
                &Update::Failed {
                    version: "0.0.6".into(),
                    had: None,
                    why: failure
                }
            );
            assert!(u.status().words().contains(words), "{}", u.status().words());
            // Nothing more comes of a later tick.
            assert_eq!(u.tick(200_000), Output::default());
        }
    }

    #[test]
    fn a_whole_that_doesnt_check_out_goes_again_once_the_watch_reloads() {
        let mut u = Updater::new(payload());
        u.start(0, None);
        u.tick(1000);
        assert_eq!(
            u.answer(&answer(false, "0.0.6", &[], ""), 5000),
            Output::default()
        );
        assert_eq!(u.tick(5000 + AGAIN_MS - 1), Output::default());
        assert_eq!(texts(&u.tick(5000 + AGAIN_MS)), [CLEAR]);
        assert_eq!(
            texts(&u.tick(5000 + AGAIN_MS + CLEAR_MS)),
            [payload().text().as_str()]
        );
        // Lines it names that aren't this update's: all of it again, now.
        let mut u = Updater::new(payload());
        u.start(0, None);
        u.tick(1000);
        u.answer(&answer(false, "0.0.6", &[40, 41], ""), 5000);
        assert_eq!(texts(&u.tick(5000)), [CLEAR]);
    }

    #[test]
    fn answers_about_another_version_or_none_on_its_way_are_ignored() {
        let mut u = Updater::new(payload());
        // None on its way.
        for a in [
            answer(true, "0.0.6", &[], ""),
            answer(false, "0.0.6", &[1], ""),
            answer(false, "0.0.6", &[], "test"),
        ] {
            assert_eq!(u.answer(&a, 0), Output::default());
            assert_eq!(u.status(), &Update::None);
        }
        // Another version's (an older phone's, an earlier update's code).
        u.start(0, None);
        u.tick(1000);
        for a in [
            answer(true, "0.05", &[], ""),
            answer(false, "0.0.7", &[1], ""),
            answer(false, "0.0.6.1", &[], "test"),
        ] {
            assert_eq!(u.answer(&a, 2000), Output::default());
            assert!(u.in_flight());
        }
        // After it's over, a repeat of the answer changes nothing.
        u.answer(&answer(true, "0.0.6", &[], ""), 3000);
        assert_eq!(
            u.answer(&answer(false, "0.0.6", &[2], ""), 3100),
            Output::default()
        );
        assert_eq!(u.status().words(), "Installed 0.0.6");
    }

    #[test]
    fn stopping_sends_nothing_more_and_lets_the_sync_go() {
        let mut u = Updater::new(payload());
        assert_eq!(u.stop(), Output::default(), "none on its way");
        u.start(0, None);
        u.tick(1000);
        let o = u.stop();
        assert!(o.texts.is_empty() && o.sync);
        assert!(!u.in_flight());
        assert_eq!(
            u.status(),
            &Update::Failed {
                version: "0.0.6".into(),
                had: None,
                why: Failure::Stopped
            }
        );
        assert!(u.status().words().starts_with("Stopped."));
        assert_eq!(u.tick(500_000), Output::default());
        // A late answer changes nothing; it can go again.
        u.answer(&answer(false, "0.0.6", &[2], ""), 3000);
        assert!(!u.in_flight());
        assert_eq!(texts(&u.start(4000, None)), [CLEAR]);
    }

    #[test]
    fn the_clock_set_back_doesnt_stall_it() {
        let mut u = Updater::new(payload());
        u.start(1_000_000, None);
        // Set back an hour: the wait starts again from now, not never.
        let back = 1_000_000 - 3_600_000;
        assert_eq!(u.tick(back), Output::default());
        assert_eq!(texts(&u.tick(back + CLEAR_MS)), [payload().text().as_str()]);
    }
}
