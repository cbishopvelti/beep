# Developing Beep Test

- User guide (also the App Loader's "Read more"): [README.md](../README.md)
- Tests: `npm test` in a headless emulator, see [tests/README.md](../tests/README.md)

## How it's built

| File | On the watch | What it does |
|---|---|---|
| `lib.js` | `beeptest` (module) | The test engine: level tables (for any course and speeds), the countdown, cues, HR/GPS logging, results. The schedule is a pure function of time since the start, so it never drifts and can be resumed. |
| `boot.js` | `beeptest.boot.js` | On every app load, resumes a test in progress (or counting down) from `beeptest.state.json`, so it keeps running at the clock, and passes the phone app's messages to `beeptest.sync`. |
| `sync.js` | `beeptest.sync` (module) | The watch's side of the sync with the Beep Test phone app, and of its live view of a test (The watch link, below). Only loaded when the phone sends something or connects, or there's something to tell it. |
| `widget.js` | `beeptest.wid.js` | Shows `level.shuttle` and heart rate on the clock while a test runs (the seconds to go while one counts down). |
| `app.js` | `beeptest.app.js` | The screens and menus. |
| `interface.html`, `beeplog.js` | (App Loader only) | The download page: turns a log into TCX or CSV. |
| `app-icon.js`, `app.png` | `beeptest.img` (the launcher's icon); `app.png` in the App Loader | The Rings logo: the Test page's three rings and a heart. `node tools/icon.js` draws both, and the phone's launcher, themed and notification icons, from one geometry: change it there, not in the files it writes. The watch's is drawn pixel by pixel in its 8 colours, on a black disc so it reads on either theme. |
| `android/` | (the phone) | The Beep Test phone app: Rust and egui, its own tests, and the Gradle project for the APK. Its files are listed in [android/README.md](../android/README.md). |
| `server/` | (a computer) | The Beep server: Elixir, Phoenix and Hologram on an embedded bdb. Results synced from the phones, accounts, and the phone app's versions built and installed over adb. See [server/README.md](../server/README.md). |
| `tests/` | (not installed) | The emulator tests ([tests/README.md](../tests/README.md)), and in `tests/fixtures/` the files both the watch's and the phone's tests read (below). |

Data on the watch: `beeptest.json` (past results, the last 30),
`beeptest.settings.json` (`m` course, `p` speeds, `gps`, `miss` Auto stop, `mt` and `mw` how it counts (true, or absent: late beeps in the whole test, warnings only), `tm` treadmill mode (`lib.js` `tmSet`, absent until set), `cd` the countdown in seconds (`lib.js` `cdSet`, 1 to 60, absent until set), `sn`, the tag of the last `beeptest-set` taken (below; absent until one has one), `al`, how alternating levels last did (`"2x50"`), and `cm` and `cp`, the
last custom course and speeds the phone set, which the menu offers again),
`beeptest.state.json` (the test in progress or counting down), `beeptest.sync.json` (results deleted on the watch, for the phone, and what the phone has said it knows: `police`, `presets`, `table`, `edit`, `alt`),
`beeptest.xfer` (only between a `load()` that cut a transfer to the phone off
and the boot code that follows it) and one `beeptest.<start time>.csv` StorageFile per test with a line a second.

## The watch link

The phone app (`android/`) keeps every result and heart rate log, and stays
in sync with the watch: results and logs come off the watch by themselves,
a delete on either side deletes on both, and the course (any length), the
speeds (a preset or custom) and GPS speed can be set from the phone. Its
Test page runs a test in step with the watch: started or stopped on either,
both follow, and the phone hears how it's going once a second (the live
link, below). It talks to the watch through Bangle.js Gadgetbridge,
as blink does, or directly over Bluetooth (the same lines both ways).

**Phone to watch.** A line `\x10GB(<json>)\n`, ASCII only (anything outside
0x20..0x7e is written as `\uXXXX`): broadcast as `com.banglejs.uart.tx` with
the extra `line`, which Gadgetbridge passes on, or written to the UART over
the direct link. Android Integration sets up `GB()`, and `beeptest.boot.js`
wraps it (boot files run in name order, so `android` comes first): it takes
every message whose `t` starts with `beeptest-` and passes the rest on.
Android Integration must not see Beep Test's messages: it `console.log`s any
type it has no handler for ("GB Unknown", pretty-printed over several lines),
the console is the Bluetooth link, and Gadgetbridge pops up "Malformed JSON
from Bangle.js" for a printed line that starts with `{`
(`tests/console.test.js` checks the console stays quiet).

| `t` | Fields | What the watch does |
| --- | --- | --- |
| `beeptest-sync` | `del`: log file names of results deleted on the phone (may be absent); `n`: a string of digits (at most 20) naming this sync (may be absent); `police`: 1, this phone app knows the UK police test, `p` 3 (from the phone app that has it; may be absent); `presets`: how many presets this phone app knows, `p` 0 to `presets` - 1 (5 from the phone app with 8.5, 9.0, 9.5..., `p` 4; may be absent); `table`: 1, this phone app knows custom tables (from the phone app that makes them; may be absent); `edit`: 1, this phone app edits scores (from the phone app that does; may be absent); `alt`: 1, this phone app knows alternating levels (from the phone app that has them; may be absent); `iv`: 1, this phone app knows interval training (the same) | Deletes each named result (its history entry and its log; never the running test's), then answers `state`, echoing `n`. `police` 1, the most `presets` said, `table` 1, `edit` 1, `alt` 1 and `iv` 1 are kept for good in `beeptest.sync.json` (written when they say more than before): from then on `state` carries a `p` below that many presets, or a table (below). |
| `beeptest-get` | `f`: file name, `at`: byte offset to start from (default 0) | Sends that file from `at` as `log` pieces, then `logend`. `f` is a log (`beeptest.<digits>.csv`, a StorageFile) or `beeptest.json` (the history). One transfer at a time: a new `get` replaces one in progress (which ends without a `logend`). While a test is running it answers `busy` instead, since reading storage must not delay the cues, and a test that starts during a transfer stops it with `busy` too. A file that isn't there (or any other name) answers `logend` with `len` `-1`. |
| `beeptest-set` | `m`: the course, a whole number of metres from 5 to 100; `gps`: true or false; `miss`: Auto stop, the beeps missed in a row that stop a test, a whole number from 0 (off) to 5 (from 0.0.15; the phone sends it only to a watch whose `state` has `miss`); `tm`: treadmill mode, a whole number, these added up: 1 on (no turn detection, each level's incline shown), 2 the incline counts braking (twice the work), 4 it adds air resistance (the drag ½ ρ CdA v² as a slope for the body weight), 8 × (1 + a fixed incline in tenths of a percent, 0 to 150; 0 for each level's own, worked out), and 2048 × the body weight in kg (30 to 200; 0 for 70), and 1048576 (2^20) × the 5% steps of the braking 2 counts (1 to 19; 0 for all of it; kept while 2 is off), and 524288 (2^19) for no buzz or beep each shuttle, only each level's (from 0.0.20; the phone leaves it out to an older watch app, which would refuse the whole `tm`). Only the phone sets the options, the fixed incline and the weight; the watch's menu turns 1 on and off and keeps the rest (from 0.0.16, to a watch whose `state` has `tm`; `lib.js` `tmSet`, `incline`, `tmFixed`, `tmKg`); `mt` and `mw`: true or false, Auto stop counts late beeps in the whole test, not in a row, and only warns, never stopping a test (from 0.0.17, to a watch whose `state` has them); `cd`: the countdown before a test started on the watch, a whole number of seconds from 1 to 60 (from 0.0.29, to a watch whose `state` has `cd`); `p`: the speeds, in their JSON form (below: a preset's index, `[start, inc]`, a custom table's string, or alternating levels' (`"a2x50:0"`, from 0.0.27, to a watch whose `state` has `alt`), or interval training's (`"i4x240x180"`, from 0.0.37, to a watch whose `state` has `iv`)); `sn`: the phone's tag for this change, a string of 1 to 20 digits, each one new and higher than its last (from 0.0.25, to a watch whose `state` has `sn`); each optional | Saves them to `beeptest.settings.json` (each one that isn't valid is left as it was; a custom course or speeds (`[start, inc]` or a table) are kept as `cm` and `cp` too; `p` 3, the police test, makes `m` 15 whatever `m` says, and an `m` other than 15 without a `p` takes the police test back to `p` 0), emits `Bangle.emit("beeptest", {type: "settings"})` so an open app shows them, then answers `state`. A valid `sn` is saved with them, and every `state` from then on says it, until the next: the phone tells from it which of its changes a `state` includes (its answers to a few quick changes arrive after the last one, and aren't changes made on the watch). |
| `beeptest-live` | `on`: true or false | True: the phone shows its Test page. Answers `live` now, then sends `live` on every change (a test armed, started, stopped, cancelled, ended) and every second while a test counts down or runs. The phone says it again every 5 s; the watch stops 15 s after the last, on `"on":false` (no answer), or when the phone disconnects. With no test nothing periodic is sent. Anything but true or false is ignored. |
| `beeptest-start` | `m`, `p`, `gps` (and `miss`, `mt`, `mw`, `tm`) as `beeptest-set`; `cd`: seconds to the start, a whole number from 0 to 60 (before 0.0.29, to 10: the phone counts down no longer with a watch whose `state` has no `cd`; anything else: 3), for this test alone, not saved | Saves `m`, `p` and `gps` as `beeptest-set` does, then starts a test with the settings `cd` seconds from now (the countdown, below), unless one is counting down or running already (then nothing starts). Either way it turns the live link on (as `beeptest-live`) and answers `live` and `state`, in either order. If Beep Test isn't on the watch's screen, it opens it 0.3 s later (the boot file resumes the test armed in storage), so the runner sees the countdown. |
| `beeptest-edit` | `f`: a result's log file name; `l` and `s`: the score the runner says they reached, level and shuttle, whole numbers (both, or neither) | Keeps the score on that result's history entry as `el` and `es`, and `ed`, the metres it gives (the shuttles of the levels before `el`, plus `es`, times the result's course: the police test's on 15 m), beside the recorded `l`, `s` and `d`, which never change. Without `l` and `s`, or with the recorded score, takes the edit off. Refused (nothing written): a score the result's own test can't have (0.0, or a level from 1 to its last and a shuttle from 1 to that level's shuttles, on its own `p`: the standard test to 21.16, the police test to 13.12, a table to its last level's last shuttle), half a score, numbers that aren't whole, and a result the history hasn't got (nor the running test's, which isn't in it yet). Taken while a test runs, as a delete is, its result's shuttles read without touching the running test's table (`lib.js` `counts()`; from 0.0.12, where an edit made the next cue work that table out again). Emits `Bangle.emit("beeptest", {type: "edit"})` so an open app's start screen shows it. No answer: the phone sends a `beeptest-sync` after its edits, and its `state` says the new `hist`. From 0.0.11. |
| `beeptest-stop` | `cancel`: true (may be absent) | Stops and saves the test, as the watch's own Stop & save does (in its countdown: cancels it). With `cancel` true, cancels it: no result, its log deleted. Turns the live link on and answers `live` (and `state` when it stopped a test). |
| `beeptest-shift` | `d`: seconds to move the start by, a number from -2 to 2 (less than 0: sooner); `n`: a whole number from 0 to 999 (anything else: 0) | Moves the start of the test counting down by `d`, so that it starts when the phone's does: the countdown's buzzes and the start follow, and the log notes it as a `clock` line (as a change of the watch's clock, which is what it is to the export). Nothing is moved when no test is counting down (none, or one already started), when the move would leave less than 0.05 s to the start, or when `d` isn't a number in range. Turns the live link on and answers `live` at once, with `sh` (`"<n>:<d>"`, or `"<n>:0"` when nothing was moved); the second's `live` goes on from that one. From 0.0.14 (`state`'s `shift`). |
| `beeptest-pause` | `n`: the pause's number in this test, a whole number from 1; `at`: where the test is paused, seconds since its start | Pauses the running test as of `at`: no buzzes, no log samples (the heart rate is kept aside, in RAM, at most 120 readings of it) and no turn detection, and the screens show it as it was then. Its clock runs on underneath. Nothing happens to a test counting down, or for an `n` it has had. Paused for an hour (`PAUSE_MAX`), the test is stopped and saved as of `at`. Turns the live link on and answers `live`, with `ps`. From 0.0.33 (`state`'s `pause`). |
| `beeptest-resume` | `n`: the pause's number; `d`: seconds to move the start later by, from 0 | Pause `n` is over. With `d` as long as the pause was, the test goes on from where it was paused (the log notes the move as a `clock` line); with 0, from where it would be had it never been paused (the heart rate kept aside goes into the log, and its average and highest, so there's no hole). The beep it goes on to can't be missed (turn detection). Answers `live`, with `ps`. From 0.0.33. |

