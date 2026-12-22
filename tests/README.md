# Emulator tests

Headless Bangle.js 2 emulator tests for Beep Test, run in Node 22 or later
(the sync tests check CRCs with `zlib.crc32`).

## Setup

The tests need EspruinoWebIDE and BangleApps (with its Android Integration
app) checked out side by side.
`tests/setup-emulator.sh` does that in `$BANGLE_DIR` (default `/opt/bangle`):

```sh
BANGLE_DIR=~/bangle sh tests/setup-emulator.sh
```

## Running

```sh
npm test                                   # all tests/*.test.js
node tests/run.js tests/engine.test.js -v  # one file, with the watch's console
node tests/run.js --grep=cancel            # tests whose name contains "cancel"
BEEP_TEST_TIME=2026-06-15T23:58:00Z npm test   # run at another time of day
```

The whole suite takes about 75 seconds.

Set `BANGLE_DIR` if the emulator isn't in `/opt/bangle`. GitHub Actions runs
the same on every pull request (`.github/workflows/test.yml`).

## What's where

| File | What it tests |
| --- | --- |
| `engine.test.js` | The test engine (`lib.js`): timings, cues, results, resuming after an app change, cancel, heart rate and GPS logging; any course and custom speeds (the tables against values worked out in the test, what's valid, the text form); a start in the future (the countdown's buzzes, the first at once even when setting up took a while, cancel, stop before 0, an app change during it or across 0 and a restart without one long after, the clock set during it); a test started again within the second gets a name of its own; the UK police 15 m test (`p` 3): its table, its speeds and level starts, always 15 m, 5.4 at 215.1 s, results at stop times through it, and a run to its end after level 13; 8.5, 9.0, 9.5... (`p` 4): its speeds and its shuttles by the rule on 20, 15 and 18 m against values worked out in the test (first levels and last), and a test on it keeping it in its log, status and result; custom tables (`"t8.5x7;9x8"`, `TABLES` in `helpers.js`): every level's speed, shuttles and seconds a shuttle against the table's own numbers (compared exactly, on the watch), each level's start and the end after the last level on several courses, one level and 21, results at the boundaries, the bad strings refused one by one (22 levels, speed 2.99, shuttles 0 or 100, a trailing `;`, `8.50x7`...), the level-start cache asked about other progressions in turn, a test on one in its state, log, status and result across an app change, and one run to its end with every cue on the table's times. |
| `ui.test.js` | The screens and menus (`app.js`): tap to start, the countdown, the menus before and during a test, stop and cancel, the result screen; the menu with a custom course and speeds, and the screens that show them; the police test in Speeds ("Police 15m", which sets Course to 15m, and Course off 15m that puts Speeds back to 8, 9, so the pair is never impossible), and its start screen, countdown, running screen and result; 8.5, 9 (`p` 4) third in Speeds, in order of speed, kept by any course, and its start screen, countdown, running screen, result and Results; a custom table as `Table` in Speeds (kept as cp, any course keeps it, a bad one not offered), its screens ("Custom table", the level's own shuttles and the level bar, a one-shuttle level), Results' `table`, and its last level of 99 shuttles fitting and ending by itself; a score edited on the phone (`7.3*` in "Last:", Results and the result's menu, the result screen with the recorded score under it and the edited distance, and as recorded again once the edit is taken off). |
| `turns.test.js` | Turn detection and Auto stop (`lib.js`): a runner made up on the watch (the compass's reading as they face out and back, turning over 0.6 s, an arm swing and noise, at the firmware's 12.5 Hz), on time or early never late; falling behind, a warning (two short buzzes, the `miss` event, `live`'s `late` "1") and then a stop after 2 late in a row, scored to the beep before the first; dropping out and standing still, stopped two beeps on (three with Auto stop 3); one late beep then back on time, counted from 0 again; Auto stop off (no compass); no signal between out and back, never a miss; an app change keeping what it learnt; how late is late (1 s after the beep in time, 1.5 s not; a weak signal with a big swing no miss); the setting's range. |
| `widget.test.js` | The clock widget (`widget.js`), in a test and in its countdown, and on a custom table's level 21 shuttle 98. |
| `export.test.js` | The App Loader's export (`beeplog.js`): a log the watch wrote, as TCX and CSV. |
| `install.test.js` | `metadata.json` for the App Loader, and the Web IDE installer (`npm run bundle`). |
| `sync.test.js` | The sync with the phone app (`sync.js` and the boot file's `GB()`), message by message, as `docs/DEVELOPMENT.md` "The watch link" lists them: any course and custom speeds both ways (bad ones ignored field by field), the live link (`beeptest-live` and the `live` event, every second and on each change, ending after 15 s, on `"on":false`, a disconnect or a `load()`, the cues on time while it's sent), `beeptest-start` (with the app closed, open, or a test already going) and `beeptest-stop`; the police test (`p` 3) by `beeptest-set` and `beeptest-start` with an `m` other than 15 (it's 15 m), `state`'s `police`, and `state`'s `p` 3 only once a phone has said it knows the police test (`beeptest-sync`'s `police`, kept in `beeptest.sync.json` across a `load()` and a delete), left out before that for an older phone app; `p` 4 the same way through `presets` (`state`'s `"5"`, `beeptest-sync`'s `presets`, kept for good; police 1 alone is 4 presets), and set and started from the phone on 20, 15 and 18 m; custom tables set (kept as their string, and as cp) and started from the phone, run to their end with `live`, bad ones ignored field by field, `state`'s `table` `"1"` and its `p` a table only once a phone said `table` 1 (kept for good; an older phone's `live` and history carry it all the same), and a test keeping its own table while the settings change; scores edited from the phone (`beeptest-edit`: `el`, `es` and `ed` on the history entry beside the recorded score, no answer, the next sync's `hist` and the history sent with them, taken off without `l` and `s` or with the recorded score; an unknown result or a name that isn't a log's ignored; a score refused one by one against the result's own test, the standard speeds, the police test on 15 m whatever `m` says, a custom table, custom speeds and `p` 4; taken while a test runs with its cues on time; `state`'s `edit` `"1"` and `beeptest-sync`'s `edit` 1 kept for good, a phone without it syncing as ever); `beeptest-shift` (a countdown's start moved, the buzzes, `live` and the log following; nothing moved once started, past the start, out of range or with no test; a start moved off the whole millisecond starting once); `beeptest-set`'s `sn` (kept with the settings, said in every `state` until the next, `""` before the first, a bad one ignored); the download page's list. |
| `console.test.js` | That nothing Beep Test sends or gets makes Android Integration print to the console, where Gadgetbridge would pop up "Malformed JSON". |
| `fixtures.test.js` | The files shared with the phone app's tests (below). |
| `update.test.js` | The update the phone app sends (`android/src/watch-app.json`, `npm run watch-app`): onto an empty watch, over 0.03 (0.0.3; from its commit: it needs the whole git history) and over the current app; lines lost and corrupted, the first line or every piece lost, a byte lost anywhere in the first line (it checks its own CRC: all of it installs, or nothing), nobody finishing, a test running, a full Storage; the data files byte for byte, `beeptest.info` as the App Loader writes it, the boot code and widget afterwards. It fails when `watch-app.json` is out of date. |

The phone app (`android/`) has its own tests in Rust: `cd android && cargo
test` (see [android/README.md](../android/README.md)).

## Shared fixtures

`tests/fixtures/` holds files the phone app's tests read too, so a change
to the watch link on one side that the other doesn't expect fails a test
(the table is in `docs/DEVELOPMENT.md`, "The watch link"):

- `watch-lines.txt` is what the watch prints for the scripted exchange in
  `fixtures.test.js` (a police test, set, started from the phone and run
  to its end; then a custom table, the same with the Test page open; then
  a score edited from the phone, and the history with it). After a change to what the watch sends (or a new
  version in `metadata.json`), `BEEP_BLESS=1 node tests/run.js
  tests/fixtures.test.js` writes it again; then run the phone app's
  `cargo test --test fixtures`, which reads it.
- `phone-lines.txt` is lines exactly as the phone app builds them, which
  `fixtures.test.js` checks the watch reads. The phone app's side writes
  it: `cd android && BEEP_BLESS=1 cargo test --test fixtures`.
- `update-watch.txt` is what the watch prints for an update that lost
  some lines (`update.test.js`), which the phone app's updater must answer
  with just those: `BEEP_BLESS=1 node tests/run.js tests/update.test.js`
  writes it again, then run `cargo test --test fixtures` in `android/`.
- `beeplog/` is logs and what `beeplog.js` makes of them, for the phone
  app's port of it (`custom.log` is a test on an 18 m course with custom
  speeds, `police.log` a UK police 15 m test, `speeds4.log` a test on 8.5, 9.0, 9.5...,
  `table.log` one on an 18 m course on a 21-level custom table; for
  `nogps`, `police` and `unfinished`, a score edited on the phone too, in
  `expected.json` and `<name>.edited.tcx`). `node tests/fixtures/beeplog/make.js` makes them again after a
  change to `beeplog.js`; then run `cargo test --test beeplog` in
  `android/`.
- `tables.json` is `lib.js`'s tables over every shuttle of 20 and 15 m on
  each preset (8.5, 9.0, 9.5... on 18 m too), other courses on the standard speeds, custom speeds on
  20, 15 and 18 m, the police test (asked for on 15 and on 20 m: both
  give 15 m), and custom tables (3 levels, 21 and 1 on 20 and 18 m, the
  short one on 10 m, and a few with speeds on both edges and off the 0.5
  grid); `make.js` writes it too, and `cargo test --test tables`
  holds the phone's port to it.
- `table-strings.json` is which custom table strings `lib.js` takes (and
  each valid one's levels: speed, shuttles, seconds a shuttle on 20 and
  18 m, each level's end) and which it refuses, one by one, from the
  canonical ones to `8.50x7`, a trailing `;`, 22 levels, 2.99 or 25.01
  km/h and 0 or 100 shuttles; and the table the phone makes of custom
  speeds at their first edit (`made`). `make.js` writes it from `lib.js`
  in node; `engine.test.js` checks the emulator takes, refuses and runs
  them the same (each speed exactly k / 100), and `cargo test --test
  tables` that the phone does too and makes those tables byte for byte.

## Writing tests

```js
const { test, assert } = require("./harness");
const { BT, startAgo, timeAt } = require("./helpers");

test("what it checks", async h => {
  startAgo(h, 20, timeAt(h, 20, 7, 4) + 2);         // a 20m test, 2 s into shuttle 5 of level 7
  assert.eq(h.eval(`${BT}.status().level`), 7);     // run code on the watch and get the value
  await h.load("beeptest.app.js");                 // load an app and wait for it
  await h.wait(1500);                               // let 1.5 s pass on the watch
});
```

- Each test starts from a freshly booted watch with Beep Test installed and
  its boot code run (`load()`). The harness boots once, snapshots the watch's
  RAM and flash, and restores that for every test.
- The watch's clock is virtual (`tests/emulator.js`). It stands still while
  the watch runs a command and only moves in `h.wait(ms)`, which runs the
  watch's timers as they fall due, so a 60 s wait takes no real time and every
  run sees exactly the same times. Every test starts at 10:00:00 UTC on
  15 June 2026 (plus the boot). `BEEP_TEST_TIME` (any time `Date.parse`
  reads) starts it elsewhere.
- `h.eval(js)` returns the value (through JSON, so `undefined` comes back as
  `null`). `h.tx(js)` ignores it.
- `h.load()` with no file loads the clock, which is how to simulate a long
  press or leaving the app.
- To test far into a test, start it in the past (`startAgo` in
  `tests/helpers.js`, which passes `start` to `require("beeptest").start`)
  rather than waiting; a `start` in the future is a countdown. The
  emulator's timers fire up to 10 ms late, so compare cue times with
  `assert.near`. Don't use `setTime()` on the watch: the clock is the
  harness's.
- There's no GPS or heart rate sensor in the emulator. `GPS_USERS` and
  `HRM_USERS` record who asked for power (`GPS_USERS.beeptest == 1` while a
  test with GPS speed runs). Feed readings with
  `Bangle.emit("HRM", {bpm, confidence})` and
  `Bangle.emit("GPS", {fix:1, speed, lat, lon})`.
- The phone: Android Integration (`apps/android` from BangleApps) is
  installed too, as on a watch paired with Gadgetbridge. `await h.connect()`
  and `h.disconnect()` connect and disconnect it (the phone counts as
  connected while Storage has `test.bt`), `await h.gb({t: "beeptest-get",
  f: "beeptest.json"})` sends a message as Gadgetbridge would, and
  `h.sent()` is every message the watch sent the phone since the test
  started (`h.lines()` as printed; a `load()` on the watch empties the
  watch's own record of them, so call `h.lines()` before one). `ours(h)` in `tests/helpers.js` is the
  extras of those for the Beep Test phone app, `untilEnd(h, f)` waits for a
  transfer to end, and `makeLog(h, start, m, dur)` writes a past test's log
  the same in every run.
- A test that can't run here calls `skip(why)` (from `./harness`): it is
  listed as skipped, not passed or failed.
- `tests/helpers.js` has spies for the menu, drawing and buzzes, and presses
  the button by running the app's captured BTN1 watch (`captureButton`,
  `press(h, ms)`), and taps the screen (`tap`).
- An uncaught error on the watch fails the test.
