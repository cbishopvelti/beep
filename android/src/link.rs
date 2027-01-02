//! The watch link's wire format, from the phone's side (the watch's side is
//! `sync.js`, which `beeptest.boot.js` hands the phone's messages to;
//! `docs/DEVELOPMENT.md`, "The watch link", has both).
//!
//! **Phone to watch** is a line `\x10GB(<json>)\n` that the watch's console
//! runs: [`sync_line`], [`get_line`], [`set_line`] and [`edit_line`], and for a test run
//! in step with the watch [`live_line`], [`start_line`] and [`stop_line`]. The line is ASCII:
//! Gadgetbridge sends it as ISO-8859-1 bytes, which turns anything past
//! U+00FF into "?", and the watch reads bytes from 0x80 up as the start of
//! UTF-8, so every char outside 0x20..0x7e is written `\uXXXX`
//! ([`json_str`]), which the watch's JavaScript undoes. The keys go in a
//! fixed order, `t` first, then the fields in the order the spec's table
//! gives them, so a line is always the same bytes
//! (`tests/fixtures/phone-lines.txt` at the repo root holds them, and the
//! watch's tests read that file).
//!
//! **Watch to phone** is a Gadgetbridge intent message, which Gadgetbridge
//! turns into a broadcast to `WatchReceiver` with string extras. Over the
//! direct link the phone reads the same message off the console itself
//! ([`extras_from_line`]). Either way it ends up as a map of extras, which
//! [`parse_event`] checks and turns into a [`WatchEvent`]: the sync's
//! `state`, `log`, `logend` and `busy`, and `live` ([`Live`]), what a test
//! on the watch is doing while the phone's Test page shows.
//!
//! The phone's update of the watch app (`crate::watch_app`) sends console
//! lines of its own (from `src/watch-app.json`, not built here), and the
//! watch answers it with an `updated` event ([`Updated`]).
//!
//! The receiver is exported (Gadgetbridge has to reach it), so any app on
//! the phone can send it anything: nothing from the watch is used before
//! [`parse_event`] has checked it, and the names it lets through can't
//! leave the store's `logs/` ([`is_log_name`]).

use crate::tables::{self, Prog};
use std::collections::BTreeMap;
use std::fmt;

/// The phone app's package, which the watch's intents name.
pub const PACKAGE: &str = "com.cbishopvelti.beep";
/// The action of the watch's intents to the phone.
pub const WATCH_ACTION: &str = "com.cbishopvelti.beep.WATCH";
/// Gadgetbridge's broadcast to pass a line to the watch (extra `line`).
pub const GB_ACTION: &str = "com.banglejs.uart.tx";
/// The watch's history of results, a plain file.
pub const HISTORY: &str = "beeptest.json";
/// The longest log the phone takes, bytes.
pub const MAX_LOG: u64 = 4 * 1024 * 1024;
/// The longest history the phone takes, bytes.
pub const MAX_HISTORY: u64 = 64 * 1024;
/// The most a `log` piece carries, bytes.
pub const MAX_PIECE: usize = 1000;
/// The most names `state`'s `del` has: the watch remembers its last 30
/// deletions (`sync.js` `KEEP`).
pub const MAX_DEL: usize = 30;
/// The extras the watch's events can have: what `WatchReceiver` reads off
/// the broadcast (Android has no way to list a bundle's string extras that
/// is any simpler) into the map for [`parse_event`]. One left out never
/// reaches it through Gadgetbridge: `state`'s `police`, `presets` and
/// `table` say what the watch app can run, `edit` that it keeps an
/// edited score, and `shift` that it takes [`shift_line`] (whose answer is
/// `live`'s `sh`); `state`'s and `live`'s `miss` and `live`'s `late` are
/// turn detection's (Auto stop; `mt` and `mw` how it counts), and their
/// `tm` treadmill mode. `state`'s `pause` says that it takes
/// [`pause_line`], and `live`'s `ps` whether its test is paused; `state`'s
/// `cd` is the countdown, `bat` and `chg` the watch's battery, and `iv`
/// that it runs interval training.
pub const EXTRAS: [&str; 44] = [
    "event", "v", "m", "gps", "p", "run", "hist", "del", "n", "f", "at", "crc", "d", "len", "ok",
    "version", "resend", "why", "live", "st", "end", "t", "bpm", "gs", "police", "presets",
    "table", "edit", "shift", "sh", "miss", "late", "tm", "mt", "mw", "sn", "alt", "altmax",
    "pause", "ps", "cd", "bat", "chg", "iv",
];
/// How long a step back of alternating levels a `state`'s watch app takes,
/// percent: `altmax`, 100 with `alt` `"1"` alone, 0 without it.
fn alt_max(extras: &BTreeMap<String, String>) -> u8 {
    if extras.get("alt").is_none_or(|l| l != "1") {
        return 0;
    }
    extras
        .get("altmax")
        .and_then(|n| n.parse().ok())
        .unwrap_or(tables::Alt::PCT_AT_FIRST)
}
/// The treadmill setting (`tm`, 0 to [`MAX_TM`]): these added up. On.
pub const TM_ON: u32 = 1;
/// The incline counts braking as well as speeding up again (twice the work).
pub const TM_BRAKE: u32 = 2;
/// The incline adds air resistance's slope ([`crate::tables::air`]).
pub const TM_AIR: u32 = 4;
/// A fixed incline, the same at every level, is the setting's rest:
/// `tm` / [`TM_FIXED`], 0 for each level's own (worked out from the
/// turns), else 1 more than the incline in tenths of a percent (so 1 is a
/// flat 0.0%, 21 is 2.0%). The braking and air options are kept with it,
/// for when it's back on each level's own, but don't change it.
pub const TM_FIXED: u32 = 8;
/// The highest fixed incline, tenths of a percent (15%, a treadmill's
/// usual most).
pub const MAX_FIXED: u32 = 150;
/// The runner's body weight, whole kg, for the air resistance
/// ([`crate::tables::air`]), is the setting's top: `tm` / [`TM_KG`]; 0
/// until set, as [`DEFAULT_KG`].
pub const TM_KG: u32 = 2048;
/// The body weights the setting takes, kg.
pub const KG: (u32, u32) = (30, 200);
/// The body weight until one is set, kg.
pub const DEFAULT_KG: u32 = 70;
/// The highest treadmill setting.
pub const MAX_TM: u32 =
    MAX_BRAKES * TM_BRAKES + TM_QUIET + KG.1 * TM_KG + (MAX_FIXED + 1) * TM_FIXED + 7;
/// How much of the braking counts, with [`TM_BRAKE`]: `tm` / [`TM_BRAKES`]
/// 5% steps, 1 to [`MAX_BRAKES`]; 0 for all of it (0.0.20 on). Kept with
/// the switch off, for when it's back on.
pub const TM_BRAKES: u32 = 1 << 20;
/// The most 5% steps of braking short of all of it (95%).
pub const MAX_BRAKES: u32 = 19;

/// The share of the braking treadmill setting `tm` counts, percent: 0
/// without [`TM_BRAKE`].
pub fn tm_brake_pct(tm: u32) -> u32 {
    if tm & TM_BRAKE == 0 {
        0
    } else {
        tm_brake_share(tm)
    }
}

/// The share of the braking `tm` keeps for [`TM_BRAKE`], percent, whether
/// the switch is on or not.
pub fn tm_brake_share(tm: u32) -> u32 {
    match tm / TM_BRAKES {
        0 => 100,
        n => n * 5,
    }
}

/// `tm` with braking's share `pct` percent (to the nearest 5, 5 to 100),
/// the switch as it was.
pub fn with_brake_pct(tm: u32, pct: u32) -> u32 {
    let base = tm % TM_BRAKES;
    match (pct.clamp(5, 100) + 2) / 5 * 5 {
        100 => base,
        p => base | (p / 5 * TM_BRAKES),
    }
}
/// No beep or buzz for each shuttle on a treadmill, only each level's (and
/// the targets' bells): the setting's top bit, above the weight (0.0.20 on:
/// [`takes_quiet`]).
pub const TM_QUIET: u32 = 1 << 19;

/// Whether a watch app of `version` takes [`TM_QUIET`] in `tm` (0.0.20
/// on): an older one refuses a `tm` with it, so it goes without.
pub fn takes_quiet(version: &str) -> bool {
    !crate::watch_app::newer("0.0.20", version)
}
/// The treadmill setting until one is chosen: off, with braking and air
/// resistance for when it's turned on.
pub const DEFAULT_TM: u32 = TM_BRAKE | TM_AIR;

/// The fixed incline in treadmill setting `tm`, tenths of a percent;
/// `None` for each level's own.
pub fn tm_fixed(tm: u32) -> Option<u32> {
    (tm % TM_KG / TM_FIXED).checked_sub(1)
}

/// The body weight in treadmill setting `tm`, kg.
pub fn tm_kg(tm: u32) -> u32 {
    match tm % TM_QUIET / TM_KG {
        0 => DEFAULT_KG,
        kg => kg,
    }
}

/// `tm` with body weight `kg` (brought into [`KG`]).
pub fn with_kg(tm: u32, kg: u32) -> u32 {
    tm - tm % TM_QUIET + tm % TM_KG + kg.clamp(KG.0, KG.1) * TM_KG
}

/// Whether `tm` is a treadmill setting the watch takes: a whole number to
/// [`MAX_TM`] with its fixed incline to [`MAX_FIXED`], its weight 0 or
/// in [`KG`] and its braking's share to [`MAX_BRAKES`].
pub fn tm_ok(tm: u32) -> bool {
    let kg = tm % TM_QUIET / TM_KG;
    let brakes = tm / TM_BRAKES;
    tm <= MAX_TM
        && brakes <= MAX_BRAKES
        && (tm % TM_KG / TM_FIXED) <= MAX_FIXED + 1
        && (kg == 0 || (KG.0..=KG.1).contains(&kg))
}

/// `tm` with fixed incline `fixed` (tenths of a percent, at most
/// [`MAX_FIXED`]; `None` for each level's own).
pub fn with_fixed(tm: u32, fixed: Option<u32>) -> u32 {
    tm - tm % TM_KG + tm % TM_FIXED + fixed.map_or(0, |f| f.min(MAX_FIXED) + 1) * TM_FIXED
}

/// What of treadmill setting `tm` makes a test a type of its own: 0 off
/// one; with a fixed incline, not the options it doesn't use; never the
/// body weight.
pub fn tm_kind(tm: u32) -> u32 {
    let own = tm % TM_KG;
    if own & TM_ON == 0 {
        0
    } else if tm_fixed(own).is_some() {
        own & !(TM_BRAKE | TM_AIR)
    } else if own & TM_BRAKE == 0 {
        own
    } else {
        own | (tm - tm % TM_BRAKES)
    }
}

/// The most beeps missed in a row Auto stop can be set to (0 is off).
pub const MAX_MISS: u8 = 5;
/// Auto stop's setting until one is chosen: the test's own rule, two
/// beeps missed in a row.
pub const DEFAULT_MISS: u8 = 2;
/// The countdown before a test until one is chosen, seconds
/// (`beeptest-start`'s and `beeptest-set`'s `cd`).
pub const COUNTDOWN: u32 = 3;
/// The longest countdown there can be, seconds (the shortest is 1).
pub const MAX_COUNTDOWN: u32 = 60;
/// The longest a watch app without the setting (before 0.0.29: its `state`
/// has no `cd`) takes in a `beeptest-start`; a longer one is 3 s there.
pub const OLD_MAX_COUNTDOWN: u32 = 10;
/// The most seconds a `live` event's `t` can be from a test's start either
/// way (the longest test, 21 levels of the slowest custom speeds on 100 m,
/// is under 45 minutes).
const MAX_LIVE_T: f64 = 100_000.0;
/// The most digits a log's name may have: the watch names them by the
/// test's start in Unix seconds (10 digits until 2286). Any more and the
/// name isn't taken, so a file name stays short.
const MAX_NAME_DIGITS: usize = 20;
/// The longest `v` taken.
const MAX_VERSION: usize = 32;
/// The most digits a `beeptest-sync`'s `n` (and `state`'s echo of it) has.
pub const MAX_NONCE_DIGITS: usize = 20;
/// The most line numbers an `updated`'s `resend` has: the update is under
/// 100 lines (`tools/install.js` `installJson`), and anything past this is
/// another app's.
pub const MAX_RESEND: usize = 1000;
/// The longest `why` an `updated` has (`"test"`, `"storage"`).
const MAX_WHY: usize = 16;

/// A file's length and CRC32, as `state`'s `hist` gives the history's:
/// `"<length>:<crc>"`, the CRC unsigned decimal. `"0:0"` is no history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hist {
    pub len: u64,
    pub crc: u32,
}

impl Hist {
    /// The length and CRC32 of `bytes`.
    pub fn of(bytes: &[u8]) -> Hist {
        Hist {
            len: bytes.len() as u64,
            crc: crc32(bytes),
        }
    }

    /// Reads `"<length>:<crc>"`: two unsigned decimals, nothing else.
    pub fn parse(s: &str) -> Option<Hist> {
        let (len, crc) = s.split_once(':')?;
        Some(Hist {
            len: unsigned(len)?,
            crc: u32::try_from(unsigned(crc)?).ok()?,
        })
    }
}