**Watch to phone.** A Gadgetbridge intent message, which Gadgetbridge
broadcasts when Allow Intents is on, sent as blink's watch app does:
`require("android").gbSend(m)` when Android Integration is there, else an
empty line and then the JSON with `Bluetooth.println`.

```json
{"t":"intent","target":"broadcastreceiver","package":"com.cbishopvelti.beep",
 "action":"com.cbishopvelti.beep.WATCH","extra":{"event":"state", ...}}
```

Extras are all strings, as Gadgetbridge puts them on the intent. Nothing
is sent when no phone is connected (`NRF.getSecurityStatus().connected`).

| `event` | Extras | When |
| --- | --- | --- |
| `state` | `v` (the version installed, from `beeptest.info`), `m` (the course, `"20"`, `"15"`, `"18"`...), `gps` (`"true"` or `"false"`), `run` (the log file name of the test running or counting down, or `""`), `hist` (`"<length>:<crc>"` of the history as the phone gets it, `"0:0"` when there's none), `del` (log file names of results deleted on the watch, comma-separated, newest last, at most 30; `""` when none), `n` (the `n` of the `beeptest-sync` this answers; `""` in any other `state`, and for an `n` that isn't 1 to 20 digits), `p` (the speeds in their text form, `"0"`, `"8.5+0.25"` or a table, `"t8.5x7;9x8"`, read as the app reads them: the standard ones, `"0"`, unless the setting is valid; a preset past the first three only once a phone has said it knows it in a `beeptest-sync` (`presets`, or `police` for `p` 3), a table only once one has said `table` 1, alternating levels only once one has said `alt` 1, interval training only once one has said `iv` 1, and left out before that), `live` (`"1"`: this watch app has the live link and takes any course and custom speeds; from 0.0.7), `police` (`"1"`: it takes the UK police test, `p` 3; from 0.0.8), `presets` (how many presets it takes, `p` 0 to `presets` - 1: `"5"` from 0.0.9, with 8.5, 9.0, 9.5..., `p` 4), `table` (`"1"`: it takes custom tables; from 0.0.10) `edit` (`"1"`: it keeps a score edited on the phone, `beeptest-edit`; from 0.0.11) `shift` (`"1"`: it takes `beeptest-shift`; from 0.0.14) and `miss` (Auto stop, `"0"` off to `"5"`, `"2"` unless set: turn detection; from 0.0.15, and its presence says the watch app has it) and `tm` (treadmill mode, `"0"` to `"7"` as `beeptest-set`'s, `"6"` unless set; from 0.0.16, and its presence says the watch app has it) and `mt` and `mw` (Auto stop counts late beeps in the whole test, and only warns: `"1"` or `"0"`; from 0.0.17, and their presence says the watch app has them) and `sn` (the `sn` of the last `beeptest-set` that had one, in any `state`, a change made on the watch since included; `""` before the first; from 0.0.25, and its presence says the watch app has it) and `alt` (`"1"`: it takes alternating levels; from 0.0.27), `altmax` (the longest step back it takes, percent of its level, `"200"`; from 0.0.32, 100 without it) and `cd` (the countdown before a test, `"1"` to `"60"` seconds, `"3"` unless set; from 0.0.29, and its presence says the watch app has it) and `bat` (the battery now, percent, `"0"` to `"100"`) and `chg` (`"1"` while it's charging, else `"0"`; both from 0.0.30) and `pause` (`"1"`: it takes `beeptest-pause` and `-resume`; from 0.0.33) and `iv` (`"1"`: it takes interval training; from 0.0.37) | The answer to `beeptest-sync` and `beeptest-set`. Also sent unasked when a test is armed or starts, ends or is cancelled, when a result is deleted on the watch, when Course, Speeds, GPS speed or Auto stop is changed on the watch, 3 s after a phone connects (after Android Integration's own hello), and half a second after a `load()` that cut a transfer off (below). |
| `live` | `st` (`"run"`: a test counting down or running; `"idle"`: none), `f` (`run`: the test's log file name, its identity; `idle`: the test that just ended, on the one event sent when it ends, else `""`). `run` only: `m` (`"18"`), `p` (text form), `gps` (`"true"` or `"false"`), `t` (seconds since the test's start when this was sent, 2 decimals, negative in the countdown: `"-2.31"`, `"83.07"`), `bpm` (heart rate now, rounded; `"0"` when there's none, as at the start of a countdown until the sensor gives one: a test doesn't take the last one's reading), `gs` (GPS speed, km/h with 1 decimal, whatever the GPS says; `""` with no fix or GPS speed off; the phone shows none for one it can't use, 1000 km/h or more), `miss` (the test's Auto stop, `"2"`; `""` with it off) and `late` (the late beeps that count now: in a row, or with `mt` in the whole test, `"0"`, `"1"`; `""` while the watch can't tell the runner's turns yet, or with Auto stop off; both from 0.0.15), `tm` (on a treadmill, with no turn detection, its setting, `"7"`; else `""`; from 0.0.16), `mt` and `mw` (`"1"`: the test's Auto stop counts in the whole test, warns only; else `""`; from 0.0.17), `ps` (`"<n>:<at>"`: paused, by pause `n`, at `at` seconds, 2 decimals, while `t` counts on; `"<n>:"`: pause `n` is over; `""`: never paused; from 0.0.33). `idle` only: `end` (`"saved"` or `"cancelled"` on the event sent when a test ends, with its `f`; else `""`). On the answer to a `beeptest-shift` only: `sh` (`"<n>:<d>"`: its `n`, and the seconds the start was moved, 2 decimals, `"1:-0.08"`; `"1:0"` when it wasn't; `t` is by the moved start) | While the live link is on (`beeptest-live`): the answer to `beeptest-live`, `-start`, `-stop` and `-shift`; when a test is armed, starts (at 0), is stopped, cancelled or ends (from the watch or the phone), or a beep is missed (turn detection); and every second while one counts down or runs. |
| `log` | `f`, `at` (where this piece starts in the file), `crc` (`E.CRC32` of `d`), `d` (the piece: up to 1000 bytes of the file, as text) | A piece of the file asked for, in order, one per 50 ms timer tick so the watch stays responsive. |
| `logend` | `f`, `len` (the file's length in bytes, or `-1` if it isn't there) | After the last piece. Also `-1` when the file being sent is deleted (on the watch, or by a sync). A transfer stops with nothing sent when the phone disconnects. |
| `busy` | `f` | A `beeptest-get` while a test is running: nothing is sent; ask again after the next `state` (which comes when the test ends). |
| `updated` | `ok` (`"true"` or `"false"`), `version` (the version being installed), `resend` (line numbers of the update to send again, comma-separated, counting from 0; `""` when none), `why` (`"test"`, `"storage"` or `""`) | Sent by the update's own code, not by `sync.js`: the end of an update from the phone (below), or a refusal. |

CRCs are `E.CRC32` as an unsigned decimal, the same number as zlib's
`crc32` of the same bytes. The history goes as `JSON.stringify` of
`beeptest.json`, not the file's own bytes: `Storage.writeJSON` leaves the
quotes off keys (`{t:1781344800000,m:20,...}`), which a JSON parser on the
phone refuses. `hist` is the length and CRC of that same text, so the phone
compares it with what it fetched last. A history entry is
`{t (ms), m, p, l, s, d (m), dur (s), max, avg, f}` (see `lib.js` `stop`;
`p`, the speeds in their JSON form, a table as its string, only from an
engine that has them, and absent means 0, the standard speeds; `late`,
the late beeps that counted when the test ended (in a row, or with `mt` in the whole test), from 0.0.15; `tm`
the treadmill setting when it ran on one, from 0.0.16), and results are known by their log's
file name `f`. An entry whose score was edited on the phone (from 0.0.11,
`beeptest-edit`) has `el`, `es` and `ed` after `f`: the edited level,
shuttle and distance, which the watch's screens show (`7.3*`, the
recorded score under it on the result screen) and the phone's
summaries, Best and chart use, while `l`, `s` and `d` stay as recorded
(a phone app from before edits reads the entry as it always did,
ignoring them). The log is never changed. A log's start line is `start,<ms>,<tz offset>,<course>` and,
from an engine with speed progressions, `,<p>` after that, in the text
form: the phone reads it, and `beeplog.js` (so the TCX and CSV) ignores it.

**Courses and speeds.** A test is its course `m`, a whole number of metres
from 5 to 100, and its speeds `p`: one of `lib.js`'s presets (`PROGS`: 0,
the standard 8, 9, 9.5... km/h; 1, 8, 8.5, 9...; 2, 8.5, 9.5, 10...; 3,
the UK police 15 m test, `POLICE`, below; 4, 8.5, 9, 9.5..., from 0.0.9),
or custom, `[start, inc]`: `start` km/h at level 1 (3 to 25) and `inc` more at
each level (0 to 5), so level `l` is `start + inc * (l - 1)`. Each is
rounded to 2 decimals (`Math.round(x * 100) / 100`, and -0 is 0) before
it's checked. There are 21 levels. Shuttles per level are `lib.js`'s
`TESTS` tables for the standard speeds on 20 and 15 m, and otherwise the
fewest that make the level last over a minute (`Math.floor(60 /
shuttleTime) + 1`); the phone's `tables.rs` works them out with the same
arithmetic in the same order (`tables.json`, below, holds it to that).

The police test (`p` 3) isn't a progression but a table, in one place on
each side (`lib.js` `POLICE_T`, `android/src/tables.rs` `POLICE_TABLE`):
17 levels, each with its shuttles and its seconds a shuttle, always on
15 m (`courseFor(m, p)`, `tables::course_for`, give 15 for it whatever
`m` is; the course everywhere a test's course is worked out).

| level | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| shuttles | 7 | 8 | 8 | 8 | 9 | 9 | 10 | 10 | 10 | 11 | 11 | 12 | 12 | 13 | 13 | 13 | 14 |
| seconds | 6.826 | 6.429 | 6.075 | 5.752 | 5.47 | 5.213 | 4.976 | 4.757 | 4.561 | 4.377 | 4.21 | 4.049 | 3.907 | 3.777 | 3.648 | 3.534 | 3.42 |

A shuttle's time is the table's; the speed shown is `15 * 3.6 / seconds`
to one decimal (`7.9`); `speed(l, 3)` is that unrounded, for anything that
wants it. The times are measured from the College of Policing's own
recording (5.4, 35 shuttles, 525 m, 215.71 s, is the standard for
officers). Preset 5 (`POLICE_DOC`, from 0.0.24) is the same test on the
times the College prints for levels 1 to 5 (6.9, 6.4, 6.1, 5.6, 5.5 s).
Each one's results are compared only with its own. The text form is `"3"`
(`"5"`), the JSON `3` (`5`); a valid preset is 0 to 5. A new preset or
table also goes in the server's `server/lib/beep/results/test_type.ex` and
`results.ex`.

**Custom tables** (from 0.0.10) are made on the phone (its levels table,
edited level by level) and run as they are: 1 to 21 levels, each a speed
in km/h (3 to 25, at most 2 decimals) and a number of shuttles (1 to 99),
on any course (5 to 100 m; `courseFor` is the course). A shuttle takes
`m * 3.6 / speed` s, as for the other progressions. A table has one form
everywhere, text and JSON alike: `t`, then the levels joined with `;`,
each `<speed>x<shuttles>`, the numbers as JavaScript's `String()` writes
them (`"t8.5x7;9x8;9.5x8"`; the speeds are whole hundredths: `k / 100`).
It has no comma, quote or space, so it's the same in a phone line
(`"p":"t8.5x7;9x8"`), `state`'s and `live`'s `p`, the settings file (`p`,
and `cp`), a history entry's `p` and the log's start line's fifth field;
at most 189 characters (21 levels of `24.99x99`). It is valid only in that
form, the one both sides write: it must parse and print back to itself
(`lib.js` `prog`: each speed is `Math.round(x * 100) / 100` of what it
reads, which must be 3 to 25 and print as written; each shuttle count a
whole number 1 to 99 printed as written; nothing else, no empty level, no
more than 21). So `t8.50x7`, `t8.5x7;`, `t2.99x7`, `t8.5x0`, `t8.5x100`
and 22 levels are refused, like any other bad value (the watch keeps the
setting it had). Two results ran the same test only if their `m` and `p`
strings match. The watch keeps a table as its string everywhere it's
stored (a history of 30 tables is 30 strings, not 30 parsed tables), and
the engine keeps only the last one it parsed (the running test's: its
levels' speeds and shuttles, and the level starts its `table()` works
out). Its screens say `Custom table` where they name the speeds, Speeds
offers the one the phone set last as `Table`, and the Results list says
`table` where it would say the course (as `police` for the police test).

**Alternating levels** (from 0.0.27) are part of the speeds, so a result's
`p` says how it alternated and no other field is needed: the string
`a<back>x<percent>:` and the speeds' own text form after it, `"a2x50:0"`,
`"a3x40:8.5+0.25"`, `"a2x50:t8.5x7;9x8"`. It has 1 to 20 levels back and
1 to 200 percent (to 100 before 0.0.32), canonical only, as a table's is (`lib.js` `parseA`,
`withAlt`, `base`, `alt`; `tables.rs` `Alt`, `Prog::with_alt`,
`Prog::base`, `Prog::alt`; the server's `test_type.ex`). A preset past
the ones a phone knows can't come in this way: it says `presets` too.
After each new level from 2 to the last but one comes a step back, to
level `max(1, level - back)` for `floor((shuttles * percent + 50) / 100)`
shuttles, at least 1. `table()`'s `q` (`tables.rs` `stages`) is the levels
in the order they're run. `position()` says when it's in a step back
(`up`, the level run before it; `back_from` on the phone), in which a
test scores that level run to its end, `(up + 1).0`. A score's shuttles
in all count the steps back before it. The log's level column is the
level being run, so a step back is a lap of its own in the TCX and a row
of its own in the result's levels; on the server's by-level heart rate
page it's part of the level before it. The settings keep `al`, how it
alternated last (`"2x100"`), for the menu's switch; the phone keeps the
same in `test.json` (`alt`).

**Interval training** (from 0.0.37) is a `p` too, a string of its own:
`i<intervals>x<hard part, s>x<recovery, s>`, with `x<warm-up, s>` after it
when it has one, `"i4x240x180x600"`. 1 to 20 intervals, 30 to 1200 s hard,
30 to 600 s of recovery, 60 to 1800 s of warm-up, three hours in all
at the most, canonical only (`lib.js` `parseI`; `tables.rs` `Intervals`;
the server's `test_type.ex`). To the engine it's a test whose every level
is an interval, of two shuttles that aren't as long: 0 the hard part, 1
the recovery. The warm-up is level 0, of one shuttle, before them. So live events, pausing, history entries and logs carry it
with no new fields: `l` is the interval and `s` 1 once its hard part is
run, and `l - 1 + (s > 0)` how many were (none in level 0). It runs on past those planned,
to as many as fit in three hours. The last one planned has no recovery: the one it goes on to
(still `s` 1 of that level) is shown as the start of the next, an extra one (`Intervals::of_part`,
`app.js` `drawInterval`, from 0.0.38; the three hours count it all the same). There is no course (`m` is left as it
is), speed or distance (`d` 0), and `tm` and `miss` are 0. A log has a
sample at each part's start, and its export (`beeplog.js`, `beeplog.rs`)
a lap a part, a recovery's `Resting`. On the phone and the server every
session is one test type whatever its `p` (`store::INTERVALS`), with no
best and no place on the progress chart by level. By heart rate it has one
(`chart::Metric`, the server's `Graph.by`), the hard parts' average from
the log (`beeplog::hard_average`, `Beep.Heart.hard_average`).

A preset keeps its index for good (results, logs and both sides' settings
have it), so a new one goes on the end of `PROGS` (and `tables.rs`
`PROGRESSIONS`), and `PROGS.length` is how many there are. The watch's
Mode menu and the phone's Settings show them by their speeds, not their
index (`app.js` `speeds`, `tables.rs` `SHOWN`): 8, 9 / 8, 8.5 / 8.5, 9 /
8.5, 9.5 / the police test, then the custom speeds (or table).
Where `p` travels as text (`state`'s and `live`'s `p`, the log's start
line) a preset is its index (`"0"`) and custom speeds `<start>+<inc>` with
the numbers as JavaScript's `String()` writes them (`"8.5+0.25"`,
`"10+0"`); as JSON (`beeptest-set`, `beeptest-start`, history entries,
`beeptest.settings.json`) a number or `[start, inc]`. A table is its
string in both. The watch's menu
offers the presets, 20 m and 15 m, and the last custom ones the phone set:
custom values are entered on the phone only.

Either side may be the older one. A watch app from before 0.0.7 (no `live`
in its `state`) takes only 20 or 15 m and a preset, and doesn't know the
live link: the phone sends it none of that. One from before 0.0.8 (no
`police`) doesn't know `p` 3, which it would take as the standard speeds:
the phone sends it only the 15 m, says on Settings that the watch app is
too old for the police test, and runs a police test alone. One from before 0.0.9 (no
`presets`, or fewer than 5) doesn't know `p` 4 either: the same goes for that. One from before the Speeds
setting has no `p` in its `state` and ignores one (the phone shows its
Speeds choice only when the watch's `state` has a `p`), and a phone from
before the speeds reads results as if on the standard ones. A phone app
from before the police test refuses a whole `state` with a `p` it doesn't
know, so all syncing would stop while the watch is on the police test (or
on `p` 4 with a phone from before that): the watch leaves `p` out of
`state` while it's on a preset the phone hasn't said it knows. The phone
says how many presets it knows in every `beeptest-sync` (`presets`, and
`police` 1 for a 0.0.8 watch, which reads only that); a phone that says
only `police` 1 (the police build) knows `p` 0 to 3, and one that says
neither 0 to 2. Such a phone reads a `state` without `p` as a watch with
only the standard speeds. It still refuses the `live` events of a test on
a preset it doesn't know (it can't follow one) and skips those results in
the history (they come on the first sync after the phone app is updated
that fetches the history again: after the watch's next test or delete).
The next preset needs no new flag: it goes on the end of `PROGS` and
`PROGRESSIONS`, and the two counts carry it. Custom tables have a flag
of their own the same way: a watch from 0.0.10 says `table` `"1"` in
`state`, and the phone sends a table only to such a watch (to an older
one it stays pending, Settings says the watch app needs updating, with
the update button, and the Test page runs it alone); every `beeptest-sync`
of a phone that knows tables says `"table":1`, which the watch keeps, and
until then the watch leaves a table out of `state` (live events and
history entries carry it all the same: such a phone refuses those `live`
events and skips those results, as for a preset it doesn't know).

**Alternating levels** (from 0.0.27) have the flag `alt` in the same two
places, and work as a table does: a watch without it is never sent one,
and a phone that hasn't said `alt` 1 gets a `state` without its `p`.
How long a step back the watch takes is `state`'s `altmax`, `"200"` from
0.0.32; a longer one than that (or than 100 percent, without it) stays the
phone's alone.

**Interval training** (from 0.0.37) has the flag `iv` in the same two places, and works as they do.

**Edited scores** (from 0.0.11) work the same way round. A watch that
keeps them says `edit` `"1"` in `state`, and the phone sends
`beeptest-edit` only to such a watch. An edit made on the phone is
pending until the watch's history shows it (`el` and `es` the same, or,
for one taken off, none): the phone sends each pending edit, then a
`beeptest-sync` with an `n` of its own, on the edit and on every `state`
from such a watch while no test runs, and the history fetched on the
answer settles them (fetched even when its `hist` is the one the phone
has: an edit the watch already had leaves it as it was). The phone always wins: while an edit is pending, a
history without it doesn't undo it; once it's settled, the phone
follows the history (an edit made with another phone, say). To an older
watch an edit stays pending (it shows the recorded score) and goes once
the watch is updated. Every `beeptest-sync` of a phone that edits says
`"edit":1`, which the watch keeps in `beeptest.sync.json`; nothing on the
watch depends on it yet (a phone from before edits ignores `el`, `es`
and `ed`, so the history carries them whatever the phone). A test run on
the phone alone (`beepphone.<digits>.csv`) is edited on the phone only.

**The live link.** The phone says `beeptest-live` every 5 s while its Test
page shows or a test counts down or runs there, as long as the app is on
screen (so the watch stops streaming 15 s after it goes to the background,
and a stop on the watch is still heard when the runner has gone back to
Results). If the watch doesn't answer a `beeptest-start` within 3 s, the
phone runs the test alone and sends `beeptest-stop` with `cancel` after it,
so a start that reaches the watch late is undone. Closing the phone app
(swiped away in Recents) during a test sends `beeptest-stop` first (with
`cancel` in the countdown), so the watch doesn't run on alone; Back or Home
only hides the app, and the test goes on (`android/README.md`, "Closing
the app").
The watch keeps that in `sync.js`'s RAM only (no storage writes): a
`load()` ends it, and the phone's next `beeptest-live` starts it again.
Each `live` is cheap to make (`lib.js` `info()`, no table work), and one
due within 60 ms of a cue waits until 30 ms after it, so the buzzes stay on
time. The phone works out the test's timeline from `t` (received time
minus `t`, keeping the earliest) and the rest from its own tables; see
`android/README.md`.

**Whose clock.** A test started on the watch is the watch's: the phone
follows it, late by the delay of the quickest `live` it has heard. A test
started on the phone is the phone's, when the watch takes `beeptest-shift`
(`state`'s `shift`): the watch starts its countdown when `beeptest-start`
arrives, so later than the phone by the link's delay, and the phone has it
move its start back. The phone can't see the watch's clock, only when
messages come: an answer's `t` was read after the phone sent what it
answers and before the phone heard it, so the watch's start is between
`sent - t` and `heard - t` on the phone's clock. The phone asks for a move
of the middle of that to its own start (`d`, to the hundredth of a
second), the answer (`sh`) narrows it again, and it asks again if the
middle is still more than 0.03 s off, at most 3 times and not in the last
half second before the start. That leaves the two starts within half the
difference between the link's delay one way and the other. If a move
isn't answered in 2 s, or the middle is still more than 0.1 s off when no
more can be asked (an answer to the start that took most of the
countdown), the phone follows the watch instead, as with a watch app from
before 0.0.14. `live`'s `t` is rounded to the nearest hundredth (and never
`"-0.00"`). A followed test that a `state` no longer lists in
`run` ended on the watch even if no `live` said so: the phone takes its
score from the history the sync brings, not from its own clock.

**Pausing.** Only the phone pauses a test (`beeptest-pause`), but either can
go on with it: the watch's menu has Resume (`d` as long as the pause) and
Rejoin (`d` 0) while it's paused. Each side's clock runs on meanwhile, so
Rejoin is nothing but the end of the pause, and Resume moves the start
later. The phone says a pause or its end again when a `live` more than 2 s
after doesn't have it in `ps`, takes no time from a `live` that doesn't
agree with it, and follows a watch whose `ps` says a pause is over that the
phone thinks isn't (its `t` says which way it went on).

**A start in the future (the countdown).** `require("beeptest").start(m,
{gps, p, start})` with `start` (ms, as `Date.now()`) ahead writes the state
and the log's start line at once, turns the heart rate monitor (and GPS)
on, buzzes briefly on each whole second before the start and gives the
level cue at 0 (the first buzz at once, however long writing the state and
the log took). Each test's log is named for the second of its start, or
the second after the last test's name if that's taken (a test cancelled
and started again within the second), so `f` names one test.
`status().t` is negative until then; no samples are logged
and no heart rate is counted before 0. `cancel()` works at any time, and
`stop()` before 0 is a cancel. The boot file resumes a test still counting
down after a `load()` (and one whose start went by during the `load()` is
cued late, within a second, with a sample at 0; once past 0, a later
restart without an app change is judged by the log, as for any test), and the clock being set
moves the start with it as during a test. The app's own Start uses it (the
`cd` setting ahead, 3 s at first) and draws its countdown from `status()`, so a test armed from the
phone shows the same; its button and a swipe right cancel it, a long press
leaves it counting down at the clock. Everything that asks whether a test
is running (`active()`, the widget, `state`'s `run`, `busy`) counts one
counting down.

Deleting a result on the watch (its Results menu, or Delete on the App
Loader's download page) records the log's file name in `beeptest.sync.json`
(`{"del":[...]}`, the last 30, with `"police":1`, `"presets":5`, `"table":1` and `"edit":1` once a phone said them), which is what `state`'s `del` reports. A delete
the phone asked for isn't recorded there. The Results menu finds the result
to delete by its file name in the history as it is then, since the phone may
have deleted others while the menu was open.

A `load()` on the watch (back to the clock, a message opening) clears every
timer and `sync.js` with them, so a transfer stops with no `logend`. Its
`E.on("kill")` writes the file's name to `beeptest.xfer` first, and the boot
code that runs next erases it and sends `state` half a second later: that
starts the phone's next round, which asks for the rest from what it has.
Without it, a sync with the phone app closed (nothing ticks there) would wait
for the next test.

A line sent while no watch is connected is dropped (Gadgetbridge drops
what it can't deliver), and a `state` the watch sends unasked (on
connecting, a test ending) says nothing about the deletes. So with deletes
pending the phone answers a `state` with a `beeptest-sync` carrying them and
an `n` of its own, and only the `state` that echoes that `n` can settle
them: a history fetched then that doesn't list them, or the same `hist` for
one the watch had already forgotten (whose log file `lib.js` keeps until a
delete erases it). Any other `state` (its `n` is `""`) has the sync sent
again, with a new `n`. A watch app from before `n` sends `state` with no
`n` at all: the phone then takes the first `state` within 10 s of such a
sync as its answer.

The phone's side (when it syncs, how it resumes a log from the size of what
it has, what it checks) is in `android/README.md`.

### Updating the watch app

The phone app carries the Beep Test of its own commit and can put it on the
watch (its Watch page, the Watch app row: "Install Beep Test &lt;version&gt;",
the version it carries, when the watch has never said which it has, "Update the watch app" when it has an
older one, "Send it again" when it has the same). It works over either link,
on a watch with any earlier Beep Test or none, as blink's update does.

**What it sends.** `npm run watch-app` (`tools/install.js --phone`,
`installJson`) writes `android/src/watch-app.json`, `{id, version, code}`,
and the app embeds it (`include_str!`). `code` is console lines, each
starting with `\x10` (echo off):

| Line | What it does on the watch |
| --- | --- |
| 0, the set-up | Its code in base64 with its CRC32, `(function(b,c){...})("<base64>",<crc>)`, run only if the CRC matches: nothing else checks this line (the end checks the files' bytes, not their names or the code that copies them), so a lost byte that left it still JavaScript would run another installer. Damaged, it does nothing and the watch says nothing. Then it refuses (`updated`, `ok` `"false"`, `why` `"test"`) while a test is running (`beeptest.state.json` is there, or the loaded engine's `active()`), and (`why` `"storage"`) when Storage hasn't room for the spare file and the copies. Otherwise shows "Updating Beep Test", makes the spare file `beeptest.upd` (in `metadata.json`'s `data`, so an uninstall removes it) and waits for the rest. |
| 1 to n, the pieces | `BU.p="<i> <crc> <base64>"`: piece `i` (line `i + 1`) of the files one after another (compacted: no comments), then `beeptest.info` exactly as the App Loader writes it. Each piece is written to `beeptest.upd` only if its CRC32 (base 36) matches. |
| n + 1, the end | `BU.e=1`: with a piece missing, answers `resend` with those lines and waits. With all there, refuses if a test has started meanwhile; otherwise checks each file's CRC, stops the running app (its code is about to be replaced: kill handlers, timers, watches, listeners and the cached `beeptest` modules), compacts Storage if it must, copies the files over Beep Test's own, writes `beeptest.xfer`, erases the spare, answers `ok` `"true"` and reloads. The reload rebuilds the boot code and the widget cache, as after an App Loader install, and the new boot code says `state` to the phone. |

Base64 has no quotes, brackets or comment marks, so a lost byte spoils its
own line and nothing after it. Nothing outside `beeptest.upd` is written
until every piece is there, and no data file (the history, the settings,
the running test, `beeptest.sync.json`, the logs) is ever written. A watch
left waiting (30 s with nothing more) erases the spare and reloads, keeping
the Beep Test it had, and the next boot erases a spare left behind.

**The phone's side** (`android/src/watch_app.rs`, `Updater`): Ctrl-C on its
own first (a line the console was part way through is dropped), then all of
the lines in one send a second later. Then it waits for `updated`, for 30 s
plus a second per 400 bytes: `resend` has it send those lines and the end
again; no answer, or one asking for nothing, has it send Ctrl-C and all of
it again; it gives up after 8 tries, or after 2 when the watch has said
nothing at all about this update (nothing is listening: Gadgetbridge with
Allow Intents off, say, which 8 tries would take a quarter of an hour to
show). `why` ends it with the reason on the Watch page, and the page can
stop it (Stop the update). A failure is over, on the page, once the watch
says it has that version after all, if it hadn't before. While it's on its way the sync's lines wait (Sync watch is off,
a `state` is taken but its `get` waits); it syncs once it's over. The
phone's button is off while the watch's last `state` names a running test.

The update needs the phone app open for the minute or two it takes: the
answers arrive through it, and it does the resending. A watch whose update
the phone stopped hearing cleans up by itself, as above.

To check it on the emulator, `tests/update.test.js` installs from
`watch-app.json` onto an empty watch, over 0.03 (0.0.3; from its commit, so CI
checks out the whole history) and over the current app, with lines lost
and corrupted, the set-up or every piece lost, a byte lost anywhere in the
set-up (all of it installed, or nothing), nobody finishing, a test
running and a full Storage; the data files must come through byte for byte.
It fails, with the command to run, when `watch-app.json` isn't what the
watch's files make now, and so does GitHub (`test.yml`).

**Shared fixtures.** Both sides' tests read the same files in
`tests/fixtures/`, so a change to the link on one side that the other
doesn't expect fails a test:

| File | Written by | Read by |
| --- | --- | --- |
| `phone-lines.txt`: one of each line the phone sends, exactly as `android/src/link.rs` builds them | `android/tests/fixtures.rs`, which fails when it's out of date | `tests/fixtures.test.js`: the watch reads every line |
| `watch-lines.txt`: what the watch prints for a scripted exchange, one message a line | `tests/fixtures.test.js`, which fails when the watch prints something else | `android/tests/fixtures.rs`: fed through the phone's link and sync engine, it must leave the results and logs the exchange carried |
| `beeplog/`: logs (`<name>.log`) and what `beeplog.js` makes of them (TCX, TCX without low-confidence readings, CSV, and `expected.json`; for three of them, a score edited on the phone too: the result text and `<name>.edited.tcx`, whose notes say it) | `node tests/fixtures/beeplog/make.js` | `android/tests/beeplog.rs`: the phone's port of `beeplog.js` must give the same, byte for byte |
| `tables.json`: `lib.js`'s `position` and `result` at the start of every shuttle of each course and speed progression | `node tests/fixtures/beeplog/make.js` | `android/tests/tables.rs`: the phone's port of the tables (`src/tables.rs`) must give the same numbers |
| `table-strings.json`: which custom table strings `lib.js` takes (with each valid one's levels) and which it refuses, and the table the phone makes of custom speeds at their first edit | `node tests/fixtures/beeplog/make.js` | `android/tests/tables.rs`: the phone takes and refuses the same, with the same levels, and makes those tables byte for byte; `tests/engine.test.js`: so does the emulator, and runs each made table as the custom speeds' levels |
| `update-watch.txt`: what the watch prints for an update from the phone that lost lines 3 and 10 and corrupted line 20 | `tests/update.test.js`, which fails when the watch prints something else | `android/tests/fixtures.rs`: the phone's updater must answer the first line with exactly those lines and the end, and take the second as installed |
| `android/src/watch-app.json` (not in `tests/fixtures/`: the app embeds it): the update the phone sends | `npm run watch-app` | `tests/update.test.js` sends it to the watch, as it is |

After a change that's meant, write the file again on the side that
changed, then run the other side's tests:

```sh
# the watch changed what it prints
BEEP_BLESS=1 node tests/run.js tests/fixtures.test.js
(cd android && cargo test --test fixtures)
# the phone changed a line it sends
(cd android && BEEP_BLESS=1 cargo test --test fixtures)
node tests/run.js tests/fixtures.test.js
# beeplog.js or lib.js's tables changed
node tests/fixtures/beeplog/make.js
(cd android && cargo test --test beeplog --test tables)
# the watch app changed (any file the update carries)
npm run watch-app
node tests/run.js tests/update.test.js
# the update's answers changed
BEEP_BLESS=1 node tests/run.js tests/update.test.js
(cd android && cargo test --test fixtures)
```

GitHub runs `make.js` on every pull request and fails if what it writes
isn't what's checked in, so a change to `beeplog.js` or the tables can't
leave the phone's ports behind.

The version in `watch-lines.txt`'s `state` lines is `metadata.json`'s, so
a new watch version means writing it again too. The exchange's history has
one result (B) as an engine with speed progressions writes it (`p` 1 in its
entry, and on its log's start line) and the others as one without them, so
the phone reads both. Its second half (from line 22) is the live link with
the app open, and only lines the phone sends, in the order and at about the
times it sends them: an 18 m course and custom speeds set, the Test page
opened, a test started from the phone 3 s ahead, its start moved 0.08 s
sooner 0.15 s on (`beeptest-shift`, as the phone asks when the start's
answer took that long) and cancelled from it just
under 2 s in, the page's repeat, GPS turned on, another test started 3 s
ahead with a GPS fix, moved 0.1 s sooner 0.2 s on, and stopped and saved 9 s in (`live` every second,
and at once for each repeat), then the new history and that test's log
fetched, and the page closed; then the police test set (15 m, `p` 3), started from
the phone 3 s ahead (one `live`, then the page closed, so no more), run
on the watch to its end after level 13, and its history and log fetched;
then a custom table (`t12x2;14.4x1;18x2`, three levels on 10 m: 3 s, 2.5 s
and 2 s a shuttle) set from the phone (its `state` has the table as `p`),
the Test page opened, a test on it started from the phone 3 s ahead and
run with the page open (`live` every second, the page's repeat every 4
s) to its end after level 3, 12.5 s in, its history and log fetched, and
the page closed; then A's score edited on the phone (5.2, recorded 7.3),
the `beeptest-sync` after it answered with the new `hist`, and the
history fetched with `el`, `es` and `ed` on A. Every `state` in it has
`table` `"1"`, `edit` `"1"` and `alt` `"1"`, and its first
`beeptest-sync` says `"table":1`, `"edit":1` and `"alt":1`. For that half the watch's clock is set to a
fixed time (`T0`), so its file names and times are the same in every run.
`android/tests/fixtures.rs` reads each of its events back to the values
the watch meant (`t` with 2 decimals, `p` as text, `gs`), and replays the
whole file through the phone's engine with the phone's own inputs (the
settings, the Test page, Start, Cancel, Stop & save): the phone must send
exactly the lines the script sent (its two `beeptest-shift` among them,
with the `d` the script has), keep both tests on its own time, and end
with the second's result and log stored.
`phone-lines.txt` has one of each line the phone sends, `beeptest-live`
(on and off), `-set` and `-start` (the standard speeds, custom speeds on
18 m, the police test, `p` 3, 8.5, 9.0, 9.5..., `p` 4, and a custom
table, 21 levels on 18 m; a set with the 3 level one on 20 m), every
`beeptest-sync` with `"table":1`, `"edit":1` and `"alt":1`, `beeptest-shift` (in a
countdown), `beeptest-edit` (an edit,
then the same result's edit taken off),
and `-stop` (and with `cancel`) included, in an order the watch can
follow: `tests/fixtures.test.js` checks what each does (the settings
taken, the countdown's first `live` with `t` at minus `cd`, the stop
saving and the cancel not). The watch reads numbers in any JSON spelling
(`8.0`, `0.50`), so the phone's builder may write them either way.
Its `beeptest-sync` carries the `n` the phone gives the sync it sends in
answer to the first `state` (`android/tests/fixtures.rs` `N`, from the
time it runs the exchange at), and the edit part's sync the one it gives
the sync after the edit (`EDIT_N`, from the fixed time it edits at):
change one and change the other.

**Trying it by hand.** With the phone on adb and Gadgetbridge connected:

```sh
# Does the watch answer? (a state intent arrives at the phone app)
adb shell "am broadcast -a com.banglejs.uart.tx --es line 'GB({\"t\":\"beeptest-sync\"})'"
# Does the phone app hear the watch? (as if the watch said state, with no history)
adb shell "am broadcast -a com.cbishopvelti.beep.WATCH -p com.cbishopvelti.beep --es event state \
  --es v 0.0.11 --es m 20 --es gps false --es run '' --es hist 0:0 --es del '' --es n '' --es p 0 --es live 1 --es police 1 --es presets 5 --es table 1 --es edit 1"
# Start a test on the watch from the phone's side, 5 s ahead, and stop it
adb shell "am broadcast -a com.banglejs.uart.tx --es line 'GB({\"t\":\"beeptest-start\",\"m\":18,\"p\":[8.5,0.25],\"gps\":false,\"cd\":5})'"
adb shell "am broadcast -a com.banglejs.uart.tx --es line 'GB({\"t\":\"beeptest-stop\"})'"
# What the phone app made of it (a refused event says why): every line of
# its process, whatever the tag (LOG_TAG, beep, is meant for them, but a
# phone may show them under android_main or android-activity; see
# android/README.md)
adb logcat --pid=$(adb shell pidof -s com.cbishopvelti.beep)
```

On the watch, with the Web IDE connected instead,
`GB({t:"beeptest-get",f:"beeptest.json"})` prints the history's pieces in
the console.

## Installing development builds

The watch takes one Bluetooth connection at a time, and doesn't show up to
connect to while a phone has it: disconnect it in Gadgetbridge first, or,
with the phone app's direct link on, turn that switch off (or the phone's
Bluetooth) and on again afterwards, since the phone takes the watch back as
soon as it's free.

**One click (easiest).** Open
[cbishopvelti.github.io/beep](https://cbishopvelti.github.io/beep/) in
Chrome or Edge, press **Connect**, pick the watch and press the install
(or update) button on Beep Test. It's the normal Bangle.js App Loader with
only Beep Test on it, rebuilt from main on every push by
[`.github/workflows/pages.yml`](../.github/workflows/pages.yml)
(`sh tools/build-loader.sh` builds the same thing locally into `_site/`).
The download page for the heart rate logs is there too: the download icon
next to Beep Test under *My Apps*.

The first time, GitHub Pages has to be switched on: in the repository's
Settings > Pages, set Source to **GitHub Actions**.

**Trying a pull request before it's merged.** Every open PR from a branch in
this repository gets its own install page at
`cbishopvelti.github.io/beep/pr-<number>/`, with a yellow banner saying
which PR it is. A bot comment on the PR links to it and is kept up to date.
The preview's version is main's plus one more number (`0.0.6.12.3` is 3 PR
commits on top of main's `0.0.6.12`), so the App Loader offers it as an
update, and main's next build after the merge as an update again. To go back
without merging, open the main page and press reinstall on Beep Test.
Previews rebuild on every push to the PR or to main and disappear when the
PR closes.

**App Loader from files.** Download this repository (Code, then Download ZIP)
and unzip it. Open the [App Loader](https://banglejs.com/apps/) in Chrome or
Edge and connect to the watch. On the **More...** tab, press **Install App from
Files** and select every file in the folder (it only takes the ones
`metadata.json` lists).

**Espruino Web IDE.** Run `npm run bundle` (Node 18 or later, no packages
needed), or download `beeptest-install` from the latest
[Emulator tests run](https://github.com/cbishopvelti/beep/actions/workflows/test.yml) on GitHub. Open the
[Web IDE](https://www.espruino.com/ide/), connect to the watch, paste
`dist/beeptest-install.js` into the editor on the right and press **Send to
Espruino**. It writes the files, adds Beep Test to the launcher and restarts
the clock. Sending it again updates the app. (This route has no download
page for the logs: use one of the App Loaders for that.)

## Testing on the watch

The emulator tests cover the logic, but these need the real watch. To get
partway into a test without running it, connect the Web IDE and type a line
from the table in the console (left side). It starts a test that began a
while ago.

| To test | Type |
|---|---|
| Level 2 starts (3 buzzes) in 10 s | `require("beeptest").start(20,{start:Date.now()-53000})` |
| Level 8 starts in 10 s, 20m | `require("beeptest").start(20,{start:Date.now()-432000})` |
| The end of level 21 (test complete) in 10 s | `require("beeptest").start(20,{start:Date.now()-1311000})` |
| 15m course, with GPS speed | `require("beeptest").start(15,{gps:true})` |
| 8.5, 9.5, 10.0... km/h speeds (`p` is 0, 1 or 2, as in the Mode menu) | `require("beeptest").start(20,{p:2})` |
| An 18m course, custom speeds 8.5 km/h and 0.25 more a level | `require("beeptest").start(18,{p:[8.5,0.25]})` |
| The UK police test (always 15m, whatever course is given), level 5 starts in 10 s | `require("beeptest").start(15,{p:3,start:Date.now()-183100})` |
| A custom table, three short levels on 10m (3, 2.5 and 2 s a shuttle), to its end in 12.5 s | `require("beeptest").start(10,{p:"t12x2;14.4x1;18x2"})` |
| A 10 s countdown (a buzz a second), then the start | `require("beeptest").start(20,{start:Date.now()+10000})` |

`require("beeptest").cancel()` throws away a test started this way. Disconnect the Web IDE
before a check that needs the watch on your wrist.

1. **Install.** Beep Test is in the launcher with its icon. Opening it shows
   the course and "Tap to start". No widget on the clock while idle.
2. **Start.** Press the button on the start screen: a menu opens and nothing
   buzzes. Back out, then tap the screen: a 3 s countdown, three buzzes and the
   test starts.
3. **Cues.** With the watch on your wrist, the single shuttle buzz and the
   triple level buzz are easy to tell apart without looking.
4. **Long press.** During a test hold the button about 1.5 s: the watch goes
   to the clock, the widget shows `level.shuttle` and heart rate, and the buzzes
   carry on. Unlock the watch and tap the widget: the test screen comes back. A short press (under 1 s) opens the menu instead.
   A swipe right on the test screen does the same as the long press.
5. **Stop & save.** Press the button, wait a few seconds, choose Stop & save:
   the result is the last shuttle completed when you pressed the button.
6. **Cancel test.** Asks first, then goes back to the start screen with no result.
7. **Export.** In the App Loader, the download icon lists the test; TCX
   imports into Strava or Garmin Connect with heart rate and one lap per level.
8. **GPS speed.** Outdoors, with GPS speed on, the bottom row shows a speed
   once there's a fix, and GPS goes off when the test ends.
9. **Phone app.** With the Beep Test phone app installed and Gadgetbridge
   connected (Allow Intents on), finish a test: it shows on the phone, with
   its heart rate, shortly after. Delete it on the watch (Results): it goes
   from the phone too. Change the course on the phone's Settings: the
   watch's start screen shows it. Start a test on the phone's Test page:
   the watch opens Beep Test and counts down with it, the buzzes and the
   phone's beeps together, and the phone shows the watch's heart rate.
   Stop it on the watch: the phone stops too. Edit a level in the phone's
   Levels (Mode on Custom): the watch's Mode says Table, and a test
   on it buzzes each level on the table's times.

## Releasing to the Bangle.js App Loader

To list Beep Test in the official App Loader (banglejs.com/apps), it goes
into the [espruino/BangleApps](https://github.com/espruino/BangleApps)
repository as `apps/beeptest/`. This repository stays the place it is
developed; a release copies the app's files across.

1. Bump `version` in `metadata.json` (three numbers, major.minor.patch with
   no leading zeros, such as `0.0.7`) and add a line for it at the end of
   `ChangeLog`, in the same `0.0.7: what changed` form. The App Loader shows
   that line as the release notes. (Versions up to 0.05 were written with two
   numbers; the ChangeLog now calls them 0.0.1 to 0.0.5, and the phone app
   reads a watch's two-number version that way too.)
2. If the screens changed, `npm run screenshots` retakes the pictures in
   `screenshots/` in the emulator.
3. `npm run store-check` runs BangleApps' own checks (`bin/sanitycheck.js`
   and its ESLint rules, which allow no warnings) on the app. CI runs it on
   every pull request too. Its ChangeLog check only reads two-number
   versions (it takes `0.0.6:` for `0.6`), so its "app version and ChangeLog
   don't agree" for Beep Test is a known error, passed over as upstream's own
   are, while `tools/store-check.sh` checks the two do agree itself.
4. In a fork of BangleApps, on a new branch from its `master`, copy the
   files in: `node tools/app-files.js <fork>/apps/beeptest` (it copies only
   what `metadata.json` uses, plus `ChangeLog`, `README.md`, the screenshots
   and the download page). Commit with an `AI-assisted` trailer if AI helped
   (their `AGENTS.md` asks for it, without naming the AI service), push, and
   open a pull request to `espruino/BangleApps` `master`.
5. Once it's merged it appears at
   [espruino.github.io/BangleApps](https://espruino.github.io/BangleApps/)
   (the development App Loader) straight away, and at
   [banglejs.com/apps](https://banglejs.com/apps/) when that is next
   refreshed.

Code in BangleApps is MIT licensed: submitting it there means agreeing to
that for the app.

The install page here (`cbishopvelti.github.io/beep`) keeps publishing
main as `<version>.<build>` (`0.0.6.12`), which the App Loader sees as newer
than the store's `0.0.6`, so a watch on development builds stays on them.

The App Loader orders versions its own way (`versionLess` in BangleApps'
`core/js/utils.js` adds up each number over 1000 to the power of its place),
so it reads `0.0.6` (0.000006) as older than `0.05` (0.005), and every 0.0.x
as older than any two-number one, builds included. A watch that
got an old-style version from the App Loader (`0.05`, or `0.04.40` from this
install page) isn't offered the update there: reinstall Beep Test from it
instead of updating. The phone app's Watch page does offer it, since
it reads `0.05` as `0.0.5`.