impl fmt::Display for Hist {
    /// `"<length>:<crc>"`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.len, self.crc)
    }
}

/// An unsigned decimal: ASCII digits only (no sign, no space), at most
/// `u64::MAX`.
fn unsigned(s: &str) -> Option<u64> {
    if s.is_empty() || s.len() > 20 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// CRC32 as the watch's `E.CRC32` and zlib compute it (IEEE 802.3,
/// reflected, polynomial 0xEDB88320, starting from and finished with
/// 0xFFFFFFFF).
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc = CRC_TABLE[((crc ^ u32::from(b)) & 0xff) as usize] ^ (crc >> 8);
    }
    !crc
}

const CRC_TABLE: [u32; 256] = crc_table();

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

/// Whether `f` names a test's log: `^beeptest\.\d+\.csv$` (ASCII digits,
/// as JavaScript's `\d`), with at most 20 digits. Such a name has no `/`
/// and isn't `..`, so `logs/<f>` stays in `logs/`.
pub fn is_log_name(f: &str) -> bool {
    f.strip_prefix("beeptest.")
        .and_then(|rest| rest.strip_suffix(".csv"))
        .is_some_and(|digits| {
            !digits.is_empty()
                && digits.len() <= MAX_NAME_DIGITS
                && digits.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Whether `f` names the log of a test the phone ran alone:
/// `^beepphone\.\d+\.csv$`, as [`is_log_name`] (never one of the watch's,
/// so it never goes to the watch in a sync's `del`).
pub fn is_phone_log_name(f: &str) -> bool {
    f.strip_prefix("beepphone.")
        .and_then(|rest| rest.strip_suffix(".csv"))
        .is_some_and(|digits| {
            !digits.is_empty()
                && digits.len() <= MAX_NAME_DIGITS
                && digits.bytes().all(|b| b.is_ascii_digit())
        })
}

/// Whether `f` names a result's log on the phone: the watch's
/// ([`is_log_name`]) or one the phone ran alone ([`is_phone_log_name`]).
pub fn is_result_name(f: &str) -> bool {
    is_log_name(f) || is_phone_log_name(f)
}

/// Whether `f` is a file the phone may ask for: a log, or [`HISTORY`].
pub fn is_file_name(f: &str) -> bool {
    f == HISTORY || is_log_name(f)
}

/// `s` as a JSON string, quotes included, in ASCII: `"`, `\` and the
/// control characters escaped as JSON does (`\n`, `\r`, `\t`, else
/// `\u00XX`), and everything from 0x7f up as `\uXXXX` (UTF-16 units, so a
/// char past U+FFFF is two), as blink's `engine::json_str`.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // Gadgetbridge sends the line as ISO-8859-1 bytes, which turns
            // anything past U+00FF into "?", and the watch reads bytes from
            // 0x80 up as the start of UTF-8. So the line stays ASCII: the
            // watch evaluates GB(...) as JavaScript, which undoes \u escapes.
            c if (c as u32) < 0x20 || (c as u32) >= 0x7f => {
                let mut units = [0u16; 2];
                for u in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{u:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `\x10GB({"t":"beeptest-sync","police":1,"presets":6,"table":1,"edit":1,"alt":1,"iv":1,"del":[...],"n":"..."})\n`:
/// asks the watch to delete the results named in `del` (log file names)
/// and answer `state`, which echoes `n` (a string of digits that tells this
/// sync's answer from any other `state`). `del` is left out when there are
/// none, and `n` when it's `None`. `presets` says how many presets this
/// phone knows ([`tables::PRESETS`]), and `police` that it knows the UK
/// police test, `p` 3 (for 0.0.8, which reads only that), and `table`
/// that it knows custom tables (`p` `"t8.5x7;..."`, 0.0.10 on), and `alt`
/// alternating levels (`p` `"a2x50:..."`, 0.0.27 on), and `iv` interval
/// training (`p` `"i4x240x180"`, 0.0.37 on): a watch app
/// puts a preset's or a table's `p` in `state` (and `live`, and its
/// history) only once a phone has said it knows it, since a phone app from
/// before it refuses a whole `state` with a `p` it doesn't know. `edit`
/// says that it edits scores ([`edit_line`]), which the watch keeps as the
/// others (nothing there depends on it yet: a phone from before it ignores
/// a history entry's `el`, `es` and `ed`).
pub fn sync_line(del: &[String], n: Option<&str>) -> String {
    let mut json = format!(
        "{{\"t\":\"beeptest-sync\",\"police\":1,\"presets\":{},\"table\":1,\"edit\":1,\"alt\":1,\"iv\":1",
        tables::PRESETS
    );
    if !del.is_empty() {
        let names: Vec<String> = del.iter().map(|f| json_str(f)).collect();
        json.push_str(&format!(",\"del\":[{}]", names.join(",")));
    }
    if let Some(n) = n {
        json.push_str(&format!(",\"n\":{}", json_str(n)));
    }
    json.push('}');
    gb(&json)
}

/// `\x10GB({"t":"beeptest-get","f":"...","at":N})\n`: asks the watch to
/// stream file `f` from byte `at` as `log` events, then `logend`.
pub fn get_line(f: &str, at: u64) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-get\",\"f\":{},\"at\":{at}}}",
        json_str(f)
    ))
}

/// `\x10GB({"t":"beeptest-set","m":20,"gps":true,"p":1})\n`: changes the
/// watch's course, GPS setting and speed progression (its JSON form,
/// `[8.5,0.25]` for custom speeds, `"t8.5x7;9x8"` for a table, which only a
/// watch whose `state` says `table` is sent); each is left out when `None`. A watch
/// without the Speeds setting ignores `p`; one without the live link
/// (from before 0.0.7) can't take a course other than 20 or 15 or custom speeds, which
/// the phone doesn't send it.
pub fn set_line(m: Option<u32>, gps: Option<bool>, p: Option<Prog>) -> String {
    let mut json = String::from("{\"t\":\"beeptest-set\"");
    if let Some(m) = m {
        json.push_str(&format!(",\"m\":{m}"));
    }
    if let Some(gps) = gps {
        json.push_str(&format!(",\"gps\":{gps}"));
    }
    if let Some(p) = p {
        json.push_str(&format!(",\"p\":{}", p.json_text()));
    }
    json.push('}');
    gb(&json)
}

/// `\x10GB({"t":"beeptest-set","miss":2})\n`: the watch's Auto stop (turn
/// detection): a test stops after `miss` beeps missed in a row, 0 is off,
/// at most [`MAX_MISS`]. Only to a watch whose `state` has `miss` (0.0.15
/// on).
pub fn miss_line(miss: u8) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-set\",\"miss\":{}}}",
        miss.min(MAX_MISS)
    ))
}

/// `\x10GB({"t":"beeptest-set","mt":true,"mw":false})\n`: how the
/// watch's Auto stop counts: late beeps in the whole test (`mt`), not in a
/// row, and warnings only (`mw`), never stopping the test. Only to a watch
/// whose `state` has them (0.0.17 on).
pub fn late_line(mt: bool, mw: bool) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-set\",\"mt\":{mt},\"mw\":{mw}}}"
    ))
}

/// `\x10GB({"t":"beeptest-set","tm":7})\n`: the watch's treadmill mode
/// ([`TM_ON`] on: no turns, so no turn detection, and each level's
/// incline shown, with [`TM_BRAKE`] and [`TM_AIR`] its options), at most
/// [`MAX_TM`]. Only to a watch whose `state` has `tm` (0.0.16 on).
pub fn tm_line(tm: u32) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-set\",\"tm\":{}}}",
        tm.min(MAX_TM)
    ))
}

/// `\x10GB({"t":"beeptest-set","cd":10})\n`: the countdown before a test
/// started on the watch, 1 to [`MAX_COUNTDOWN`] s. Only to a watch whose
/// `state` has `cd` (0.0.29 on).
pub fn cd_line(cd: u32) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-set\",\"cd\":{}}}",
        cd.clamp(1, MAX_COUNTDOWN)
    ))
}

/// A `beeptest-set` line ([`set_line`], [`miss_line`], [`late_line`],
/// [`tm_line`], [`cd_line`]) with the phone's name for the change, `sn` (digits, each
/// one new): `\x10GB({"t":"beeptest-set","tm":7,"sn":"1781400000000"})\n`.
/// The watch keeps the last one it took and says it in every `state`
/// ([`State::sn`]), so the phone knows whether the settings a `state`
/// says include this change, are from before it reached the watch, or
/// were changed on the watch after it. Only to a watch whose `state` has
/// `sn` (0.0.25 on).
pub fn tagged(line: &str, sn: &str) -> String {
    match line.strip_suffix("})\n") {
        Some(start) => format!("{start},\"sn\":\"{sn}\"}})\n"),
        None => line.to_string(),
    }
}

/// A [`tagged`] line without its `sn` (any other line as it is), for
/// comparing what was sent whatever it was named.
pub fn untagged(line: &str) -> String {
    let named = line.strip_suffix("\"})\n").and_then(|start| {
        let (start, sn) = start.rsplit_once(",\"sn\":\"")?;
        sn.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| format!("{start}}})\n"))
    });
    named.unwrap_or_else(|| line.to_string())
}

/// `\x10GB({"t":"beeptest-edit","f":"...","l":7,"s":3})\n`: the score
/// the runner says they reached in result `f` (its log's name), which the
/// watch keeps on its history entry beside the recorded one (`el`, `es`,
/// and `ed` the distance it gives; `l`, `s` and `d` stay as recorded) and
/// shows in its place; with `None`,
/// `{"t":"beeptest-edit","f":"..."}`, the edit taken off. Only to a watch
/// whose `state` says `edit` (0.0.11), and only a score the result's own
/// test can have ([`tables::is_score`]: the watch refuses any other, and
/// ignores a result it hasn't got). No answer: the `beeptest-sync` after it
/// has the watch say `state`, whose `hist` has the edit.
pub fn edit_line(f: &str, score: Option<tables::Score>) -> String {
    let mut json = format!("{{\"t\":\"beeptest-edit\",\"f\":{}", json_str(f));
    if let Some(s) = score {
        json.push_str(&format!(",\"l\":{},\"s\":{}", s.level, s.shuttle));
    }
    json.push('}');
    gb(&json)
}

/// `\x10GB({"t":"beeptest-live","on":true})\n`: the phone's Test page is
/// showing (`on` true, sent again every [`crate::run::LIVE_REPEAT_S`]
/// seconds while it does) or has gone (`false`). The watch answers with a
/// `live` event, then sends one on every change and, while a test counts
/// down or runs, every second, until 15 s after the last `on`.
pub fn live_line(on: bool) -> String {
    gb(&format!("{{\"t\":\"beeptest-live\",\"on\":{on}}}"))
}

/// `\x10GB({"t":"beeptest-start","m":20,"p":0,"gps":false,"cd":3})\n`:
/// the watch saves `m`, `p` and `gps` as its settings and starts a test
/// `cd` seconds from now (unless one is already counting down or running),
/// and answers `live`.
pub fn start_line(m: u32, p: Prog, gps: bool, cd: u32) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-start\",\"m\":{m},\"p\":{},\"gps\":{gps},\"cd\":{}}}",
        p.json_text(),
        cd.min(MAX_COUNTDOWN)
    ))
}

/// `\x10GB({"t":"beeptest-shift","d":-0.08,"n":1})\n`: the watch moves
/// the start of the test it's counting down by `d` seconds (2 decimals,
/// within [`MAX_SHIFT_S`]; less than 0 is sooner), so that it starts when
/// the phone's does, and answers `live` with `sh` ([`LiveRun::sh`]: `n`
/// and what it moved). Only to a watch whose `state` says `shift`
/// (0.0.14).
pub fn shift_line(d: f64, n: u32) -> String {
    let d = d.clamp(-MAX_SHIFT_S, MAX_SHIFT_S);
    gb(&format!(
        "{{\"t\":\"beeptest-shift\",\"d\":{d:.2},\"n\":{}}}",
        n.min(MAX_SHIFT_N)
    ))
}

/// The most `beeptest-shift` moves a start either way, seconds (the
/// watch's own limit).
pub const MAX_SHIFT_S: f64 = 2.0;
/// The highest `n` a `beeptest-shift` has.
pub const MAX_SHIFT_N: u32 = 999;

/// `\x10GB({"t":"beeptest-stop"})\n`: stop and save the watch's test, as
/// its own Stop does (a cancel during the countdown); with `cancel`,
/// `{"t":"beeptest-stop","cancel":true}`: no result.
pub fn stop_line(cancel: bool) -> String {
    if cancel {
        gb("{\"t\":\"beeptest-stop\",\"cancel\":true}")
    } else {
        gb("{\"t\":\"beeptest-stop\"}")
    }
}

/// `\x10GB({"t":"beeptest-pause","n":1,"at":95.20})\n`: the watch stops its
/// test's cues, its log and its turn detection, the test paused as of `at`
/// seconds in (2 decimals). `n` counts the test's pauses from 1; `live`
/// answers with it ([`LiveRun::ps`]). Only to a watch whose `state` says
/// `pause` (0.0.33).
pub fn pause_line(n: u32, at: f64) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-pause\",\"n\":{n},\"at\":{at:.2}}}"
    ))
}

/// `\x10GB({"t":"beeptest-resume","n":1,"d":12.30})\n`: pause `n` is over,
/// the test's start moved `d` seconds later (2 decimals): as long as the
/// pause was, to go on from where it was paused, or 0, to be where it would
/// be without it.
pub fn resume_line(n: u32, d: f64) -> String {
    gb(&format!(
        "{{\"t\":\"beeptest-resume\",\"n\":{n},\"d\":{d:.2}}}"
    ))
}

/// The console line that hands `json` to the watch's `GB()`: Ctrl-P first,
/// which keeps the console from echoing it.
fn gb(json: &str) -> String {
    format!("\u{10}GB({json})\n")
}

/// What the watch said in a `state` event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The watch app's version (`v`, from `beeptest.info`).
    pub version: String,
    /// The course, metres: 20 or 15, or (from a watch app with the live
    /// link) any of 5 to 100.
    pub m: u32,
    /// Whether the watch records GPS speed.
    pub gps: bool,
    /// The speed progression the watch is set to; `None` from a watch app
    /// without the Speeds setting, whose `state` has no `p`.
    pub p: Option<Prog>,
    /// The watch app can do the live link (`live` `"1"`, from 0.0.7): the
    /// Test page in step with it, any course and custom speeds.
    pub live: bool,
    /// How many presets the watch app has (`p` 0 to this - 1,
    /// [`crate::tables::watch_presets`]): its `presets` (from 0.0.9, `"5"`:
    /// 8.5, 9.0, 9.5... too), else 4 for one that says `police` `"1"`
    /// (0.0.8: the UK police 15 m test, [`crate::tables::POLICE`]), else 3.
    /// A `presets` that isn't 1 to 3 digits is none.
    pub presets: u32,
    /// The watch app can run custom tables (`table` `"1"`, from 0.0.10).
    pub table: bool,
    /// It runs alternating levels (`alt` `"1"`, 0.0.27 on), with a step
    /// back this long at most, percent of its level (`altmax`, 0.0.32 on;
    /// 100 without it); 0 for none.
    pub alt: u8,
    /// It runs interval training (`iv` `"1"`, 0.0.37 on).
    pub iv: bool,
    /// The watch app keeps a score edited on the phone (`edit` `"1"`, from
    /// 0.0.11): the phone may send it [`edit_line`].
    pub edit: bool,
    /// The watch app moves a test's start when asked (`shift` `"1"`, from
    /// 0.0.14): the phone may send it [`shift_line`].
    pub shift: bool,
    /// It pauses a test when asked (`pause` `"1"`, from 0.0.33):
    /// [`pause_line`].
    pub pause: bool,
    /// Its Auto stop setting (`miss`, from 0.0.15: beeps missed in a row
    /// that stop a test, 0 off): `None` from a watch app without turn
    /// detection (or a `miss` that isn't 0 to [`MAX_MISS`]).
    pub miss: Option<u8>,
    /// Its treadmill setting (`tm`, from 0.0.16: 0 to [`MAX_TM`], the
    /// `TM_*` added up): `None` from a watch app without it (or a `tm`
    /// that isn't one).
    pub tm: Option<u32>,
    /// How its Auto stop counts (`mt`: late beeps in the whole test, and
    /// `mw`: warnings only; from 0.0.17, `"1"` or `"0"`): `None` from a
    /// watch app without them.
    pub mt: Option<bool>,
    pub mw: Option<bool>,
    /// Its countdown before a test (`cd`, from 0.0.29: 1 to
    /// [`MAX_COUNTDOWN`] s): `None` from a watch app without the setting
    /// (or a `cd` that isn't one).
    pub cd: Option<u32>,
    /// The running test's log file name; `None` for `""`.
    pub run: Option<String>,
    /// The length and CRC32 of the history as the watch sends it
    /// (`JSON.stringify` of its `beeptest.json`).
    pub hist: Hist,
    /// Log file names of results deleted on the watch, newest last, at most
    /// 30 (`""` is none).
    pub del: Vec<String>,
    /// The `n` of the `beeptest-sync` this answers: `Some("")` when it
    /// answers none (sent unasked, or after a `beeptest-set`), `None` from
    /// a watch app from before `n`, whose `state` has none.
    pub n: Option<String>,
    /// The `sn` of the last `beeptest-set` the watch took that had one
    /// ([`tagged`]; from 0.0.25): what it says here includes that change
    /// of the phone's and every one sent before it. `Some("")` before the
    /// first; `None` from a watch app without it (or an `sn` that isn't
    /// up to [`MAX_NONCE_DIGITS`] digits).
    pub sn: Option<String>,
    /// The watch's battery when it said this (`bat` and `chg`, from
    /// 0.0.30); `None` from a watch app without them (or a `bat` that isn't
    /// 0 to 100).
    pub battery: Option<Battery>,
}

/// The watch's battery, as a `state` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// How full, 0 to 100.
    pub percent: u8,
    /// On its charger (`chg` `"1"`).
    pub charging: bool,
}

/// A `log` event: a piece of a file asked for with [`get_line`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub f: String,
    /// The piece's offset in the file.
    pub at: u64,
    /// The watch's `E.CRC32` of the piece.
    pub crc: u32,
    /// The piece's bytes: each char of the `d` extra as one byte (the
    /// watch's strings are bytes, and the logs and history are ASCII).
    pub d: Vec<u8>,
}

impl Piece {
    /// Whether the piece's CRC is right: [`crc32`] of `d` is `crc`.
    pub fn crc_ok(&self) -> bool {
        crc32(&self.d) == self.crc
    }
}

/// An event from the watch, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchEvent {
    State(State),
    Log(Piece),
    /// After the last piece: the file's total length, or `None` when the
    /// watch hasn't got it (`len` `-1`).
    LogEnd {
        f: String,
        len: Option<u64>,
    },
    /// A `get` while a test is running: nothing was sent.
    Busy {
        f: String,
    },
    /// The end of an update of the watch app (`crate::watch_app`).
    Updated(Updated),
    /// What a test on the watch is doing, while the phone's Test page
    /// shows (`crate::run`).
    Live(Live),
}

/// A `live` event: the watch's test, while the phone says its Test page is
/// showing (`beeptest-live`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Live {
    /// A test is counting down or running (`st` `"run"`).
    Run(LiveRun),
    /// No test (`st` `"idle"`). On the one event sent when a test ends,
    /// `f` names it and `end` says how; otherwise both are `None`.
    Idle {
        f: Option<String>,
        end: Option<Ended>,
    },
}

/// How a test the watch reports ended (`live`'s `end`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Stopped and saved, or run to the end: there's a result.
    Saved,
    /// Cancelled: no result.
    Cancelled,
}

/// A test counting down or running on the watch, as a `live` event says.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveRun {
    /// Its log's file name: the test's identity.
    pub f: String,
    /// Its course, metres.
    pub m: u32,
    pub p: Prog,
    /// Whether it records GPS speed.
    pub gps: bool,
    /// Seconds since its start when the watch sent this; negative in the
    /// countdown.
    pub t: f64,
    /// The heart rate now; 0 for none.
    pub bpm: u32,
    /// GPS speed, km/h; `None` with no fix or GPS off.
    pub gs: Option<f64>,
    /// This is the answer to a [`shift_line`] (`sh`, `"<n>:<moved>"`): its
    /// `n`, and the seconds the watch moved the start by (0 when it
    /// didn't). `t` is already by the moved start.
    pub sh: Option<(u32, f64)>,
    /// Whether it's paused (`ps`); `None` for one never paused, and from a
    /// watch app that can't be.
    pub ps: Option<PauseState>,
    /// Its Auto stop (`miss`): beeps missed in a row that stop it; `None`
    /// with it off, or from a watch app without turn detection.
    pub miss: Option<u8>,
    /// The late beeps that count now (`late`: in a row, or with `mt` in
    /// the whole test); `None` while the watch can't tell the runner's
    /// turns yet, or with Auto stop off.
    pub late: Option<u8>,
    /// Auto stop counts late beeps in the whole test (`mt` `"1"`, 0.0.17).
    pub mt: bool,
    /// Auto stop only warns (`mw` `"1"`, 0.0.17): the test isn't stopped.
    pub mw: bool,
    /// It runs on a treadmill (`tm`, from 0.0.16: the treadmill setting,
    /// with [`TM_ON`]; 0 off one): no turn detection, each level's incline
    /// shown.
    pub tm: u32,
}

/// The pause of a test on the watch (`ps`, `"<n>:<at>"`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PauseState {
    /// The last [`pause_line`]'s number that it had.
    pub n: u32,
    /// Where the test is paused, s since its start; `None` (nothing after
    /// the colon) when it has gone on.
    pub at: Option<f64>,
}

/// `ps`'s: `None` when it isn't one.
fn paused(s: &str) -> Option<PauseState> {
    let (n, at) = s.split_once(':')?;
    let n = (n.len() <= 6).then(|| unsigned(n)).flatten()? as u32;
    let at = match at {
        "" => None,
        at => Some(signed_decimal(at).filter(|t| (0.0..=MAX_LIVE_T).contains(t))?),
    };
    Some(PauseState { n, at })
}

/// A `state` switch: `"1"` on, `"0"` off, `None` missing (a watch app
/// without it) or anything else.
fn flag(extras: &BTreeMap<String, String>, name: &str) -> Option<bool> {
    match extras.get(name).map(String::as_str) {
        Some("1") => Some(true),
        Some("0") => Some(false),
        _ => None,
    }
}

// `t` and `gs` are checked finite.
impl Eq for LiveRun {}

/// What the watch said at the end of an update (`event` `updated`, from the
/// update's own code, `tools/install.js` `installJson`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Updated {
    /// Installed (`ok` `"true"`).
    pub ok: bool,
    /// The version the update was of (the watch says the one it was sent).
    pub version: String,
    /// The lines to send again (numbers of the update's lines, from 0),
    /// in order, each once; empty when none.
    pub resend: Vec<usize>,
    /// Why it wasn't installed when it wasn't for want of lines: `"test"`
    /// (a test is running), `"storage"` (no room), or `""`.
    pub why: String,
}

/// Why an event was refused, for the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub String);

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

/// A value for a refusal's message: quoted, and cut short (it can be
/// anything another app sent).
fn shown(s: &str) -> String {
    let cut: String = s.chars().take(40).collect();
    if cut.len() < s.len() {
        format!("{cut:?}...")
    } else {
        format!("{cut:?}")
    }
}

/// A treadmill setting ([`tm_ok`]), else `None`.
fn tm_text(v: &str) -> Option<u32> {
    (1..=8)
        .contains(&v.len())
        .then(|| unsigned(v))
        .flatten()
        .filter(|&n| n <= u64::from(MAX_TM) && tm_ok(n as u32))
        .map(|n| n as u32)
}

/// A whole number from 0 to `max` written with at most 2 digits, else
/// `None` (`miss` and `late`: one that isn't is as none, and the rest of
/// the event stands).
fn small(v: &str, max: u8) -> Option<u8> {
    (1..=2)
        .contains(&v.len())
        .then(|| unsigned(v))
        .flatten()
        .filter(|&n| n <= max as u64)
        .map(|n| n as u8)
}

/// Checks the extras of a watch event (all strings, as Gadgetbridge gives
/// them) and reads them. Refused, with why:
///
/// - an `event` that isn't `state`, `log`, `logend` or `busy`;
/// - a missing extra the event needs (`state`: `v`, `m`, `gps`, `run`,
///   `hist`, `del`, and `p` only from a watch with the Speeds setting;
///   `log`: `f`, `at`, `crc`, `d`; `logend`: `f`, `len`; `busy`: `f`);
///   extras it doesn't need are ignored;
/// - `f`, `run` (unless `""`) or a name in `del` that isn't a log name
///   ([`is_log_name`]; `f` may also be [`HISTORY`]);
/// - `m` not a course (5 to 100), `gps` not `"true"` or `"false"`, `p`
///   (when there is one) not a progression's text form ([`Prog::parse_text`]:
///   a preset `"0"` to `"4"`, or custom speeds), `hist` not
///   `"<length>:<crc>"`, `n` (when there is one) not `""` or at most
///   [`MAX_NONCE_DIGITS`] digits, `at` or `crc` not an unsigned decimal (`crc` at
///   most 0xFFFFFFFF), `len` not one or `"-1"`;
/// - `del` with more than [`MAX_DEL`] names;
/// - `d` longer than [`MAX_PIECE`] bytes, or with a char past U+00FF;
/// - `v` longer than 32 chars or not printable ASCII.
///
/// `updated`: `ok` (`"true"` or `"false"`) and `version` (as `v`), with
/// `resend` (`""`, or line numbers: unsigned decimals of at most 5 digits,
/// comma-separated, at most [`MAX_RESEND`]) and `why` (lower-case letters,
/// at most 16) when there are; anything else in them is refused.
pub fn parse_event(extras: &BTreeMap<String, String>) -> Result<WatchEvent, Refused> {
    let event = extras
        .get("event")
        .ok_or_else(|| Refused("no event".into()))?;
    let get = |key: &str| {
        extras
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| Refused(format!("{event}: no {key}")))
    };
    let bad = |key: &str, value: &str| Refused(format!("{event}: {key} is {}", shown(value)));
    let file = |key: &str| {
        let f = get(key)?;
        if is_file_name(f) {
            Ok(f.to_string())
        } else {
            Err(bad(key, f))
        }
    };
    match event.as_str() {
        "state" => {
            let version = get("v")?;
            if version.len() > MAX_VERSION || !version.bytes().all(|b| (0x20..0x7f).contains(&b)) {
                return Err(bad("v", version));
            }
            let m = get("m")?;
            let m = course(m).ok_or_else(|| bad("m", m))?;
            let gps = match get("gps")? {
                "true" => true,
                "false" => false,
                other => return Err(bad("gps", other)),
            };
            let p = match extras.get("p").map(String::as_str) {
                None => None,
                Some(p) => Some(Prog::parse_text(p).ok_or_else(|| bad("p", p))?),
            };
            let run = match get("run")? {
                "" => None,
                f if is_log_name(f) => Some(f.to_string()),
                other => return Err(bad("run", other)),
            };
            let hist = get("hist")?;
            let hist = Hist::parse(hist).ok_or_else(|| bad("hist", hist))?;
            let del = match get("del")? {
                "" => Vec::new(),
                list if list.split(',').count() > MAX_DEL => {
                    return Err(Refused(format!(
                        "state: del has {} names, more than {MAX_DEL}",
                        list.split(',').count()
                    )));
                }
                list => list
                    .split(',')
                    .map(|f| {
                        if is_log_name(f) {
                            Ok(f.to_string())
                        } else {
                            Err(bad("del", f))
                        }
                    })
                    .collect::<Result<_, _>>()?,
            };
            let n = match extras.get("n") {
                None => None,
                Some(n) if n.len() <= MAX_NONCE_DIGITS && n.bytes().all(|b| b.is_ascii_digit()) => {
                    Some(n.clone())
                }
                Some(other) => return Err(bad("n", other)),
            };
            Ok(WatchEvent::State(State {
                version: version.to_string(),
                m,
                gps,
                p,
                run,
                hist,
                del,
                n,
                live: extras.get("live").is_some_and(|l| l == "1"),
                presets: tables::watch_presets(
                    extras
                        .get("presets")
                        .filter(|n| {
                            (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())
                        })
                        .and_then(|n| n.parse().ok()),
                    extras.get("police").is_some_and(|l| l == "1"),
                ),
                table: extras.get("table").is_some_and(|l| l == "1"),
                alt: alt_max(extras),
                iv: extras.get("iv").is_some_and(|l| l == "1"),
                edit: extras.get("edit").is_some_and(|l| l == "1"),
                shift: extras.get("shift").is_some_and(|l| l == "1"),
                pause: extras.get("pause").is_some_and(|l| l == "1"),
                miss: extras.get("miss").and_then(|v| small(v, MAX_MISS)),
                tm: extras.get("tm").and_then(|v| tm_text(v)),
                mt: flag(extras, "mt"),
                mw: flag(extras, "mw"),
                cd: extras
                    .get("cd")
                    .and_then(|v| small(v, MAX_COUNTDOWN as u8))
                    .map(u32::from)
                    .filter(|&n| n > 0),
                sn: extras
                    .get("sn")
                    .filter(|n| {
                        n.len() <= MAX_NONCE_DIGITS && n.bytes().all(|b| b.is_ascii_digit())
                    })
                    .cloned(),
                battery: extras
                    .get("bat")
                    .filter(|v| v.len() <= 3)
                    .and_then(|v| unsigned(v))
                    .filter(|&n| n <= 100)
                    .map(|n| Battery {
                        percent: n as u8,
                        charging: extras.get("chg").is_some_and(|c| c == "1"),
                    }),
            }))
        }
        "live" => match get("st")? {
            "run" => {
                let f = get("f")?;
                if !is_log_name(f) {
                    return Err(bad("f", f));
                }
                let m = get("m")?;
                let m = course(m).ok_or_else(|| bad("m", m))?;
                let p = get("p")?;
                let p = Prog::parse_text(p).ok_or_else(|| bad("p", p))?;
                let gps = match get("gps")? {
                    "true" => true,
                    "false" => false,
                    other => return Err(bad("gps", other)),
                };
                let t = get("t")?;
                let t = signed_decimal(t)
                    .filter(|t| t.abs() <= MAX_LIVE_T)
                    .ok_or_else(|| bad("t", t))?;
                let bpm = get("bpm")?;
                let bpm = (bpm.len() <= 3)
                    .then(|| unsigned(bpm))
                    .flatten()
                    .ok_or_else(|| bad("bpm", bpm))? as u32;
                // A GPS speed the phone can't show (a glitch of the GPS,
                // 1000 km/h or more) is none: the rest of the event stands.
                let gs = extras
                    .get("gs")
                    .and_then(|gs| signed_decimal(gs))
                    .filter(|v| (0.0..1000.0).contains(v));
                let sh = match extras.get("sh") {
                    None => None,
                    Some(sh) => Some(shifted(sh).ok_or_else(|| bad("sh", sh))?),
                };
                Ok(WatchEvent::Live(Live::Run(LiveRun {
                    f: f.to_string(),
                    m,
                    p,
                    gps,
                    t,
                    bpm,
                    gs,
                    sh,
                    ps: extras.get("ps").and_then(|v| paused(v)),
                    miss: extras
                        .get("miss")
                        .and_then(|v| small(v, MAX_MISS))
                        .filter(|&n| n > 0),
                    late: extras.get("late").and_then(|v| small(v, 99)),
                    tm: extras
                        .get("tm")
                        .and_then(|v| tm_text(v))
                        .filter(|&n| n & TM_ON != 0)
                        .unwrap_or(0),
                    mt: extras.get("mt").is_some_and(|v| v == "1"),
                    mw: extras.get("mw").is_some_and(|v| v == "1"),
                })))
            }
            "idle" => {
                let f = match extras.get("f").map(String::as_str) {
                    None | Some("") => None,
                    Some(f) if is_log_name(f) => Some(f.to_string()),
                    Some(other) => return Err(bad("f", other)),
                };
                let end = match extras.get("end").map(String::as_str) {
                    None | Some("") => None,
                    Some("saved") => Some(Ended::Saved),
                    Some("cancelled") => Some(Ended::Cancelled),
                    Some(other) => return Err(bad("end", other)),
                };
                Ok(WatchEvent::Live(Live::Idle { f, end }))
            }
            other => Err(bad("st", other)),
        },
        "log" => {
            let f = file("f")?;
            let at = get("at")?;
            let at = unsigned(at).ok_or_else(|| bad("at", at))?;
            let crc = get("crc")?;
            let crc = unsigned(crc)
                .and_then(|c| u32::try_from(c).ok())
                .ok_or_else(|| bad("crc", crc))?;
            let text = get("d")?;
            if text.chars().count() > MAX_PIECE {
                return Err(Refused(format!(
                    "log: d is {} chars, more than {MAX_PIECE}",
                    text.chars().count()
                )));
            }
            let d = text
                .chars()
                .map(|c| u8::try_from(u32::from(c)).ok())
                .collect::<Option<Vec<u8>>>()
                .ok_or_else(|| Refused("log: d has a char past U+00FF".into()))?;
            Ok(WatchEvent::Log(Piece { f, at, crc, d }))
        }
        "logend" => {
            let f = file("f")?;
            let len = match get("len")? {
                "-1" => None,
                len => Some(unsigned(len).ok_or_else(|| bad("len", len))?),
            };
            Ok(WatchEvent::LogEnd { f, len })
        }
        "busy" => Ok(WatchEvent::Busy { f: file("f")? }),
        "updated" => {
            let ok = match get("ok")? {
                "true" => true,
                "false" => false,
                other => return Err(bad("ok", other)),
            };
            let version = get("version")?;
            if version.is_empty()
                || version.len() > MAX_VERSION
                || !version.bytes().all(|b| (0x20..0x7f).contains(&b))
            {
                return Err(bad("version", version));
            }
            let mut resend: Vec<usize> = match extras.get("resend").map(String::as_str) {
                None | Some("") => Vec::new(),
                Some(list) if list.split(',').count() > MAX_RESEND => {
                    return Err(Refused(format!(
                        "updated: resend has more than {MAX_RESEND} lines"
                    )));
                }
                Some(list) => list
                    .split(',')
                    .map(|n| {
                        if (1..=5).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()) {
                            n.parse().map_err(|_| bad("resend", list))
                        } else {
                            Err(bad("resend", list))
                        }
                    })
                    .collect::<Result<_, _>>()?,
            };
            resend.sort_unstable();
            resend.dedup();
            let why = match extras.get("why").map(String::as_str) {
                None => "",
                Some(w) if w.len() <= MAX_WHY && w.bytes().all(|b| b.is_ascii_lowercase()) => w,
                Some(other) => return Err(bad("why", other)),
            };
            Ok(WatchEvent::Updated(Updated {
                ok,
                version: version.to_string(),
                resend,
                why: why.to_string(),
            }))
        }
        other => Err(Refused(format!("event {}", shown(other)))),
    }
}

/// A course as the watch writes it: a whole number of metres, 5 to 100, in
/// plain digits (no sign, space or leading zero).
fn course(s: &str) -> Option<u32> {
    let m: u32 = s.parse().ok()?;
    (m.to_string() == s && tables::is_course(m)).then_some(m)
}

/// `live`'s `sh`, `"<n>:<moved>"` (`"1:-0.08"`, `"1:0"`): `n` at most
/// [`MAX_SHIFT_N`], the seconds moved within [`MAX_SHIFT_S`].
fn shifted(s: &str) -> Option<(u32, f64)> {
    let (n, d) = s.split_once(':')?;
    let n = (n.len() <= 3).then(|| unsigned(n)).flatten()? as u32;
    let d = signed_decimal(d).filter(|d| d.abs() <= MAX_SHIFT_S)?;
    Some((n, d))
}

/// A decimal as the watch writes one with `toFixed`: maybe a `-`, digits,
/// maybe a point and digits (no `+`, exponent or space).
fn signed_decimal(s: &str) -> Option<f64> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
    let ok = |d: &str| !d.is_empty() && d.len() <= 12 && d.bytes().all(|b| b.is_ascii_digit());
    if !ok(whole) || !ok(part) {
        return None;
    }
    s.parse().ok()
}

/// Reads a line the watch printed over the direct link: an intent message
/// for this app (`t` `intent`, `target` `broadcastreceiver`, `action`
/// [`WATCH_ACTION`]), as Gadgetbridge reads them, into the extras it would
/// have put on its broadcast. A non-string extra becomes its JSON text, as
/// blink's `watch_ble::parse`. The console's prompt (`>`) and a trailing
/// `\r` are trimmed first. Anything else (Android Integration's own
/// messages, errors, the prompt alone) is `None`.
pub fn extras_from_line(line: &str) -> Option<BTreeMap<String, String>> {
    let line = line.trim_start_matches(['>', ' ']).trim_end_matches('\r');
    if !line.starts_with('{') {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    if v["t"] != "intent" || v["target"] != "broadcastreceiver" || v["action"] != WATCH_ACTION {
        return None;
    }
    let extra = v["extra"].as_object()?;
    Some(
        extra
            .iter()
            .map(|(k, v)| {
                let s = match v {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                (k.clone(), s)
            })
            .collect(),
    )
}

/// Reads the watch's history (`beeptest.json`, as `lib.js` `stop` writes
/// it: a JSON array of entries, newest first) into its entries, in the
/// watch's order. An entry whose `f` isn't a log name or whose numbers are
/// missing or don't parse is skipped (numbers are rounded to whole ones,
/// and must fit: `t` within a `Date`'s range, the rest 0 to 2^32 - 1), as
/// is one with a `p` that isn't a preset's index or custom speeds in range
/// (its JSON form, [`Prog::from_json`]; no `p` is 0: the entry is from
/// before the Speeds setting) and a second entry with the same `f`; text
/// that isn't a JSON array, or is longer than [`MAX_HISTORY`], is
/// refused.
pub fn parse_history(bytes: &[u8]) -> Result<Vec<crate::store::Entry>, Refused> {
    Ok(parse_history_edited(bytes)?
        .into_iter()
        .map(|(e, _)| e)
        .collect())
}

/// [`parse_history`], each entry with the score edited on the phone that
/// the watch keeps on it (from 0.0.11): its `el` and `es` (the level and
/// shuttle; its `ed`, the distance they give, the phone works out itself),
/// `None` when it has none. An edit that isn't two whole numbers its test
/// can score ([`tables::is_score`]) is none; the entry stands, with the
/// recorded score it has (`l`, `s`, `d`, read as ever: a phone from before
/// the edits reads the entry the same, ignoring the fields it doesn't
/// know).
pub fn parse_history_edited(
    bytes: &[u8],
) -> Result<Vec<(crate::store::Entry, Option<tables::Score>)>, Refused> {
    if bytes.len() as u64 > MAX_HISTORY {
        return Err(Refused(format!(
            "the history is {} bytes, more than {MAX_HISTORY}",
            bytes.len()
        )));
    }
    let v: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| Refused(format!("the history isn't JSON: {e}")))?;
    let list = v
        .as_array()
        .ok_or_else(|| Refused("the history isn't a list".into()))?;
    let mut out: Vec<(crate::store::Entry, Option<tables::Score>)> = Vec::new();
    for item in list {
        let Some(entry) = history_entry(item) else {
            log::warn!("history: skipped {}", shown(&item.to_string()));
            continue;
        };
        if out.iter().any(|(e, _)| e.f == entry.f) {
            log::warn!("history: {} twice", entry.f);
            continue;
        }
        let edit = history_edit(item, &entry);
        out.push((entry, edit));
    }
    Ok(out)
}

/// The score edited on the phone that a history entry `v` (read as
/// `entry`) carries: its `el` and `es`, whole numbers its test can score.
fn history_edit(v: &serde_json::Value, entry: &crate::store::Entry) -> Option<tables::Score> {
    if v.get("el").is_none() && v.get("es").is_none() {
        return None;
    }
    let small = |key: &str| v[key].as_u64().and_then(|n| u32::try_from(n).ok());
    let score = tables::Score {
        level: small("el")?,
        shuttle: small("es")?,
    };
    let ok = tables::is_score(entry.m, score, entry.p);
    if !ok {
        log::warn!(
            "history: {}'s edit {} isn't one of its scores",
            entry.f,
            score.text()
        );
    }
    // (Kept as it was sent, a level's 0 as the level before's end.)
    ok.then(|| tables::canonical(entry.m, score, entry.p))
}

fn history_entry(v: &serde_json::Value) -> Option<crate::store::Entry> {
    let f = v["f"].as_str().filter(|f| is_log_name(f))?;
    let num = |key: &str| v[key].as_f64().filter(|n| n.is_finite()).map(|n| n.round());
    let small = |key: &str| {
        num(key)
            .filter(|n| (0.0..=f64::from(u32::MAX)).contains(n))
            .map(|n| n as u32)
    };
    let t = num("t").filter(|t| t.abs() <= 8.64e15)? as i64;
    Some(
        crate::store::Entry {
            f: f.to_string(),
            t,
            m: small("m")?,
            // An index, so exactly 0, 1 or 2 (not rounded to one), or custom
            // speeds.
            p: match v.get("p") {
                None => Prog::STANDARD,
                Some(p) => Prog::from_json(p)?,
            },
            l: small("l")?,
            s: small("s")?,
            d: small("d")?,
            dur: small("dur")?,
            max: small("max")?,
            avg: small("avg")?,
            // (Stopped by turn detection, for so many beeps late in a row.)
            late: small("late").filter(|&n| n > 0 && n <= 99),
            tm: crate::store::tm_entry(small("tm")),
        }
        // (A level run to its end as the next one's 0, from a watch before 0.0.19.)
        .canonical(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The braking's share: all of it as ever without the steps, a share
    /// in 5% steps with them, none without the bit; the setting's other
    /// parts kept by each change, and a test type of its own for each share.
    #[test]
    fn the_braking_share_rides_in_the_setting() {
        let base = with_kg(TM_ON | TM_AIR | TM_QUIET | TM_BRAKE, 80);
        assert_eq!(tm_brake_pct(base & !TM_BRAKE), 0);
        assert_eq!(tm_brake_pct(base), 100);
        let half = with_brake_pct(base, 50);
        assert_eq!(half, base | (10 * TM_BRAKES));
        assert_eq!(tm_brake_pct(half), 50);
        assert!(tm_ok(half));
        assert_eq!(with_brake_pct(half, 100), base);
        assert_eq!(
            with_brake_pct(half, 0),
            with_brake_pct(base, 5),
            "5% the least"
        );
        assert_eq!(with_brake_pct(base, 52), half, "to the nearest 5");
        assert_eq!(tm_brake_pct(with_brake_pct(base, 95)), 95);
        // The switch off keeps the share, for when it's on again; it
        // counts none, and its type is the switch's.
        let off = half & !TM_BRAKE;
        assert!(tm_ok(off));
        assert_eq!((tm_brake_pct(off), tm_brake_share(off)), (0, 50));
        assert_eq!(tm_kind(off), tm_kind(base & !TM_BRAKE));
        assert_eq!(tm_kg(half), 80);
        assert_eq!(tm_kg(with_kg(half, 60)), 60);
        assert_eq!(tm_brake_pct(with_kg(half, 60)), 50);
        assert_eq!(tm_brake_pct(with_fixed(half, Some(20))), 50);
        assert_ne!(tm_kind(half), tm_kind(base | TM_BRAKE));
        assert_eq!(tm_kind(half), tm_kind(with_kg(half, 60) & !TM_QUIET));
        // Past 19 steps: not a setting.
        assert!(!tm_ok(base | (20 * TM_BRAKES)));
    }

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn crc32_is_zlibs() {
        // The standard check value, and what zlib.crc32 gives.
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"a"), 0xe8b7_be43);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414f_a339
        );
    }

    #[test]
    fn the_lines_are_exactly_these() {
        assert_eq!(
            sync_line(&[], None),
            "\u{10}GB({\"t\":\"beeptest-sync\",\"police\":1,\"presets\":6,\"table\":1,\"edit\":1,\"alt\":1,\"iv\":1})\n"
        );
        assert_eq!(
            sync_line(&["beeptest.1.csv".into(), "beeptest.22.csv".into()], None),
            "\u{10}GB({\"t\":\"beeptest-sync\",\"police\":1,\"presets\":6,\"table\":1,\"edit\":1,\"alt\":1,\"iv\":1,\"del\":[\"beeptest.1.csv\",\"beeptest.22.csv\"]})\n"
        );
        assert_eq!(
            sync_line(&["beeptest.1.csv".into()], Some("1781400000050")),
            "\u{10}GB({\"t\":\"beeptest-sync\",\"police\":1,\"presets\":6,\"table\":1,\"edit\":1,\"alt\":1,\"iv\":1,\"del\":[\"beeptest.1.csv\"],\"n\":\"1781400000050\"})\n"
        );
        assert_eq!(
            get_line(HISTORY, 0),
            "\u{10}GB({\"t\":\"beeptest-get\",\"f\":\"beeptest.json\",\"at\":0})\n"
        );
        // An edited score, and the edit taken off.
        assert_eq!(
            edit_line(
                "beeptest.1781344800.csv",
                Some(tables::Score {
                    level: 7,
                    shuttle: 3
                })
            ),
            "\u{10}GB({\"t\":\"beeptest-edit\",\"f\":\"beeptest.1781344800.csv\",\"l\":7,\"s\":3})\n"
        );
        assert_eq!(
            edit_line("beeptest.1781344800.csv", Some(tables::Score::default())),
            "\u{10}GB({\"t\":\"beeptest-edit\",\"f\":\"beeptest.1781344800.csv\",\"l\":0,\"s\":0})\n"
        );
        assert_eq!(
            edit_line("beeptest.1781344800.csv", None),
            "\u{10}GB({\"t\":\"beeptest-edit\",\"f\":\"beeptest.1781344800.csv\"})\n"
        );
        assert_eq!(
            get_line("beeptest.1781344800.csv", 2000),
            "\u{10}GB({\"t\":\"beeptest-get\",\"f\":\"beeptest.1781344800.csv\",\"at\":2000})\n"
        );
        assert_eq!(
            set_line(Some(15), Some(true), None),
            "\u{10}GB({\"t\":\"beeptest-set\",\"m\":15,\"gps\":true})\n"
        );
        assert_eq!(
            set_line(None, Some(false), None),
            "\u{10}GB({\"t\":\"beeptest-set\",\"gps\":false})\n"
        );
        assert_eq!(
            set_line(Some(20), None, None),
            "\u{10}GB({\"t\":\"beeptest-set\",\"m\":20})\n"
        );
        assert_eq!(
            set_line(None, None, Some(Prog::Preset(2))),
            "\u{10}GB({\"t\":\"beeptest-set\",\"p\":2})\n"
        );
        assert_eq!(
            set_line(Some(15), Some(false), Some(Prog::STANDARD)),
            "\u{10}GB({\"t\":\"beeptest-set\",\"m\":15,\"gps\":false,\"p\":0})\n"
        );
        assert_eq!(
            set_line(None, None, None),
            "\u{10}GB({\"t\":\"beeptest-set\"})\n"
        );
        // Any course and custom speeds, in their JSON form.
        assert_eq!(
            set_line(Some(18), Some(false), Prog::custom(8.5, 0.25)),
            "\u{10}GB({\"t\":\"beeptest-set\",\"m\":18,\"gps\":false,\"p\":[8.5,0.25]})\n"
        );
        assert_eq!(
            set_line(None, None, Prog::custom(10.0, 0.0)),
            "\u{10}GB({\"t\":\"beeptest-set\",\"p\":[10,0]})\n"
        );
        // The live link's.
        assert_eq!(
            live_line(true),
            "\u{10}GB({\"t\":\"beeptest-live\",\"on\":true})\n"
        );
        assert_eq!(
            live_line(false),
            "\u{10}GB({\"t\":\"beeptest-live\",\"on\":false})\n"
        );
        assert_eq!(
            start_line(20, Prog::STANDARD, false, 3),
            "\u{10}GB({\"t\":\"beeptest-start\",\"m\":20,\"p\":0,\"gps\":false,\"cd\":3})\n"
        );
        assert_eq!(
            start_line(18, Prog::custom(8.5, 0.25).unwrap(), true, 99),
            "\u{10}GB({\"t\":\"beeptest-start\",\"m\":18,\"p\":[8.5,0.25],\"gps\":true,\"cd\":60})\n"
        );
        // A custom table: its text, as a JSON string.
        let table = Prog::parse_text("t8.5x7;9x8;9.5x8").unwrap();
        assert_eq!(
            set_line(Some(20), None, Some(table)),
            "\u{10}GB({\"t\":\"beeptest-set\",\"m\":20,\"p\":\"t8.5x7;9x8;9.5x8\"})\n"
        );
        assert_eq!(
            start_line(18, table, false, 3),
            "\u{10}GB({\"t\":\"beeptest-start\",\"m\":18,\"p\":\"t8.5x7;9x8;9.5x8\",\"gps\":false,\"cd\":3})\n"
        );
        assert_eq!(stop_line(false), "\u{10}GB({\"t\":\"beeptest-stop\"})\n");
        assert_eq!(
            stop_line(true),
            "\u{10}GB({\"t\":\"beeptest-stop\",\"cancel\":true})\n"
        );
    }

    #[test]
    fn strings_are_escaped_into_ascii() {
        let s = json_str("a\"b\\c\nd\re\tf\u{1}g\u{7f}\u{e9}\u{2028}\u{1f600}");
        assert_eq!(
            s,
            "\"a\\\"b\\\\c\\nd\\re\\tf\\u0001g\\u007f\\u00e9\\u2028\\ud83d\\ude00\""
        );
        assert!(s.bytes().all(|b| (0x20..0x7f).contains(&b)));
        // It reads back as the same string, as the watch's JavaScript reads it.
        let back: String = serde_json::from_str(&s).unwrap();
        assert_eq!(back, "a\"b\\c\nd\re\tf\u{1}g\u{7f}\u{e9}\u{2028}\u{1f600}");
        // A line with any name stays ASCII.
        let line = get_line("caf\u{e9}", 1);
        assert!(line[1..].is_ascii() && !line[1..].contains('\u{10}'));
    }

    #[test]
    fn names_and_hists() {
        for f in ["beeptest.1781344800.csv", "beeptest.0.csv"] {
            assert!(is_log_name(f) && is_file_name(f), "{f}");
        }
        for f in [
            "beeptest..csv",
            "beeptest.12a.csv",
            "beeptest.12.csv\n",
            "../beeptest.1.csv",
            "beeptest.1.csv/..",
            "beeptest.json",
            "beeptest.\u{661}.csv",
            "beeptest.123456789012345678901.csv",
            "",
            "..",
            "/etc/passwd",
        ] {
            assert!(!is_log_name(f), "{f:?}");
        }
        assert!(is_file_name(HISTORY));
        assert!(!is_file_name("beeptest.settings.json"));
        // The phone's own: a result's, never a file to ask the watch for.
        assert!(is_phone_log_name("beepphone.1781344800.csv"));
        assert!(is_result_name("beepphone.1.csv") && is_result_name("beeptest.1.csv"));
        for f in [
            "beepphone..csv",
            "beepphone.1.csv/..",
            "beepphone.x.csv",
            "beeptest.1.csv",
        ] {
            assert!(!is_phone_log_name(f), "{f:?}");
        }
        assert!(!is_log_name("beepphone.1.csv") && !is_file_name("beepphone.1.csv"));

        assert_eq!(Hist::parse("0:0"), Some(Hist::default()));
        let h = Hist::parse("216:21098452").unwrap();
        assert_eq!((h.len, h.crc), (216, 21_098_452));
        assert_eq!(h.to_string(), "216:21098452");
        assert_eq!(Hist::parse("1:4294967295").unwrap().crc, u32::MAX);
        for s in [
            "1:4294967296",
            "216",
            ":1",
            "1:",
            "-1:0",
            "1:2:3",
            " 1:2",
            "+1:2",
            "18446744073709551616:0",
        ] {
            assert_eq!(Hist::parse(s), None, "{s}");
        }
        assert_eq!(Hist::of(b"[]"), Hist::parse("2:223132457").unwrap());
    }

    fn state() -> BTreeMap<String, String> {
        map(&[
            ("event", "state"),
            ("v", "0.0.6"),
            ("m", "20"),
            ("gps", "false"),
            ("run", ""),
            ("hist", "216:21098452"),
            ("del", "beeptest.1781085600.csv,beeptest.2.csv"),
        ])
    }

    #[test]
    fn a_set_line_is_named_and_read_without_its_name() {
        let line = tm_line(7);
        let named = tagged(&line, "1781400000000");
        assert_eq!(
            named,
            "\u{10}GB({\"t\":\"beeptest-set\",\"tm\":7,\"sn\":\"1781400000000\"})\n"
        );
        assert_eq!(untagged(&named), line);
        assert_eq!(untagged(&line), line);
        let other = sync_line(&[], Some("12"));
        assert_eq!(untagged(&other), other, "a sync's n isn't an sn");
        // A `state` with `sn`: digits (or none yet), else as a watch
        // without it.
        let with = |sn: &str| {
            let mut s = state();
            s.insert("sn".into(), sn.into());
            match parse_event(&s) {
                Ok(WatchEvent::State(s)) => s.sn,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(with("1781400000000"), Some("1781400000000".into()));
        assert_eq!(with(""), Some(String::new()));
        assert_eq!(with("12a"), None);
        assert_eq!(with(&"1".repeat(21)), None);
        assert!(EXTRAS.contains(&"sn"));
    }

    #[test]
    fn reads_the_battery() {
        let with = |bat: Option<&str>, chg: Option<&str>| {
            let mut s = state();
            for (key, v) in [("bat", bat), ("chg", chg)] {
                if let Some(v) = v {
                    s.insert(key.into(), v.into());
                }
            }
            match parse_event(&s) {
                Ok(WatchEvent::State(s)) => s.battery.map(|b| (b.percent, b.charging)),
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(with(Some("82"), Some("0")), Some((82, false)));
        assert_eq!(with(Some("100"), Some("1")), Some((100, true)));
        assert_eq!(with(Some("0"), None), Some((0, false)));
        // A watch app from before it, or a level that isn't one: none, and
        // the rest of the state still counts.
        assert_eq!(with(None, None), None);
        for junk in ["", "101", "-1", "8.5", "NaN"] {
            assert_eq!(with(Some(junk), Some("1")), None, "{junk:?}");
        }
        assert!(EXTRAS.contains(&"bat") && EXTRAS.contains(&"chg"));
    }

    #[test]
    fn reads_events() {
        assert_eq!(
            parse_event(&state()),
            Ok(WatchEvent::State(State {
                mt: None,
                mw: None,
                cd: None,
                version: "0.0.6".into(),
                m: 20,
                gps: false,
                p: None,
                run: None,
                hist: Hist {
                    len: 216,
                    crc: 21_098_452
                },
                del: vec!["beeptest.1781085600.csv".into(), "beeptest.2.csv".into()],
                n: None,
                sn: None,
                battery: None,
                live: false,
                presets: 3,
                table: false,
                alt: 0,
                iv: false,
                edit: false,
                shift: false,
                pause: false,
                miss: None,
                tm: None,
            }))
        );
        let mut s = state();
        s.insert("run".into(), "beeptest.9.csv".into());
        s.insert("del".into(), "".into());
        s.insert("m".into(), "15".into());
        s.insert("gps".into(), "true".into());
        s.insert("extra".into(), "ignored".into());
        let WatchEvent::State(st) = parse_event(&s).unwrap() else {
            panic!()
        };
        assert_eq!(
            (st.run.as_deref(), st.del.len(), st.m, st.gps),
            (Some("beeptest.9.csv"), 0, 15, true)
        );
        // A watch with the Speeds setting says which; one with the live
        // link says so, with any course and custom speeds.
        for (text, p) in [("0", 0), ("1", 1), ("2", 2)] {
            s.insert("p".into(), text.into());
            let WatchEvent::State(st) = parse_event(&s).unwrap() else {
                panic!()
            };
            assert_eq!(st.p, Some(Prog::Preset(p)));
            assert!(!st.live);
        }
        let mut live = s.clone();
        live.insert("live".into(), "1".into());
        live.insert("m".into(), "18".into());
        live.insert("p".into(), "8.5+0.25".into());
        let WatchEvent::State(st) = parse_event(&live).unwrap() else {
            panic!()
        };
        assert_eq!((st.m, st.p, st.live), (18, Prog::custom(8.5, 0.25), true));
        // How many presets it has: 0.0.8 says police, 0.0.9 presets 5 (and
        // its p 4, 8.5, 9.0, 9.5..., reads); a presets that isn't digits is
        // none.
        assert_eq!(st.presets, 3);
        live.insert("police".into(), "1".into());
        let presets = |e: &BTreeMap<String, String>| match parse_event(e) {
            Ok(WatchEvent::State(st)) => st.presets,
            other => panic!("{other:?}"),
        };
        assert_eq!(presets(&live), 4);
        live.insert("p".into(), "4".into());
        live.insert("presets".into(), "5".into());
        assert_eq!(presets(&live), 5);
        let WatchEvent::State(st) = parse_event(&live).unwrap() else {
            panic!()
        };
        assert_eq!(st.p, Some(Prog::Preset(4)));
        for bad in ["", "x", "-5", "5.0", "1234"] {
            live.insert("presets".into(), bad.into());
            assert_eq!(presets(&live), 4, "{bad:?}");
        }
        live.insert("p".into(), "6".into());
        assert!(parse_event(&live).is_err(), "a preset the phone hasn't got");
        // 0.0.10 says table, and its p can be one; a table that isn't
        // canonical is refused, as any bad p.
        live.insert("presets".into(), "5".into());
        assert!(!matches!(
            parse_event(&live),
            Ok(WatchEvent::State(State { table: true, .. }))
        ));
        live.insert("table".into(), "1".into());
        live.insert("p".into(), "t8.5x7;9x8;9.5x8".into());
        let WatchEvent::State(st) = parse_event(&live).unwrap() else {
            panic!()
        };
        assert!(st.table);
        assert_eq!(st.p.map(Prog::text).as_deref(), Some("t8.5x7;9x8;9.5x8"));
        for bad in ["t8.50x7", "t8.5x7;", "t", "t2.99x7", "t8.5x0", "t8.5x100"] {
            live.insert("p".into(), bad.into());
            assert!(parse_event(&live).is_err(), "{bad:?}");
        }
        live.insert("table".into(), "0".into());
        live.insert("p".into(), "8.5+0.25".into());
        let WatchEvent::State(st) = parse_event(&live).unwrap() else {
            panic!()
        };
        assert!(!st.table, "only \"1\" says it");
        for m in ["5", "100", "17"] {
            live.insert("m".into(), m.into());
            assert!(parse_event(&live).is_ok(), "{m}");
        }
        // The answer to a sync echoes its n; any other state has "".
        for n in ["", "1781400000050", &"9".repeat(MAX_NONCE_DIGITS)] {
            s.insert("n".into(), n.into());
            let WatchEvent::State(st) = parse_event(&s).unwrap() else {
                panic!()
            };
            assert_eq!(st.n.as_deref(), Some(n));
        }

        // As many deletions as the watch remembers, and no more.
        let names = |n: u64| -> String {
            (0..n)
                .map(|i| format!("beeptest.{}.csv", 1_781_000_000 + i))
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut s = state();
        s.insert("del".into(), names(MAX_DEL as u64));
        let WatchEvent::State(st) = parse_event(&s).unwrap() else {
            panic!()
        };
        assert_eq!(st.del.len(), MAX_DEL);
        s.insert("del".into(), names(MAX_DEL as u64 + 1));
        assert_eq!(
            parse_event(&s),
            Err(Refused("state: del has 31 names, more than 30".into()))
        );
        s.insert("del".into(), names(20_000));
        assert!(parse_event(&s).is_err());

        let piece = map(&[
            ("event", "log"),
            ("f", "beeptest.1.csv"),
            ("at", "1000"),
            ("crc", "3641885845"),
            ("d", "123456789\u{e9}"),
        ]);
        let WatchEvent::Log(p) = parse_event(&piece).unwrap() else {
            panic!()
        };
        assert_eq!((p.at, p.d.len(), p.d[9]), (1000, 10, 0xe9));
        // The CRC is of the bytes (each char one), as E.CRC32 of the string.
        assert!(p.crc_ok());
        let ok = Piece {
            f: "x".into(),
            at: 0,
            crc: 0xcbf4_3926,
            d: b"123456789".to_vec(),
        };
        assert!(ok.crc_ok());

        assert_eq!(
            parse_event(&map(&[
                ("event", "logend"),
                ("f", "beeptest.json"),
                ("len", "216")
            ])),
            Ok(WatchEvent::LogEnd {
                f: HISTORY.into(),
                len: Some(216)
            })
        );
        assert_eq!(
            parse_event(&map(&[
                ("event", "logend"),
                ("f", "beeptest.1.csv"),
                ("len", "-1")
            ])),
            Ok(WatchEvent::LogEnd {
                f: "beeptest.1.csv".into(),
                len: None
            })
        );
        assert_eq!(
            parse_event(&map(&[("event", "busy"), ("f", "beeptest.1.csv")])),
            Ok(WatchEvent::Busy {
                f: "beeptest.1.csv".into()
            })
        );
    }

    #[test]
    fn refuses_what_isnt_right() {
        let with = |key: &str, value: &str| {
            let mut s = state();
            s.insert(key.into(), value.into());
            s
        };
        let without = |key: &str| {
            let mut s = state();
            s.remove(key);
            s
        };
        for bad in [
            with("event", "pong"),
            with("m", "4"),
            with("m", "101"),
            with("m", "020"),
            with("m", "-20"),
            with("m", "20.0"),
            with("m", "20 "),
            with("gps", "1"),
            with("run", "../x"),
            with("run", "beeptest.json"),
            with("hist", "x:1"),
            with("hist", "1:99999999999"),
            with("del", "beeptest.1.csv,"),
            with("del", "beeptest.1.csv,../../x"),
            with("v", &"9".repeat(33)),
            with("v", "0.0.6\n"),
            with("v", "\u{e9}"),
            with("p", "6"),
            with("p", "-1"),
            with("p", "1.0"),
            with("p", " 1"),
            with("p", ""),
            with("p", "01"),
            with("p", "8.5+0.25 "),
            with("p", "2+1"),
            with("p", "8+6"),
            with("n", "12a"),
            with("n", " 1"),
            with("n", "-1"),
            with("n", &"1".repeat(21)),
            without("event"),
            without("v"),
            without("m"),
            without("gps"),
            without("run"),
            without("hist"),
            without("del"),
        ] {
            assert!(parse_event(&bad).is_err(), "{bad:?}");
        }
        let piece = |f: &str, at: &str, crc: &str, d: &str| {
            map(&[
                ("event", "log"),
                ("f", f),
                ("at", at),
                ("crc", crc),
                ("d", d),
            ])
        };
        let f = "beeptest.1.csv";
        for bad in [
            piece("../x", "0", "0", "a"),
            piece("beeptest.settings.json", "0", "0", "a"),
            piece(f, "-1", "0", "a"),
            piece(f, "1e3", "0", "a"),
            piece(f, "99999999999999999999999", "0", "a"),
            piece(f, "0", "4294967296", "a"),
            piece(f, "0", "-5", "a"),
            piece(f, "0", "0", &"x".repeat(MAX_PIECE + 1)),
            piece(f, "0", "0", "\u{100}"),
            piece(f, "0", "0", "\u{1f600}"),
            map(&[("event", "log"), ("f", f), ("at", "0"), ("crc", "0")]),
            map(&[("event", "logend"), ("f", f), ("len", "-2")]),
            map(&[("event", "logend"), ("f", f), ("len", "")]),
            map(&[("event", "logend"), ("f", f)]),
            map(&[("event", "logend"), ("len", "1")]),
            map(&[("event", "busy"), ("f", "x")]),
            map(&[("event", "busy")]),
            map(&[]),
        ] {
            assert!(parse_event(&bad).is_err(), "{bad:?}");
        }
        assert!(parse_event(&piece(f, "0", "0", &"\u{ff}".repeat(MAX_PIECE))).is_ok());
        // What was refused, and not more of it than that.
        let why = parse_event(&with("m", &"x".repeat(5000))).unwrap_err();
        assert!(why.0.len() < 100, "{why}");
    }

    fn updated(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        let mut m = map(&[("event", "updated"), ("ok", "false"), ("version", "0.0.6")]);
        for (k, v) in pairs {
            m.insert(k.to_string(), v.to_string());
        }
        m
    }

    #[test]
    fn reads_the_end_of_an_update() {
        assert_eq!(
            parse_event(&updated(&[("ok", "true"), ("resend", ""), ("why", "")])),
            Ok(WatchEvent::Updated(Updated {
                ok: true,
                version: "0.0.6".into(),
                resend: vec![],
                why: String::new(),
            }))
        );
        // The lines to send again, in order and each once, whatever order
        // they came in; no resend or why at all is none.
        let Ok(WatchEvent::Updated(u)) = parse_event(&updated(&[("resend", "20,3,10,3")])) else {
            panic!()
        };
        assert_eq!(
            (u.ok, u.resend, u.why),
            (false, vec![3, 10, 20], String::new())
        );
        let Ok(WatchEvent::Updated(u)) = parse_event(&updated(&[("why", "test")])) else {
            panic!()
        };
        assert_eq!(u.why, "test");
        let many = (1..=MAX_RESEND)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(",");
        assert!(parse_event(&updated(&[("resend", &many)])).is_ok());
        // A preview's version, and one in the old style.
        assert!(parse_event(&updated(&[("version", "0.0.6.42.3")])).is_ok());
        assert!(parse_event(&updated(&[("version", "0.05")])).is_ok());
    }

    #[test]
    fn refuses_an_update_answer_that_isnt_right() {
        let too_many = (0..=MAX_RESEND)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let huge = "1,".repeat(200_000);
        let mut no_ok = updated(&[]);
        no_ok.remove("ok");
        let mut no_version = updated(&[]);
        no_version.remove("version");
        for bad in [
            updated(&[("ok", "yes")]),
            updated(&[("ok", "")]),
            updated(&[("ok", "TRUE")]),
            updated(&[("version", "")]),
            updated(&[("version", &"9".repeat(33))]),
            updated(&[("version", "0.0.6\n")]),
            updated(&[("version", "\u{e9}")]),
            updated(&[("resend", "1,")]),
            updated(&[("resend", ",1")]),
            updated(&[("resend", "1,,2")]),
            updated(&[("resend", "-1")]),
            updated(&[("resend", "+1")]),
            updated(&[("resend", " 1")]),
            updated(&[("resend", "1.5")]),
            updated(&[("resend", "123456")]),
            updated(&[("resend", "99999999999999999999999")]),
            updated(&[("resend", "\u{661}")]),
            updated(&[("resend", &too_many)]),
            updated(&[("resend", &huge)]),
            updated(&[("why", "Test")]),
            updated(&[("why", "no room")]),
            updated(&[("why", &"x".repeat(17))]),
            updated(&[("why", "\u{e9}")]),
            no_ok,
            no_version,
        ] {
            assert!(parse_event(&bad).is_err(), "{:.80?}", bad);
        }
        // What was refused, and not more of it than that.
        let why = parse_event(&updated(&[("resend", &huge)])).unwrap_err();
        assert!(why.0.len() < 100, "{why}");
        let why =
            parse_event(&updated(&[("resend", &format!("1,{}", "2".repeat(5000)))])).unwrap_err();
        assert!(why.0.len() < 100, "{why}");
    }

    #[test]
    fn reads_the_watchs_messages() {
        // sync.js, send(): Android Integration prints a blank line, then this.
        let line = r#"{"t":"intent","target":"broadcastreceiver","action":"com.cbishopvelti.beep.WATCH","extra":{"event":"busy","f":"beeptest.1.csv"},"package":"com.cbishopvelti.beep"}"#;
        let extras = extras_from_line(line).unwrap();
        assert_eq!(extras["event"], "busy");
        assert_eq!(extras["f"], "beeptest.1.csv");
        // After the console's prompt, with a number for a string.
        let extras = extras_from_line(&format!(
            ">{}\r",
            r#"{"t":"intent","target":"broadcastreceiver","action":"com.cbishopvelti.beep.WATCH","extra":{"event":"logend","f":"beeptest.json","len":216}}"#
        ))
        .unwrap();
        assert_eq!(extras["len"], "216");
        for line in [
            "",
            ">",
            r#"{"t":"status","bat":87,"chg":0}"#,
            r#"{"t":"intent","target":"broadcastreceiver","action":"other.app","extra":{"event":"x"}}"#,
            r#"{"t":"intent","target":"activity","action":"com.cbishopvelti.beep.WATCH","extra":{"event":"x"}}"#,
            r#"{"t":"intent","target":"broadcastreceiver","action":"com.cbishopvelti.beep.WATCH"}"#,
            "Uncaught SyntaxError: Got ')' expected EOF",
            "{not json",
        ] {
            assert_eq!(extras_from_line(line), None, "{line}");
        }
    }

    #[test]
    fn reads_the_history() {
        let h = br#"[{"t":1781344800000,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":139,"avg":120,"f":"beeptest.1781344800.csv"},
            {"t":1781258400000.4,"m":15,"l":3,"s":5,"d":360,"dur":150.6,"max":139,"avg":120,"f":"beeptest.1781258400.csv"},
            {"t":1,"m":20,"l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0,"f":"../x"},
            {"t":1,"m":20,"l":1,"s":1,"d":-20,"dur":9,"max":0,"avg":0,"f":"beeptest.3.csv"},
            {"t":1,"m":20,"l":1,"s":1,"d":"20","dur":9,"max":0,"avg":0,"f":"beeptest.4.csv"},
            {"t":1,"m":20,"l":1,"s":1,"dur":9,"max":0,"avg":0,"f":"beeptest.5.csv"},
            {"t":1e300,"m":20,"l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0,"f":"beeptest.6.csv"},
            {"t":2,"m":20,"l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0,"f":"beeptest.1781344800.csv"},
            {"t":3,"m":20,"p":2,"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.7.csv"},
            {"t":3,"m":15,"p":0,"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.8.csv"},
            {"t":3,"m":20,"p":6,"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.9.csv"},
            {"t":3,"m":20,"p":1.4,"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.10.csv"},
            {"t":3,"m":20,"p":"1","l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.11.csv"},
            {"t":3,"m":20,"p":-1,"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.12.csv"},
            {"t":3,"m":20,"p":null,"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.13.csv"},
            null, 5, "x"]"#;
        let entries = parse_history(h).unwrap();
        assert_eq!(entries.len(), 4);
        // No p (before the Speeds setting) is the standard speeds; 0, 1
        // and 2 are taken, nothing else.
        assert_eq!(
            entries.iter().map(|e| e.p).collect::<Vec<_>>(),
            [0, 0, 2, 0].map(Prog::Preset)
        );
        assert_eq!(entries[2].f, "beeptest.7.csv");
        assert_eq!(entries[3].f, "beeptest.8.csv");
        assert_eq!(
            entries[0],
            crate::store::Entry {
                f: "beeptest.1781344800.csv".into(),
                t: 1_781_344_800_000,
                m: 20,
                p: Prog::STANDARD,
                l: 7,
                s: 3,
                d: 1080,
                dur: 400,
                max: 139,
                avg: 120,
                late: None,
                tm: 0,
            }
        );
        assert_eq!((entries[1].t, entries[1].dur), (1_781_258_400_000, 151));
        assert_eq!(parse_history(b"[]"), Ok(vec![]));
        for bad in [&b"{}"[..], b"", b"[", b"\xff", b"null"] {
            assert!(parse_history(bad).is_err(), "{bad:?}");
        }
        let big = format!("[{}]", " ".repeat(MAX_HISTORY as usize));
        assert!(parse_history(big.as_bytes()).is_err());
        let deep = format!("{}{}", "[".repeat(30_000), "]".repeat(30_000));
        assert!(parse_history(deep.as_bytes()).is_err());

        // Any course and custom speeds (a watch with the live link).
        let h = br#"[{"t":3,"m":18,"p":[8.5,0.25],"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.20.csv"},
            {"t":3,"m":18,"p":[8.5],"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.21.csv"},
            {"t":3,"m":18,"p":[1,0.25],"l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.22.csv"},
            {"t":3,"m":18,"p":"8.5+0.25","l":4,"s":1,"d":540,"dur":200,"max":0,"avg":0,"f":"beeptest.23.csv"}]"#;
        let entries = parse_history(h).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            (entries[0].m, entries[0].p),
            (18, Prog::custom(8.5, 0.25).unwrap())
        );

        // A custom table, as its text in a string (only canonical ones).
        let h = br#"[{"t":3,"m":20,"p":"t8.5x7;9x8;9.5x8","l":2,"s":3,"d":200,"dur":90,"max":0,"avg":0,"f":"beeptest.30.csv"},
            {"t":3,"m":20,"p":"t8.50x7","l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0,"f":"beeptest.31.csv"},
            {"t":3,"m":20,"p":"t8.5x7;","l":1,"s":1,"d":20,"dur":9,"max":0,"avg":0,"f":"beeptest.32.csv"}]"#;
        let entries = parse_history(h).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].p.text(), "t8.5x7;9x8;9.5x8");
    }

    fn live(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        let mut m = map(&[
            ("event", "live"),
            ("st", "run"),
            ("f", "beeptest.1781344800.csv"),
            ("end", ""),
            ("m", "20"),
            ("p", "0"),
            ("gps", "false"),
            ("t", "-2.31"),
            ("bpm", "0"),
            ("gs", ""),
        ]);
        for (k, v) in pairs {
            m.insert(k.to_string(), v.to_string());
        }
        m
    }

    #[test]
    fn reads_live_events() {
        assert_eq!(
            parse_event(&live(&[])),
            Ok(WatchEvent::Live(Live::Run(LiveRun {
                mt: false,
                mw: false,
                f: "beeptest.1781344800.csv".into(),
                m: 20,
                p: Prog::STANDARD,
                gps: false,
                t: -2.31,
                bpm: 0,
                gs: None,
                sh: None,
                ps: None,
                miss: None,
                late: None,
                tm: 0,
            })))
        );
        let Ok(WatchEvent::Live(Live::Run(r))) = parse_event(&live(&[
            ("t", "83.07"),
            ("bpm", "152"),
            ("gs", "11.4"),
            ("gps", "true"),
            ("m", "18"),
            ("p", "8.5+0.25"),
        ])) else {
            panic!()
        };
        assert_eq!(
            (r.t, r.bpm, r.gs, r.gps, r.m, r.p),
            (
                83.07,
                152,
                Some(11.4),
                true,
                18,
                Prog::custom(8.5, 0.25).unwrap()
            )
        );
        // A test on a custom table.
        let Ok(WatchEvent::Live(Live::Run(r))) = parse_event(&live(&[("p", "t8.5x7;9x8;9.5x8")]))
        else {
            panic!()
        };
        assert_eq!(r.p.text(), "t8.5x7;9x8;9.5x8");
        assert!(parse_event(&live(&[("p", "t8.5x7;9x8;")])).is_err());
        // No gs at all is none, and so is one the phone can't show (the
        // watch sends whatever its GPS says, toFixed(1)): the event stands.
        let mut no_gs = live(&[]);
        no_gs.remove("gs");
        for e in [
            no_gs,
            live(&[("gs", "1234.5")]),
            live(&[("gs", "-1.0")]),
            live(&[("gs", "x")]),
        ] {
            let Ok(WatchEvent::Live(Live::Run(r))) = parse_event(&e) else {
                panic!("{e:?}")
            };
            assert_eq!((r.gs, r.t), (None, -2.31), "{e:?}");
        }
        let Ok(WatchEvent::Live(Live::Run(r))) = parse_event(&live(&[("gs", "999.9")])) else {
            panic!()
        };
        assert_eq!(r.gs, Some(999.9));
        // Idle: the end of a test names it, any other has nothing.
        let idle = |f: &str, end: &str| {
            map(&[
                ("event", "live"),
                ("st", "idle"),
                ("f", f),
                ("end", end),
                ("m", ""),
                ("p", ""),
                ("t", ""),
            ])
        };
        assert_eq!(
            parse_event(&idle("", "")),
            Ok(WatchEvent::Live(Live::Idle { f: None, end: None }))
        );
        assert_eq!(
            parse_event(&idle("beeptest.9.csv", "saved")),
            Ok(WatchEvent::Live(Live::Idle {
                f: Some("beeptest.9.csv".into()),
                end: Some(Ended::Saved)
            }))
        );
        assert_eq!(
            parse_event(&idle("beeptest.9.csv", "cancelled")),
            Ok(WatchEvent::Live(Live::Idle {
                f: Some("beeptest.9.csv".into()),
                end: Some(Ended::Cancelled)
            }))
        );
        assert!(parse_event(&map(&[("event", "live"), ("st", "idle")])).is_ok());
        for bad in [
            live(&[("st", "")]),
            live(&[("st", "running")]),
            live(&[("f", "")]),
            live(&[("f", "../x")]),
            live(&[("f", "beepphone.1.csv")]),
            live(&[("m", "4")]),
            live(&[("p", "6")]),
            live(&[("gps", "")]),
            live(&[("t", "")]),
            live(&[("t", "1e3")]),
            live(&[("t", "+1")]),
            live(&[("t", "NaN")]),
            live(&[("t", "inf")]),
            live(&[("t", "-")]),
            live(&[("t", "1.")]),
            live(&[("t", "200000")]),
            live(&[("bpm", "")]),
            live(&[("bpm", "-1")]),
            live(&[("bpm", "1000")]),
            live(&[("bpm", "72.5")]),
            idle("x", ""),
            idle("", "maybe"),
            map(&[("event", "live")]),
        ] {
            assert!(parse_event(&bad).is_err(), "{bad:?}");
        }
    }

    /// 0.0.14 says `shift` "1" (anything else is no): it moves a test's
    /// start when asked ([`shift_line`]), and says so in `live`'s `sh`.
    #[test]
    fn shift_in_state_its_line_and_its_answer() {
        let mut s = state();
        let shift = |e: &BTreeMap<String, String>| match parse_event(e) {
            Ok(WatchEvent::State(st)) => st.shift,
            other => panic!("{other:?}"),
        };
        assert!(!shift(&s));
        for (v, want) in [("1", true), ("0", false), ("", false), ("true", false)] {
            s.insert("shift".into(), v.into());
            assert_eq!(shift(&s), want, "{v:?}");
        }
        assert!(EXTRAS.contains(&"shift") && EXTRAS.contains(&"sh"));
        // The line: d with 2 decimals, within 2 s; n to 999.
        assert_eq!(
            shift_line(-0.075, 1),
            "\u{10}GB({\"t\":\"beeptest-shift\",\"d\":-0.07,\"n\":1})\n"
        );
        assert_eq!(
            shift_line(0.2, 3),
            "\u{10}GB({\"t\":\"beeptest-shift\",\"d\":0.20,\"n\":3})\n"
        );
        assert_eq!(
            shift_line(-7.0, 5000),
            "\u{10}GB({\"t\":\"beeptest-shift\",\"d\":-2.00,\"n\":999})\n"
        );
        // The answer: a live with sh, "<n>:<moved>".
        let sh = |v: &str| match parse_event(&live(&[("sh", v)])) {
            Ok(WatchEvent::Live(Live::Run(r))) => Ok(r.sh),
            Ok(other) => panic!("{other:?}"),
            Err(e) => Err(e),
        };
        assert_eq!(sh("1:-0.08"), Ok(Some((1, -0.08))));
        assert_eq!(sh("999:2.00"), Ok(Some((999, 2.0))));
        assert_eq!(sh("0:0"), Ok(Some((0, 0.0))));
        for bad in [
            "", "1", ":0", "1:", "1:2.5", "1000:0", "-1:0", "1:0:0", "1:1e0", "a:0",
        ] {
            assert!(sh(bad).is_err(), "{bad:?}");
        }
        // And none on any other live.
        match parse_event(&live(&[])) {
            Ok(WatchEvent::Live(Live::Run(r))) => assert_eq!(r.sh, None),
            other => panic!("{other:?}"),
        }
    }

    /// 0.0.33 says `pause` "1": it pauses a test when asked, and says so in
    /// `live`'s `ps`.
    #[test]
    fn pause_in_state_its_lines_and_its_answer() {
        let mut s = state();
        for (v, want) in [(None, false), (Some("1"), true), (Some("0"), false)] {
            if let Some(v) = v {
                s.insert("pause".into(), v.into());
            }
            match parse_event(&s) {
                Ok(WatchEvent::State(st)) => assert_eq!(st.pause, want, "{v:?}"),
                other => panic!("{other:?}"),
            }
        }
        assert!(EXTRAS.contains(&"pause") && EXTRAS.contains(&"ps"));
        assert_eq!(
            pause_line(1, 95.2),
            "\u{10}GB({\"t\":\"beeptest-pause\",\"n\":1,\"at\":95.20})\n"
        );
        assert_eq!(
            resume_line(2, 12.3),
            "\u{10}GB({\"t\":\"beeptest-resume\",\"n\":2,\"d\":12.30})\n"
        );
        let ps = |v: &str| match parse_event(&live(&[("ps", v)])) {
            Ok(WatchEvent::Live(Live::Run(r))) => Ok(r.ps),
            Ok(other) => panic!("{other:?}"),
            Err(e) => Err(e),
        };
        let at = |n, at| Ok(Some(PauseState { n, at }));
        assert_eq!(ps("1:95.20"), at(1, Some(95.2)));
        assert_eq!(ps("2:"), at(2, None));
        assert_eq!(ps(""), Ok(None));
        for bad in ["1", ":", ":5", "a:5", "1:x", "1:-1", "1:1:1", "1234567:1"] {
            assert!(!matches!(ps(bad), Ok(Some(_))), "{bad:?}");
        }
    }

    /// 0.0.17's counting: `state`'s `mt` and `mw`, `live`'s, and the line
    /// that sets them.
    #[test]
    fn how_auto_stop_counts_in_state_live_and_its_line() {
        let mut s = state();
        let get = |e: &BTreeMap<String, String>| match parse_event(e) {
            Ok(WatchEvent::State(st)) => (st.mt, st.mw),
            other => panic!("{other:?}"),
        };
        assert_eq!(get(&s), (None, None), "a watch app without them");
        for (v, want) in [
            ("1", Some(true)),
            ("0", Some(false)),
            ("", None),
            ("true", None),
        ] {
            s.insert("mt".into(), v.into());
            s.insert("mw".into(), v.into());
            assert_eq!(get(&s), (want, want), "{v:?}");
        }
        assert!(EXTRAS.contains(&"mt") && EXTRAS.contains(&"mw"));
        let run = |pairs: &[(&str, &str)]| match parse_event(&live(pairs)) {
            Ok(WatchEvent::Live(Live::Run(r))) => (r.mt, r.mw),
            other => panic!("{other:?}"),
        };
        assert_eq!(run(&[]), (false, false), "from before them");
        assert_eq!(run(&[("mt", "1"), ("mw", "")]), (true, false));
        assert_eq!(run(&[("mt", ""), ("mw", "1")]), (false, true));
        assert_eq!(
            late_line(true, false),
            "\u{10}GB({\"t\":\"beeptest-set\",\"mt\":true,\"mw\":false})\n"
        );
    }

    /// 0.0.29's countdown: `state`'s `cd`, and the line that sets it.
    #[test]
    fn the_countdown_in_state_and_its_line() {
        let mut s = state();
        let cd = |e: &BTreeMap<String, String>| match parse_event(e) {
            Ok(WatchEvent::State(st)) => st.cd,
            other => panic!("{other:?}"),
        };
        assert_eq!(cd(&s), None, "a watch app without it");
        for (v, want) in [
            ("1", Some(1)),
            ("60", Some(60)),
            ("0", None),
            ("61", None),
            ("", None),
            ("3.5", None),
        ] {
            s.insert("cd".into(), v.into());
            assert_eq!(cd(&s), want, "{v:?}");
        }
        assert_eq!(
            cd_line(10),
            "\u{10}GB({\"t\":\"beeptest-set\",\"cd\":10})\n"
        );
        assert_eq!((cd_line(0), cd_line(99)), (cd_line(1), cd_line(60)));
        assert!(start_line(20, Prog::STANDARD, false, 45).contains("\"cd\":45"));
    }

    /// How long a step back of alternating levels the watch app takes: none
    /// without `alt` (before 0.0.27), 100% without `altmax` (before 0.0.32).
    #[test]
    fn alternating_levels_in_state() {
        let mut s = state();
        let alt = |e: &BTreeMap<String, String>| match parse_event(e) {
            Ok(WatchEvent::State(st)) => st.alt,
            other => panic!("{other:?}"),
        };
        s.insert("altmax".into(), "200".into());
        assert_eq!(alt(&s), 0);
        s.insert("alt".into(), "1".into());
        for (v, want) in [("200", 200), ("150", 150), ("", 100), ("999", 100)] {
            s.insert("altmax".into(), v.into());
            assert_eq!(alt(&s), want, "{v:?}");
        }
        s.remove("altmax");
        assert_eq!(alt(&s), 100);
        assert!(EXTRAS.contains(&"alt") && EXTRAS.contains(&"altmax"));
    }

    /// 0.0.15's turn detection: `state`'s `miss` (Auto stop, 0 to 5),
    /// `live`'s `miss` and `late`, a history entry's `late`, and the line
    /// that sets it. What isn't right is as none: the rest stands.
    #[test]
    fn auto_stop_in_state_live_the_history_and_its_line() {
        let mut s = state();
        let miss = |e: &BTreeMap<String, String>| match parse_event(e) {
            Ok(WatchEvent::State(st)) => st.miss,
            other => panic!("{other:?}"),
        };
        assert_eq!(miss(&s), None, "a watch app without it");
        for (v, want) in [
            ("0", Some(0)),
            ("2", Some(2)),
            ("5", Some(5)),
            ("6", None),
            ("", None),
            ("-1", None),
            ("02", Some(2)),
            ("2.0", None),
            ("x", None),
        ] {
            s.insert("miss".into(), v.into());
            assert_eq!(miss(&s), want, "{v:?}");
        }
        assert!(EXTRAS.contains(&"miss") && EXTRAS.contains(&"late"));
        let run = |pairs: &[(&str, &str)]| match parse_event(&live(pairs)) {
            Ok(WatchEvent::Live(Live::Run(r))) => (r.miss, r.late),
            other => panic!("{other:?}"),
        };
        assert_eq!(run(&[]), (None, None), "from before it");
        assert_eq!(run(&[("miss", ""), ("late", "")]), (None, None), "off");
        assert_eq!(run(&[("miss", "0"), ("late", "")]), (None, None), "off");
        assert_eq!(
            run(&[("miss", "2"), ("late", "")]),
            (Some(2), None),
            "can't tell yet"
        );
        assert_eq!(run(&[("miss", "2"), ("late", "0")]), (Some(2), Some(0)));
        assert_eq!(run(&[("miss", "3"), ("late", "2")]), (Some(3), Some(2)));
        assert_eq!(run(&[("miss", "9"), ("late", "abc")]), (None, None));
        assert_eq!(
            miss_line(3),
            "\u{10}GB({\"t\":\"beeptest-set\",\"miss\":3})\n"
        );
        assert_eq!(miss_line(8), miss_line(MAX_MISS));
        let h = br#"[{"t":1781344800000,"m":20,"l":4,"s":2,"d":500,"dur":300,"max":170,"avg":150,"f":"beeptest.1781344800.csv","late":2},{"t":1781258400000,"m":20,"l":3,"s":1,"d":300,"dur":200,"max":0,"avg":0,"f":"beeptest.1781258400.csv"}]"#;
        let e = parse_history(h).unwrap();
        assert_eq!((e[0].late, e[1].late), (Some(2), None));
    }

    /// 0.0.11 says `edit` "1" (anything else is no); its history entries
    /// may carry an edited score (`el`, `es`, and `ed`, which the phone
    /// doesn't need), read beside the recorded one, which reads as it did
    /// before the edits: a phone from before them reads the same entry, the
    /// fields it doesn't know ignored, and keeps syncing.
    #[test]
    fn edits_in_state_and_the_history() {
        let mut s = state();
        let edit = |e: &BTreeMap<String, String>| match parse_event(e) {
            Ok(WatchEvent::State(st)) => st.edit,
            other => panic!("{other:?}"),
        };
        assert!(!edit(&s));
        for (v, want) in [("1", true), ("0", false), ("", false), ("true", false)] {
            s.insert("edit".into(), v.into());
            assert_eq!(edit(&s), want, "{v:?}");
        }
        assert!(EXTRAS.contains(&"edit"));
        let h = br#"[{"t":3,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.1.csv","el":5,"es":2,"ed":680},
            {"t":3,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.2.csv"},
            {"t":3,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.3.csv","el":0,"es":0,"ed":0},
            {"t":3,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.4.csv","el":9,"es":0},
            {"t":3,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.5.csv","el":21,"es":17},
            {"t":3,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.6.csv","el":5},
            {"t":3,"m":20,"l":7,"s":3,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.7.csv","el":5.5,"es":2},
            {"t":3,"m":15,"p":3,"l":2,"s":3,"d":150,"dur":60,"max":0,"avg":0,"f":"beeptest.8.csv","el":17,"es":14},
            {"t":3,"m":15,"p":3,"l":2,"s":3,"d":150,"dur":60,"max":0,"avg":0,"f":"beeptest.9.csv","el":18,"es":1}]"#;
        let edited = parse_history_edited(h).unwrap();
        let old = parse_history(h).unwrap();
        assert_eq!(
            old.len(),
            9,
            "every entry, as a phone from before the edits reads them"
        );
        assert_eq!(
            edited.iter().map(|(e, _)| e.clone()).collect::<Vec<_>>(),
            old
        );
        assert!(
            old.iter()
                .all(|e| (e.l, e.d) == (if e.m == 15 { (2, 150) } else { (7, 1080) }))
        );
        let at = |level, shuttle| Some(tables::Score { level, shuttle });
        assert_eq!(
            edited.iter().map(|(_, s)| *s).collect::<Vec<_>>(),
            [
                at(5, 2),
                None,
                at(0, 0),
                // 9.0 is level 9 reached (8.11, as a watch keeps it); 21.17
                // isn't a score (21 has 16), nor half of one.
                at(9, 0),
                None,
                None,
                None,
                // The police test's own table: 17.14 is its top.
                at(17, 14),
                None,
            ]
        );
    }

    /// A watch app before 0.0.19 scored a level run to its end as its last
    /// shuttle (7.10): read as the next level's 0 (8.0), as it scores now.
    #[test]
    fn a_level_run_to_its_end_is_the_next_ones_0() {
        let h = br#"[{"t":3,"m":20,"l":7,"s":10,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.1.csv","el":6,"es":10,"ed":980},
            {"t":3,"m":20,"l":8,"s":0,"d":1080,"dur":400,"max":0,"avg":0,"f":"beeptest.2.csv"},
            {"t":3,"m":20,"l":21,"s":16,"d":4940,"dur":1321,"max":0,"avg":0,"f":"beeptest.3.csv"}]"#;
        let e = parse_history_edited(h).unwrap();
        let at = |level, shuttle| tables::Score { level, shuttle };
        let score = |i: usize| at(e[i].0.l, e[i].0.s);
        assert_eq!((score(0), e[0].1), (at(8, 0), Some(at(7, 0))));
        assert_eq!((score(1), e[1].1), (at(8, 0), None));
        assert_eq!(score(2), at(21, 16), "the last level's end stays");
    }
}
