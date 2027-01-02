# Beep Test for Android

The phone app, written in Rust: an [egui](https://github.com/emilk/egui) UI (through eframe, on a
`NativeActivity`), built the way blink's phone app is. It keeps the phone and the watch in sync:
results and heart rate logs come off the watch by themselves, a delete on either side deletes on
both, and the test's course, speeds and GPS speed are set on the phone (Settings) and kept the same on
the watch. It runs a test too, in step with the watch (the Test page), or alone without it. It
carries the watch app too, and puts it on the watch (Watch, the Watch app row).
Everything is
kept in plain files in the app's files directory, and the phone is the long-term store (the watch
only remembers its last 30 results). There's no server and no account.

The pages, from the menu (from the desktop build with demo data; more in `screenshots/`):

<p>
<img src="screenshots/results.png" width="240"
  alt="Results: the progress chart and a card per result">
<img src="screenshots/result.png" width="240"
  alt="A result: the summary, the heart rate chart with the levels, the levels table">
<img src="screenshots/test-running.png" width="240"
  alt="The Test page during a test: the three rings, and under them level and shuttle 8.6 of 11, the average heart rate, heart rate and speed">
</p>

| File | What |
| --- | --- |
| `src/lib.rs` | `android_main`, the entry the NativeActivity calls, and `app()` for the desktop; the module map. |
| `build.rs` | Stamps the build with when it was built (`BEEP_BUILT`, Unix seconds, or `SOURCE_DATE_EPOCH`), for the App box in Technical settings, and with a fingerprint of its code (`BEEP_CODE`, `tools/code-id`), for the Status page. It runs again when `src/`, `fonts/`, `Cargo.toml` or `Cargo.lock` change, not on every Gradle build. |
| `src/link.rs` | The watch link's wire format, from the phone's side: the lines it sends (`beeptest-sync`, `beeptest-get`, `beeptest-set`, `beeptest-edit`, and the live link's `beeptest-live`, `beeptest-start`, `beeptest-stop`), the watch's events (`state`, `log`, `logend`, `busy`, `live`, and `updated`, the end of an update) checked before anything uses them (`parse_event`), an intent message read off the console for the direct link (`extras_from_line`), the history (`parse_history`) and the CRC32. |
| `src/sync.rs` | The sync engine: given the store and an input (the app opened, Sync watch, the direct link coming up, a watch event, a tick, a delete, a setting changed (the phone's own among them: `SetRing`, `SetRoles`, `SetBell`, `SetSay`), the phone's test), it updates the store and says which lines to send (and which cues to play, and what to say of each new level). The test settings go to the watch and come from it here ("The phone's test" below). It has no JNI, threads or clock of its own, so it's all tested on the desktop. |
| `src/run.rs` | The phone's test, inside the sync engine: Start and Stop from the phone, the watch's `live` events, the Test page showing, a frame; it keeps the test's timeline on the phone's monotonic clock, says the cues to play (the police roles' bell among them, `Cue::Role`, and which settings let each play, `Cue::plays`; `sounds` puts the bell in a shuttle's beep's place) and, with each new level's, what to say of it (`NewLevel`: the level, its speed, and the mean heart rate the watch sent over the level before, which it keeps by level; `NewLevel::words` puts it in words; with each bell the roles it's for, `Reached`) and what the Test page draws (`Snapshot`), and saves a test the phone ran alone as a result of its own. No JNI, threads or clock of its own. See "The phone's test" below. |
| `src/watch_app.rs` | The watch app this APK carries (`src/watch-app.json`, embedded) and the phone's side of sending it to the watch: `Updater`, given the time and the watch's `updated`, says what to send when (Ctrl-C, all of it, the lines asked for again) and how it's going; versions compared part by part. No JNI, threads or clock of its own. See "Updating the watch app" below. |
| `src/watch-app.json` | The update the phone sends, made by `npm run watch-app` at the repo root from the watch's files of the same commit (`tools/install.js` `installJson`): don't edit it. The watch's tests check it's up to date and send it to the emulator. |
| `src/store.rs` | The files: `results.json` (every result, with a score edited on the phone beside the recorded one and whether the watch has it yet, and its note, the tombstones of deleted ones, the watch's history as last fetched), `logs/`, `watch.json`, `test.json` (the test settings, the phone's own beside them (Beep on the phone, the test ring's levels, the roles on the rings and their bell, what's said at each new level, `Say`), and which of the watch's the watch hasn't said yet), `app.json`, `health/`, `exports/`. Every write is atomic (a temp file, then a rename). |
| `src/beeplog.rs` | A port of the watch's `beeplog.js`: reads a log, and writes TCX or CSV byte for byte as `beeplog.js` does. Also the rows and the heart rate series the result page draws. |
| `src/tables.rs` | The level tables, as the watch's `lib.js` has them: the speed progressions (`Prog`, a preset, custom speeds or a table of your own (`Table`), any of them alternating levels (`Alt`), or interval training (`Intervals`), with their text and JSON forms), the UK police 15 m test's table (`POLICE_TABLE`, `Prog::POLICE`, always on 15 m: `course_for`), speeds, shuttles a level on any course, where a test is at a time, when each shuttle and level starts, and the result it scores. |
| `src/heart.rs` | The runner's age and their resting and maximum heart rate (`heart.json`, on the phone alone; the watch knows none of it): what an age gives (220 less the age, and a typical resting rate), a heart rate as a percentage of the maximum and its zone (1 from 50%, then every 10%), the lowest and highest heart rate each result's log shows (what three confident readings reach, read once and kept), and a rate past the saved one to ask about, not asked again once turned down until a test goes past it. |
| `src/ime.rs` | As blink's: what the phone's keyboard types, as egui events (`TextInputStub.java` hands it each thing the keyboard does), which field it types into and whether that's a number (the number pad, with Done), and how much of the screen it covers, so the page ends above it and scrolls the field typed in into sight. On the desktop `BEEP_KEYBOARD=<px>` pretends one that tall comes up. |
| `src/server.rs` | Syncing results with a Beep server (`server/`, from the Status page's Servers): a list of saved servers in `server.json`, each with its own sign-in, and the one in use (`servers`, `add`, `edit`, `delete`, `use_server`; a file from before the list reads as a list of its one server); signing in with a code from its Phones page (typed, or its QR code: `parse_link`, kept by `set_pending_link` until the UI takes it) or the account's email and password (a device key in `server.json`, traded for a 15-minute token each sync, which comes with the phone app build the server offers, kept as `app`: `server_app`), a bdb CRDT replica in `server-db/` with the server's `results` table (`server/priv/client_schema/001_results.sql`, included), and the sync: the phone's changes into the replica (a result is deleted there only when the phone has a tombstone for it, never because it just isn't in `results.json`), one link to the hub on `/v1/ws`, then what came down into the store (results from other phones, edits, notes, logs, deletes, which reach the watch as a delete here does; a score or note changed on the phone since the two last agreed, kept in `server-agreed.json`, stays and goes up next time). `result_id` matches `Beep.Results.id/2`. `sync_soon` runs it on a thread, from `platform::dispatch` (the app opening, a pull to sync, results changing, not during a test). `tests/server_sync.rs` runs two phones through a running server. |
| `src/ui/server.rs` | The Status page's Servers box, under its Phone app box (a page of its own in the menu before), opening and shutting as the others do (its head: the in-use server's dot, "Using Home"): each saved server, a hairline between, with Use, Edit and Delete (which asks first), and Add a server (a name and an address). The one in use, signed out, has Scan QR code (Google's code scanner, `ScanStub.java`; a QR code read by the phone's camera opens the app through `LinkActivity.java`), the code (or email and password) and Sign in; signed in, as whom, when the results last synced or why they didn't, Sync now and Sign out. A QR code signs in to its server, saving it first if it's new. |
| `src/health.rs` | When the watch was last heard from and last synced (files in `health/`), how long ago that was in words, and times in the phone's time zone. |
| `src/watch_ble.rs` | The direct link to the watch, without Gadgetbridge (Settings, off by default): the setting (in `watch.json`), what Settings and Watch say about it, and the bytes on the wire (writes in MTU-sized pieces with the watch's XON/XOFF, what it prints read back a line at a time, the clock line). See "The watch without Gadgetbridge" below. |
| `src/platform/mod.rs` | The process's one store, sync engine and watch app updater: every input goes through `platform::dispatch`, which runs it under one lock and sends the lines it returns (the sync's wait while an update is on its way), plays the test's cues (each only with the settings that let it: `run::Cue::plays`), then says, in one line, the roles whose standard was reached (with Say each role reached) and each new level as Say at each new level has it (`run::words`, `say`), and keeps the screen on while it runs, getting the voice ready as it starts when there's anything to say (`ready_voice`). The monotonic clock the test keeps (`mono_s`). The desktop's versions of the platform calls (they log; the tests read back the lines, cues, what's said, the voice and the screen). |
| `src/platform/android.rs` | Android over JNI: sending a line (the Gadgetbridge broadcast, or the direct link), `WatchReceiver`'s broadcast (which needs no UI: the process may have started just for it), `BootReceiver`, the share sheet, the theme and the system bars, the back key on Test (`leave`), the safe area, the density and the font size, the test's cues (`Beeper.play`'s numbers, the roles' bell 4, a beep reached late 5, the bell in a shuttle's beep's place 6), what's said at each new level (`Beeper.say`, `Beeper.voice` to start the voice) and keeping the screen on (`Beeper`, which also runs `TestService` while a test does, so it beeps with the screen off), and the logcat tag (`LOG_TAG`). |
| `src/platform/android/ble.rs` | The direct link's Bluetooth calls, ported from blink's: the GATT connection to the watch's UART service (`WatchGatt` reports it), the scan for watches (`WatchScan`) for the picker and to find the watch again after Bluetooth restarts, whether Location is off where scanning needs it, and `WatchService`, the foreground service that keeps it while the app is closed. |
| `src/platform/android/ui_loop.rs` | blink's event loop wrapper, which lets the loop sleep while the app is in the background (eframe 0.33 would otherwise spin a CPU core), and syncs when the app comes back to the front (and tells the direct link, which starts a scan begun in the background again). A test goes on while the app is away: `platform`'s test clock gives it the frames. |
| `src/ui.rs` | The shell around the pages, as blink's: the theme and fonts (the text sizes times the phone's font size setting, up to 1.3), the cards and buttons, the header (but on the Test page, which has no title: its menu button is on the page, in the corner beside the rings, and scrolls with it, `page_menu_button`) and the slide-out menu (a tap on the scrim shuts it, and so does a drag to the left, which it follows: let go past a third of its width or with a flick and it shuts, else it springs back open; `DrawerMotion`, with blink's tests), the back key (the menu, then a pop-up, then a result back to Results, then back to Test, the page the app opens on; on Test it moves the app to the background, `platform::leave`), the safe area, and `Input::Opened` and `Input::Tick` for the sync engine. |
| `src/ui/results.rs` | Results: the running-test banner, what the sync is doing with Sync watch, the test type filter (with results of more than one course, speed progression and treadmill setting (`store::Kind`; the options and the fixed incline, not the weight): All, then a chip a type with its dots' colour, so it's the chart's key too, small chips (`chip::FILTER`) so a phone's width holds most of them; tapping types shows their results alone, chart and cards, as many as are lit, a tap on a lit one taking it off and every one lit being All again; kept while the app runs), the progress chart (a dot a result, no lines between them, up a level axis: a score at its level plus the share of that level's shuttles run, so 7.5 of 10 sits halfway up level 7, or by a heart rate, with chips for which: `chart::Metric`, the hard parts' average of interval training read from its log once), and a card per result, newest first, with "★ PB" in the personal best's purple on the best of each course and speed progression, "Edited · recorded 8.1" under an edited score, the speeds on a card that ran other than the standard ones, and the first line of its note. With no results, how to connect the watch, and the button that puts Beep Test on it. |
| `src/ui/progress.rs` | The progress chart on a page of its own, opened by tapping it on Results: taller, the test type chips (as many as Results' lit), what it goes up by (`Metric`, shared with Results), range chips as small (1 month, 3 months, 6 months, 1 year, All time, kept while the app runs), and a dot tapped shows its result's card under it (each one's, when it's several over one another), which opens the result (back comes back to the chart). |
| `src/ui/result.rs` | A result: the summary (with Edit by the score, and once edited "Edited. Recorded: 8.1" with Back to the recorded score), Notes (a box to type a note in, saved when it's left, the page is, or a file is shared), the heart rate chart with the levels, the levels table, the "<50%" option, Share TCX and Share CSV, and Delete (asks first). A log that hasn't arrived, or that the watch doesn't have, gets a card saying why instead. |
| `src/ui/result_edit.rs` | The score editor, from Edit on a result: big -/+ for the level and the shuttle (as the level editor's), bounded by the result's own test, a change of level bringing the shuttle into the new level's; what the score gives ("7.3: 1080 m") and the recorded score; Done (`Input::Edit`), or Cancel, the back key or a tap outside to drop it. |
| `src/ui/test.rs` | The Test page, in its four states (`run::Phase`): Ready (the ring is Start; the next test's settings with Change, and whether it'll be in step with the watch), Countdown, Running (the rings with nothing written in them but each segment's number, the shuttle's on the outer ring and the level's on the innermost, where alternating levels' steps back have their own segments, as long as they are, between the new levels (`test_ring`), and under them a box with the level and the shuttle as one ("8.6", the level's shuttles small and grey after it, "/11", the seconds to the beep under it) and beside it the distance and time, then the speeds (written "kmh", as everywhere in the app) of the level being run and the next in two places that take turns (`level_speeds`: "Now · Level 8" on a green ground, "Next · Level 9" without; at the next level the ground goes to the other place, and the one it leaves takes the level after; each with its incline on a treadmill, GPS speed under the one being run), then the heart rate in its zone's colour and beside it the test's average so far, its lowest and highest under it; under the box, once a heart rate has been heard, the result's heart rate chart of the test so far (`graph`: the levels as bands, the line in the zones' colours); paused, the page stays as it was then, but its rings go on, faded, to where the test would be by now, `Snapshot::by_now` and `Faded`, what was run a shade stronger where the outer two go round again over it) and Done (nothing in the rings' middle, so the police roles' spokes are as long as while it ran; in the box the score large, "7.10" with "level 7, shuttle 10" under it, then the result's facts; leaving the page makes the next one Ready). Each state's buttons are in the corners round the rings (`buttons`, `ui/ring_buttons.rs`): none when Ready; Cancel; Pause at the bottom right, and paused Rejoin there, Resume beside it, Delete (held for a second) and Finish above, Delete going round the menu's button, the same on both sides, for which the rings are as far down from it as across (`Tile::round_menu`, `above`); See the result at the bottom left and New test at the bottom right. With the rings scrolled off the screen during a test, Pause (paused, Finish and Resume) is at its foot (`foot_buttons`). The rings, drawn with egui's painter, close together, two thin ones and inside them a wide one: the outer one is the level, a segment per shuttle, the middle one the shuttle being run, which fills over one shuttle and drains over the next, each level's first shuttle filling it (in the countdown, it drains over the countdown), the innermost one a segment per level of the whole test (`level_segments`: Settings' Test ring levels, 10 or My best from the results on the same test (`ring_levels`), growing past them with the level being run, up to the test's own count); their widths and radii (`geometry`) leave the text in the middle (Start, the countdown) room, a little smaller than three thin rings would (`MIDDLE`). A running test's rings are in the colour of the heart rate as each part was run (the level's and the shuttle's in a continuous range through the zones' colours, the whole test's in one colour a zone), and the whole test's, the wide one, is as high as the heart rate was, with the zones' boundaries dotted across it and its levels' numbers along its inner edge, larger than the shuttles' (`ring_text::level_numbers`) (`Pulse`, `ui/heart.rs`); where there's none to colour them (none heard, or no maximum in Settings) each has its own (`plain_colors`: the level's blue and the shuttle's green, as the watch's bars, the whole test's violet), and where none was heard in a test that had one (before the watch's first reading, while it was lost) the whole test's ring is empty, as under zone 1, so the start doesn't read as a heart at its maximum (`Fill::at`). Done, the whole test's ring keeps the heart rate the page heard. With the UK police test and Role levels on the rings on, the roles' standards are written along the outer ring, the gaps under their text closed, and ticked on the innermost with their names inside it, as spokes that keep clear of the middle's text (`ring_text.rs`); each turns green once the test has completed its shuttle (or, done, by the score). In every state the runner's personal best on the test type set (course, speeds and treadmill setting, as Results' Best: `personal_best`) is marked on the whole test's ring the same way, roles on or off, in purple: a tick where the fill is when the test reaches it and "PB 9.4" inside as a spoke, green once reached; one past the levels the ring shows appears when it grows to that level. So are the best of today ("Today 8.8", a test just done counted) and the best of the last day before today with a test of that type ("Last 9.1": `bests`, from `View::days`, the phone's calendar days). Interval training (`Prog::intervals`) has the outer ring in two segments, the hard part and the recovery (`Segments::parts`), or one in the warm-up and in the last one planned, going round with the middle ring, and the recovery first in an extra one (`Lap`), the innermost a segment an interval filled by time, in the box the time left of the part being run and how long the other is in the two places (`interval_part`) with the heart rate each is for, and Go faster or Ease off under them (`coach_words`, `run::Coach`); no targets or bests. Each state's buttons take a tap only once it has shown for 0.4 s, so a double tap never starts two tests or stops one and opens its result. |
| `src/ui/ring_buttons.rs` | The buttons in the corners round the rings (Settings when ready and when done, Pause while running and so on, `test::buttons`): each a tile that fills its corner and follows the outermost ring a little off it (`Tile`, with all its corners as round as the outer one, or, with Rounder test buttons off, only that one), its words along the ring on one line (`letters`), all the buttons' as large and shrunk to fit (`words_size`), a press counted only on the tile, and one that is held filling with its colour from the left meanwhile (`HOLD_S`). |
| `src/ui/time_picker.rs` | The pop-up that picks how long interval training's warm-up, hard part or recovery is: a wheel of minutes and one of seconds (by 5, going round and round and taking the minutes along), dragged, flicked or tapped, and a box over each to type into, brought into what it can be (three hours in all) once they're still. |
| `src/ui/test_settings.rs` | Settings' "Beep test" section: Mode, first (Intervals, last of its chips: `intervals`, the warm-up, the hard part and the recovery, each a button that opens `time_picker.rs`, and how many, what heart rates that means, and Spoken prompts, in place of all the rest while it's on; or the speeds), Distance (20 m, 15 m, or Other with a stepper, 5 to 50 m). The speeds (the presets, in order of speed, UK police (15 m), which fixes Distance at 15 m with a word why, or Custom with steppers for the start and the increase, or, once its levels have been changed, "Your own table" with Start again from a starting speed, which asks first), what they give in a line (for the police test, and its 5.4 standard) with the Levels button (`levels.rs`), Alternating levels (`tables::Alt`: Levels back and Step back length), Treadmill (with Fixed incline and its box, or each level's own with Count braking too and its Braking effort slider, Count air resistance and Body weight; and Shuttle beeps), Auto stop; what isn't on the watch yet, or that the watch app is too old for it (with the update button). A stepper's taps go to the watch as one `beeptest-set`, 0.7 s after the last one (or when the page is left). Also Technical settings' part (`technical`): Countdown (`countdown`: 1 to 60 s, `Input::SetCountdown`), Beep on the phone, Say at each new level under it (`say.rs`), Notification while a test runs (Shown or Hidden, as Android has it, with Allow: Android's question the first time, else the app's notification settings, `Notices.java`; `BEEP_NOTICE=off` on the desktop), Test ring levels (`ring_row`: a stepper from My best, with the level it gives, through 1 to 21; the phone's alone, `Input::SetRing`), Police role levels on the rings with any speeds (choosing the police test turns it on) and under it Bell at each target and new PB and Say each target and new PB (`roles.rs`), and Record GPS speed on the watch. |
| `src/ui/watch.rs` | Watch: how it's connected, when it was last heard from and last synced, its battery (as it last said, from Beep Test 0.0.30; amber from 20%, red from 10%, grey with how long ago after an hour), the watch app (the watch's version and this app's, and the button that installs or updates it, with how it's going; a version that isn't one counts as never said), Sync watch, and the watch's settings in a line, with "Change in Settings". |
| `src/police.rs` | The UK police roles' fitness standards on the 15 m test (the College of Policing's, as best they could be gathered: which are confirmed and which still to be checked is in the file), and the labels they make on the Test page's rings, roles that share a standard in one ("Dog handler, Mounted"). |
| `src/targets.rs` | Targets: the points of a test the Test page's rings name, with a bell and a word as each is reached: the police roles' standards (with "Police role levels on the rings" on) and the runner's own, added in the Levels pop-up (a level, the shuttles of it completed, a name of up to 30 characters; at most 50), the phone's alone, in `test.json` as `targets` (`[level, shuttle, "name"]` each). Both kinds go with any test, at the same level and shuttle of its table; those at one point make one label ("PSU, Me"), the police roles' first. |
| `src/ui/ring_text.rs` | The police roles' standards on the Test page's rings, with any test (on another than the police test, at the same level and shuttle of its table; one past a short level's shuttles at its end, merged with any other there): where each goes (on the innermost ring where the test reaches it, on the outer ring at the end of its shuttle of the level being run) and a tick at each, drawn just past the gap when it's at a level's or a shuttle's end (`Segments::line_at`; before it at the ring's own end), so the gaps always show. On the outer ring the text inside the ring's band a glyph at a time along the curve (turned over on the lower half so it reads left to right), cut at the next label, the gaps between segments closed under the text, and dark or light ink for what's under each glyph (the track, the fill, the heart rate's colour), a dark or a pale green (`GREEN_INK`) for a standard the test has achieved (`achieved`: while it runs, once the shuttles completed reach it; done, by the score; never ready or counting down). On the innermost ring a standard's tick, line and name are orange (`TARGET_LINE`, `TARGET_TEXT`) and a best's purple, the ticks mid tones that the levels' numbers read on. An achieved standard's spoke, its thin line and its tick are the page's green for text (`status::green_text`). The innermost ring's are written inside it, each along its radius (`spokes`: read from the centre out on the right half and from the ring in on the left), turned apart where two would be over one another and cut to whole roles when that would take one far from its mark, stopping short of what's written in the middle (Start, the countdown, with room kept for the countdown's widest number so the spokes don't change as it counts): what that leaves is whole roles or, when not even the first fits, the tick alone. A thin line goes from the tick to the text. The runner's own bests (`own_marks`) are among them in purple, without their score where there's no room for it (`fit_own`). The labels are as large as they can be without more of them being cut (`largest`, tried from 0.8 of the ring's width down to 0.7, and the spokes from 0.125 of the room down to 0.1). And, with any test, each segment's number in its middle (`numbers`: the shuttles' on the outer ring, the levels' on the innermost), the shuttles' left out where a label's text or tick is, the levels' written over the ticks, and either where the segment is too short. Pure layout, tested with the app's fonts, but `paint`, `paint_spokes` (only its ticks' and lines' colours are tested) and `paint_glyphs`. |
| `src/ui/roles.rs` | Settings' "Police role levels on the rings": a switch with a line under it (one for the police test, one for other speeds), with any speeds, off at first and turned on by choosing the UK police test (on the phone or the watch: `sync.rs`); the phone's alone (`Input::SetRoles`), in `test.json` as `labels` (a file from before has `roles`, read as on with the police test only). Under it, always (a personal best rings and is said with no targets), "Bell at each target and new PB", on at first, also the phone's alone (`Input::SetBell`), and "Say each target and new PB", on at first (`Input::SetSay`, its `role`). |
| `src/ui/say.rs` | Settings' "Say at each new level", under Beep on the phone, for every test: a title and three switches, The level, Its speed and Heart rate over the last level, each on at first; the phone's alone (`Input::SetSay`, the three together), whether the phone beeps or not. |
| `src/ui/settings.rs` | Settings: what sets the test (the Beep test section, `test_settings.rs`), Heart rate; the theme (light, dark or the phone's, which also sets the system bar icons) and "Connect to the watch directly, without Gadgetbridge" with the permission request and the watch picker, drawn on Technical settings. |
| `src/ui/technical.rs` | Technical settings, in the menu after Settings (🔧): what changes how a test starts, sounds, shows and is recorded, and how the phone reaches the watch, rather than the test itself: Start (Countdown), Sounds (Beep on the phone, Say at each new level), Rings (Test ring levels, Police role levels on the rings with the bell and the voice, Rounder test buttons), Recording (GPS speed), Theme, Watch (the direct connection) and App, a box with the version and when it was built (`build.rs` stamps `BEEP_BUILT`). |
| `src/ui/heart.rs` | Settings' "Heart rate" section: Age, Resting heart rate and Max heart rate, each a box to type the number into with the phone's number pad between "−" and "+" buttons that repeat while held (a number typed is taken once it's in the box's range; leaving the box brings one past it to the nearest it allows, and an empty box back to what it held); setting the age sets both rates from it, and either can then be changed. The pop-up that asks whether to take a rate a test saw ("Update to 192", "Keep 185"), never over a test that's counting down or running. The zone colours the Test page's heart rate percentage is drawn in, and the rings' colours: the heart rate through the running test is kept by seconds into it (`Trail`), and each part of each of the three rings is drawn in the colour of the heart rate when it was run: on the level's ring and the shuttle's a continuous range through the zones' colours (`ring_color`: each zone's own at its middle), on the whole test's one colour a zone (`zone_ring_color`: the zone the box names for that percentage); in one mesh of steps a point long, each of one colour, with soft edges (`arc`, `steps`); the whole test's ring is filled from its inner edge as high as the heart rate was (`band_share`: a scale of zones 1 to 5, nothing at 50% of the maximum and below, all of it at 100%, or at the test's highest once that's past 100% (`band_top`), each zone as high as the next), with a thin dotted line round it where each of zones 2 to 5 begins (`zone_lines`), which is where its colour changes, and one at 100% once the scale has grown past it; where no heart rate was heard in a test that had one, nothing; with no heart rate in the test, or with no maximum set, the ring's plain colour over all its width, and with no maximum no lines. |
| `src/ui/pull.rs` | From blink: pull down from the top of Results or Watch to sync (`Input::SyncNow`, as Sync watch), with the ring that fills as the finger pulls and turns while it syncs; not while the menu or a pop-up is open, or while the watch app is being updated. |
| `src/ui/chart.rs` | The two charts, the progress chart (dots in a colour for each test type with results, no two types' the same until there are more than ten (`kind_colors`, as the server's Graph), not joined; results whose dots would lie over one another share a bigger one, a slice each, with a line between those of one type (`together`)) and the heart rate over a test (on a result, with a dotted line where each heart rate zone begins, `ZoneLine`, when Settings has a maximum), drawn with egui's painter; the scaling is apart from the drawing so it's tested. |
| `src/ui/status.rs` | From blink: the Status page's rows (a dot, a name and a few words, opening for the rest). |
| `src/ui/status_page.rs` | The Status page (the Watch page before it, its rows in `src/ui/watch.rs`): a Watch box and a Phone app box, each opening and shutting from its head (a dot, a name, a few words, a chevron), all shut when the page opens (on the desktop `BEEP_STATUS_OPEN=all` or a list of names opens them); the Phone app box has this app's version and build date, and the build the server in use offers ("Same as this app" when it's of the same code, `CODE`; else its version and date, amber when newer or the same version of different code) with Update when it's newer, which downloads it (`server::update_app`, `POST /api/devices/apk`) and hands it to Android's installer (`platform::install_apk`: the `FileProvider`'s `updates/`, `REQUEST_INSTALL_PACKAGES`); the Servers box (`src/ui/server.rs`) is under it, its dot (signed in, the last sync) also before the name of the server in use. The Watch box's Connection row switches between Gadgetbridge and Direct, and its Watch app row dates both versions, the watch's and this app's (`watch_app::built_of`: `BEEP_WATCH_APP_BUILT`, the commit time of `src/watch-app.json`, and `BEEP_WATCH_APP_HISTORY`, every version that file has had and its last commit's time, since the watch only says its version). The watch's settings aren't on it. `tests/ui_status.rs` clicks through it. |
| `src/ui/dialog.rs` | From blink: the look every pop-up shares (Delete's confirm, the watch picker, the levels). |
| `src/ui/levels.rs` | Every level of the test in a pop-up, from the Levels button beside Settings' line on the test and beside the Test page's test: a row a level (speed, shuttles, seconds a shuttle, the time by its end, how long it lasts (Lasts), and the metres by its end) in columns as wide as their cells, the headings short ("Lvl", "Sh") where they don't fit, then the text small, then the gaps narrower, then the text smaller still until it fits (a table that runs for hours at slow speeds); the rows scroll under headings that stay. The police test's 5.4 standard is said under them, with a word on levels 6 and up. A level with targets (`targets.rs`) has its row tinted in the accent; each row has a chevron at its right (down shut, up open), and a tap on a row opens it under the row, an accordion, one at a time: its targets ("5.4 Officer, Marine unit, CBRN, Method of entry", the runner's own each with Edit), Add a target, and on Custom Change level. Add a target and a tap on one of the runner's own open the target editor: its name typed, its level and shuttle with big -/+, where that is in the test ("37 shuttles, 555 m, 3:46 in."), Done (only with a name), Cancel, and for one already there Delete (`Input::SetTargets`, the phone's alone). Close, the back key and a tap outside shut it. On Custom (from Settings) an open row's Change level opens a second pop-up for that level, with big -/+ for its speed and its shuttles and how long it lasts and where it ends following, Done to keep it (the table behind follows, and is sent) or Cancel, the back key or a tap outside to drop it; Add a level and Remove the last level sit under the rows. Custom speeds that pass 25 km/h, faster than a table can go, can only be changed in the levels a table keeps: the rows past them are dimmed and have no Change level, a note says a change keeps only the levels before, and Remove the last level is off until the first change. If the test's course or speeds change while it's open (on the watch, say), it shows the new ones and drops a level being changed, and it shuts if they can no longer be edited. |
| `src/ui/toggle.rs` | From blink: the on/off switch row. |
| `src/ui/chip.rs` | From blink: the small outlined chips ("★ PB", "Change in Settings" and "Allow"), and a row of them to choose from (Distance, Speeds). |
| `src/ui/demo.rs` | Demo data written through the store: a dozen results over five months (two on the faster speeds) with heart rate logs as the watch writes them (the desktop's `--demo`, and the UI tests). The phone never calls it. |
| `src/bin/desktop.rs` | The same app in a desktop window, for working on it without a phone: `--demo` fills the data directory with demo results, and `BEEP_PAGE`, `BEEP_THEME`, `BEEP_SIZE` and `BEEP_SHOT` open a page and save a screenshot (below, and at the top of the file). The Test page's pages have a pretend watch that answers the live link. |
| `tests/sync.rs` | The sync engine against a fake watch (`sync.js` as the phone sees it, half the seeds with speed progressions and half without) over a link that loses, repeats and reorders lines, with the app killed, the watch going back to the clock mid-transfer, a bad patch where its log pieces are lost, and forged events; and checks the phone ends with what the watch has, and the watch without the logs of anything deleted on the phone. `BEEP_SEEDS=500` runs more seeds. |
| `tests/fixtures.rs` | The lines shared with the watch's tests (`tests/fixtures/` at the repo root; see "Shared fixtures" below), the update's answers and a test started from the phone among them. |
| `tests/platform_test.rs` | The phone's test through `platform::dispatch`, as the UI drives it: the cues played only with "Beep on the phone" on, the screen kept on while it counts down, the frames the UI gives it. |
| `tests/platform_say.rs` | What's said at a new level through `platform::dispatch` (`platform::take_said`): a test on the watch followed into its level 2, with Say at each new level all on ("Level 2. 9 kilometres an hour. Heart rate 152."), with its speed off, with no heart rate from the watch, with Beep on the phone off (still said), and all off (nothing, and no voice got ready). |
| `tests/beeplog.rs` | The log port against the files `beeplog.js` wrote (`tests/fixtures/beeplog/`). |
| `tests/tables.rs` | The tables port against `lib.js`'s own numbers for every shuttle of each course and speed progression (`tests/fixtures/tables.json`, which `make.js` writes), and against the table strings `lib.js` takes and refuses (`tests/fixtures/table-strings.json`: the same ones taken, as text and as JSON, with the same levels exactly, and the table the first edit makes of custom speeds byte for byte `lib.js`'s, with the levels shown). |
| `tests/ui_progress.rs` | The progress chart's own page: opened by a tap on Results' chart, each range chip showing its dates' results, a dot's result opened and back to the chart, then Results; and a dot two tests share showing both. |
| `tests/ui_result.rs`, `tests/ui_watch.rs`, `tests/ui_watch_narrow.rs`, `tests/ui_odd_logs.rs` | The pages clicked through headlessly (`egui_kittest`, no pixels) on the demo data: a result, the low-confidence option reaching the TCX, sharing, deleting and the back key, Results keeping its place, the test type filter (its chips inside a 320 or 411 dp screen above the chart, each showing its type's results alone, kept going to another page and back, All showing them all again), a result on other speeds; the menu, the Status page's settings in a line and Settings' Beep test section (a change not on the watch until its `state` says it, a change made on the watch taken, a stepper's taps sent as one `beeptest-set`, nothing too new sent to an old watch app, which it says, with the update button), a watch app version that isn't one, the running-test banner and its link to the Test page, and the theme; Settings' Beep test rows on 320, 360 and 411 dp phones with large text (`BEEP_FONT_SCALE`), their chips and steppers, and Say at each new level's switches, clear of their labels and inside the card; and a log with numbers no test has (a sample at 1e12 s, Infinity bpm), which opens and draws at once. |
| `tests/ui_test.rs`, `tests/ui_test_narrow.rs` | The Test page clicked through, the watch's side played by its events (`platform::from_watch`) and what the phone sends read back: `beeptest-live` on when the page shows and off when it goes; a double tap on Start starts one test; the countdown's Cancel; a test on the watch followed, with its heart rate and speed, the screen kept on and the page drawn every frame; Pause sends `beeptest-pause`, Resume and Rejoin `beeptest-resume`; Delete does nothing for a tap or half a second's holding; a double tap on Finish stops it and doesn't open the result; a finished test left is a new one on coming back; a watch app too old for the live link says so, and the phone runs the test alone and keeps its result, marked as run on the phone. And each of the four states, and paused, on 320, 360 and 411 dp phones with large text, every word on the screen and none over another (the ring saying it shows 10 levels of the test). |
| `tests/ui_countdown.rs` | Technical settings' Countdown: stepped and typed from 1 to 60, sent as one `beeptest-set`, and Start on the Test page counting down from it; a watch app without it told to update, and counted down with from 10 s at most. |
| `tests/ui_heart_keyboard.rs` | A heart rate box tapped on a 411 x 891 dp phone brings the (pretended) keyboard up, the page scrolls the box into sight above it, and Done takes the number and puts it away. |
| `tests/ui_heart.rs` | The heart rate settings on 320 dp with text at 1.5 and on 411 dp: nothing set at first (empty boxes), the age's first tap setting it and both rates, the age typed moving both, either rate changed with the buttons or typed (one past its range brought into it) and kept; the question when the demo's tests went past the saved maximum or below the resting rate (Keep isn't asked again, Update takes it); the Test page's percentage and zone beside the watch's heart rate, and no question over a running test. |
| `tests/ui_menu.rs`, `tests/ui_pull.rs` | The gestures, at 60 frames a second: the open menu dragged left follows the finger and shuts, a short slow drag springs back, a vertical drag leaves it, a tap on the scrim shuts it and its rows still open their pages, and on the Test page its button, in the rings' corner, opens it and starts no test; pull down to sync sends Sync watch's `beeptest-sync` on Results and Watch, and nothing after a short pull, on Settings, with the menu open or while the watch app is being updated. |
| `tests/ui_bell.rs` | Bell at each target and new PB on 320 dp with text at 1.5 and on 411 dp: there and on with Police role levels on the rings off, and once the UK police test turns that on, right under it and its line, inside the card; switched off, saved at once with nothing sent to the watch and Beep on the phone and the roles as they were, read back by a new App; still there with Police role levels on the rings off, and kept with other speeds. |
| `tests/platform_say_role.rs` | What's said as a role's standard is reached through `platform::dispatch`: the watch's police test followed past 6.3, "PSU level achieved." after the bell, still said (and the voice got ready) with Say at each new level all off, and nothing with Say each role reached off or Police role levels on the rings off. |
| `tests/ui_say_role.rs` | Say each target and new PB on 320 dp with text at 1.5 and on 411 dp: there and on with Police role levels on the rings off, and once the police test turns that on, right under Bell at each target and new PB, inside the card; switched off, saved at once with nothing sent to the watch and the rest as it was, read back by a new App; still there with the roles off. |
| `tests/ui_say.rs` | Say at each new level on 320 dp with text at 1.5 and on 411 dp: its title and three switches, on at first, right under Beep on the phone in order and above Test ring levels, inside the card, with the standard test, the police test and custom speeds, and with Beep on the phone off; each switched off saved at once on its own with nothing sent to the watch and the rest as they were; all off read back by a new App. |
| `tests/ui_roles.rs` | Police role levels on the rings on 320 dp with text at 1.5 and on 411 dp: there and off with the standard speeds, on once UK police (15 m) is chosen, its switch and line inside the card and clear of each other; kept as it is with other speeds, and turned on with them (their Test page drawn with it); switched off, saved at once with nothing sent to the watch and read back by a new App; the Test page with the police test in each of its four states, with the roles on the rings and without, nothing over anything. |
| `tests/ui_preset4.rs` | 8.5, 9.0, 9.5... (preset 4) on 320 dp with text at 1.5 and on 411 dp: the Speeds chips in order of speed, wrapping inside the card; chosen (one `beeptest-set` with `p` 4) with its levels in a line under it, on 20 and on 15 m; the police build's watch app (0.0.8, `police` only) not sent it, with the too-old note and the update button, however often it says `state`; sent once the watch updates; the Test page naming it. |
| `tests/ui_targets.rs` | Targets in the levels pop-up on 320 dp with text at 1.5 and on 411 dp: a police test's level 5 opened to its roles, a line a point, one level open at a time; Add a target with no name doesn't save, named and stepped to 5.6 it does (nothing sent to the watch), changed a shuttle later and to level 6 (Cancel and the back key dropping a change), deleted; Settings' bell and voice switches with the roles off while there's a target of the runner's own; every word inside the screen and none over another. |
| `tests/ui_levels.rs` | The levels pop-up on 320 dp with text at 1.5 and on 411 dp: Settings' Levels opens it, the seven headings (short on 320 dp) and a row a level, the first and last right with how long each lasts (21 for the standard test and 8.5, 9.0, 9.5... on 15 m, 13 for the police test with 5.4 said under them), every cell inside it and none over another; the Test page's Levels opens it too; Close, the back key and a tap outside shut it, a tap inside doesn't. On a 640 dp tall screen the rows scroll under the headings, and a drag on it moves nothing behind it, pulls nothing to sync on Watch, and opens no menu. |
| `tests/ui_level_editor_edges.rs` | The levels pop-up at its edges, on 320 dp with text at 1.5: tables of 21 x 99 shuttles at 3 and at 24.75 km/h on 50 m fit with nothing over anything else; custom 14 +2 can change levels 1 to 6 only (7 to 21 dimmed, the note says why, Remove the last level off) and 8.5 +1 levels 1 to 17; a change of speeds or course while it's open shows the new ones and drops the level being changed, and a preset shuts it. |
| `tests/ui_level_editor.rs` | Changing levels on 320 dp with text at 1.5 and on 411 dp: Custom's Levels has rows to tap, level 2 given four more shuttles shows 1:36 and where it ends, Cancel, the back key and a tap outside drop it, Done keeps it (level 2's Lasts and every later Time 32 s more, Metres 80 more, earlier rows the same) and keeps the table pending for a watch without `table`; speed steps, Add a level (up to 21) and Remove the last level; Settings' "Your own table" and Start again (asked first, Cancel keeps it); the Test page's Levels not editable; everything inside the screen. |
| `tests/ui_result_note.rs` | A result's note on 411 dp with a keyboard pretended: the box brings it up and stays in sight above it, what's typed (two lines) is kept while a sync changes the store, saved as the keyboard is put away (the box left) and as the back key leaves the page and shown on the card on Results, there again on the page, and gone when emptied; nothing for the watch. |
| `tests/ui_result_edit.rs` | Editing a score on 320 dp with text at 1.5 and on 411 dp: Edit by the score, clear of it; the editor saying what the score gives and the recorded one; Cancel, the back key and a tap outside drop it; the standard test's bounds (21.16, and 0.0, where Shuttle is off), a level up from 0.0 and a level down bringing the shuttle in (8.11 to 7.10); Done keeping it (the page, its distance, "Edited. Recorded:", the note on the watch, Best, the card on Results), pending for the watch; Back to the recorded score; the police test to 13.12 on 15 m and a custom table to 3.2, both run on the phone alone and so not pending; everything in the editor inside the screen and none over another. |
| `tests/ui_police.rs` | The UK police test on 320 dp with text at 1.5 and on 411 dp: chosen in Settings (one `beeptest-set` with `m` 15 and `p` 3), Distance fixed at 15 m with why, its line, the 5.4 standard and the Levels button inside the card, nothing over anything; a 0.0.7 watch app (no `police`) not sent it, with the too-old note and the update button; other Speeds freeing Distance; sent once the watch updates; the Test page naming it, following a test on the watch at level 5 from the table (shuttle 5 of 9, 9.8 km/h) and its result, 5.4. |
| `tests/ui_intervals.rs` | Interval training: Settings' mode, stepper and time picker (typed, turned and flicked; quick taps sent as one, another mode back to a beep test, an older watch app's words), the Test page's parts, targets and Go faster, a result with no score to edit or distance, and Results with it never a best and on the chart by heart rate alone. |
| `tests/ui_alternating.rs` | Settings' Alternating levels: the switch turns them on at 2 back and 50% with the order that gives; the levels back stepped (quick taps sent as one) and typed, the length typed; other speeds keep alternating; off and on again, as they were. |
| `tests/ui_incline.rs` | Settings' Treadmill incline: the Fixed incline switch turns its box on at 1.0%, stepping by 0.1% and taking a number typed with a point (past 15%, 15%), the braking and air options going while it's on; off and on again, the last one back. |
| `tests/ui_ring.rs` | Settings' Test ring levels on 320 dp with text at 1.5 and on 411 dp: 10 at first in its box, "−" down to 1 and no lower; the My best switch, showing the level it gives (the best on the test set; on speeds with none, the best on any), taking the box away; off, "+" up to 21 and no higher, and a number typed taken (past 21, 21); each change saved at once and nothing sent to the watch; read back by a new App; the row clear of its label and inside the card. The Test page's ring saying how many levels it shows: My best's, and one more for each level past them. |
| `tests/ui_watch_app.rs`, `tests/ui_watch_app_narrow.rs` | The Watch app row with a watch that has never said which Beep Test it has: Install sends Ctrl-C then the update (read back with `platform::take_sent`), the sync waits meanwhile, the lines the watch asks for go again, then it's installed and the sync goes; Reinstall off while a test runs on the watch; a watch without the room says so; Stop the update stops it and lets the sync go; a failure is over once the watch has that version. `tests/ui_results_offer.rs`: Results with no results offers Install or Update, but not Reinstall. And the row, its button and its progress inside the card on 320, 360 and 411 dp phones with large text. |
| `app/src/main/java/com/cbishopvelti/beep/WatchReceiver.java` | Gadgetbridge's broadcast of the watch's events (`com.cbishopvelti.beep.WATCH`), handed to Rust. |
| `app/src/main/java/com/cbishopvelti/beep/BootReceiver.java` | After a reboot or an update of the app: Rust starts `WatchService` again if the direct link is on. |
| `app/src/main/java/com/cbishopvelti/beep/WatchGatt.java` | The direct link's GATT callbacks (connection, MTU, services, descriptor, write done, data from the watch), each straight to Rust. |
| `app/src/main/java/com/cbishopvelti/beep/WatchScan.java` | The scan for watches while Settings' picker is open, and while the direct link looks for the watch it waits for: each named device's address, name and signal to Rust. |
| `app/src/main/java/com/cbishopvelti/beep/WatchService.java` | The foreground service that keeps the direct link while the app is closed; tells Rust when it starts and stops. |
| `app/src/main/java/com/cbishopvelti/beep/TextInputStub.java` | As blink's: an invisible view that holds focus for the keyboard and passes what it types to `src/ime.rs` (the number pad for a number), and says how much of the screen the keyboard covers. |
| `app/src/main/java/com/cbishopvelti/beep/ThemeStub.java` | Sets the status and navigation bar icons dark or light, on Android's UI thread. |
| `app/src/main/java/com/cbishopvelti/beep/Beeper.java` | The test's cues (sine tones made once into static `AudioTrack`s, a track a cue, on the media volume: no permission; the police roles' bell two struck notes after half a second's silence, so it follows the beeps it comes with), what's said at each new level (Android's `TextToSpeech`, started as the test starts and let go with the tones, English, the UK's voice if it has one, on the media volume, after the cues just played, never once the test has ended or the app has left the screen; its engine's calls are made without the lock the cues take), and the screen kept on while a test runs (`FLAG_KEEP_SCREEN_ON`, on the UI thread). |
| `app/src/main/java/com/cbishopvelti/beep/MainActivity.java` | The `NativeActivity` the launcher opens; its `onDestroy` ends the process (see "The Java side" below). |
| `app/` | The Gradle project that packages `libbeep_android.so` into an APK: the manifest (whose `<queries>` names Gadgetbridge, and the text to speech service, which Android 11+ binds only for an app that says so), the icons (the Rings logo, drawn by `tools/icon.js` at the repo root: change it there), `res/xml/file_paths.xml` for the share sheet, and `debug.keystore`. |
| `screenshots/` | The pages on the desktop with the demo data (Results, Results showing one test type, the progress chart's own page and over 3 months with a dot tapped, a result, Watch, Settings with other speeds and distance, Settings with the UK police test, every level of the standard test and of the police test, a table of your own in Settings and in Levels, a level being changed, a result's score being edited and edited, a result with a note, and Results in the dark theme; the Test page ready, counting down, running, paused and done, and running in the dark theme and on a 360 dp phone with large text, and running the UK police test with its roles' standards on the rings, 5.4's green; the Watch app row, before and while installing, on a 360 dp phone with large text). |
| `fonts/` | Ubuntu Medium, for headings (UFL, `fonts/UFL.txt`), as blink's. |

The Java classes are stubs, the only Java: Android delivers broadcasts, the Bluetooth callbacks and
the service's start to classes named in the manifest, which Rust can't define. Each passes what it
gets straight to Rust and holds no logic.

## Building

You need Rust (stable, 1.88 or later, as egui 0.33 does), a checkout of
[bdb](https://github.com/cbishopvelti/bdb) beside this repo (`../bdb`: the server sync,
`src/server.rs`, is a bdb replica), and for the APK the Android SDK with NDK
27.2.12479018 and platform 36, JDK 17 or later, and [cargo-ndk](https://github.com/bbqsrc/cargo-ndk).
The APK runs on Android 8.0 (API 26) and later.

```sh
cd android
cargo test                 # the sync engine, the store, the log port and the pages, on the desktop
cargo run                  # the app in a desktop window, data in ./beep-data (or $BEEP_DATA)

rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk
export ANDROID_HOME=~/Android/Sdk          # or write sdk.dir to local.properties
./gradlew installDebug                     # builds the Rust library, then the APK, and installs it
./gradlew assembleDebug -PrustTargets=arm64-v8a   # one ABI only, for a faster loop
```

The APK is `app/build/outputs/apk/debug/app-debug.apk`.

`bin/ensure-android-apk` (at the repo root) builds that APK when it's missing or older than what
it's built from, finding the SDK and JDK itself, and leaves beside it what it was built from
(`app/build/beep-apk-source`) and how the run went (`app/build/beep-apk-status`). clawswap runs it
on `up` and after every switch and pull, and the server's Phones page shows that build and installs
it on phones over adb (`server/README.md`, "The phone app").

Logs: every line the app writes to logcat is in its own process, so filter by that, which takes
them whatever their tag (with the app running; for a broadcast that started it, run it again):

```sh
adb logcat --pid=$(adb shell pidof -s com.cbishopvelti.beep)
```

What the tags are meant to be: the Rust lines (`log::info!` and the rest) go out through
`android_logger` under `LOG_TAG` (`beep`, in `src/platform/android.rs`, set in `init_logging`),
each message starting with its module path (`beep_android::sync: ...`); the Java stubs' own lines
(only `Beeper` logs, its `TAG`, also `beep`) the same; an exception a stub throws shows under
`AndroidRuntime`, a Rust panic under `RustPanic`, anything printed to stdout or stderr under
`RustStdoutStderr`, and android-activity's own lines (the activity being created) under
`android-activity`. Don't count on `beep`, though: on Chris's phone the lines show under the tags
`android_main` (the name android-activity gives the Rust thread) and `android-activity`, and
`adb logcat -s beep` shows nothing. Across a restart, when the process and its pid change,
`adb logcat | grep -E 'beep_android|RustPanic|AndroidRuntime|beep[ :]'` finds the Rust lines by
their module path and the Java ones by their words, whatever the tag.

Builds are signed with `app/debug.keystore`, the repo's own debug key (alias `androiddebugkey`,
password `android`, as Android's own debug keys are), so an APK built on any machine installs over
one built on another without uninstalling, which would lose the phone's results.

GitHub builds it too (`.github/workflows/android.yml`, on every pull request and push to main that
changes `android/`, `tests/fixtures/` or the workflow): the desktop checks, then the APK, kept as
the `beep-android-apk` artifact of each run (a zip with `beep-android.apk` in it, on the run's
page under Artifacts). Each such push to main also puts it on the `android-latest` prerelease, so
the newest build is always at
https://github.com/cbishopvelti/beep/releases/download/android-latest/beep-android.apk.

Checks before pushing, from `android/`:

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

The Android-only code (`src/platform/android*`) isn't compiled on the desktop. It type-checks
without the SDK or NDK, since that needs only Rust's standard library for the target:

```sh
rustup target add aarch64-linux-android
cargo check --target aarch64-linux-android --lib
cargo clippy --target aarch64-linux-android --lib -- -D warnings
```

### The desktop app and its demo data

`cargo run` opens the app in a window, with its data in `./beep-data` (or `$BEEP_DATA`). There's no
watch there: the lines for it are logged (`RUST_LOG=info cargo run`), so a sync asks and, 10 s
later, says the watch isn't answering. `--demo` first fills the data directory with a dozen results
over the last five months on both courses, each with a heart rate log written as the watch writes
it: one with GPS speed, the newest one's log half arrived, and an old one with none. `--running`
adds a test running on the watch. Use a directory of its own:

```sh
BEEP_DATA=/tmp/beep-demo cargo run -- --demo
BEEP_DATA=/tmp/beep-demo cargo run -- --demo --running
```

For a screenshot without looking (`xvfb-run` on a machine with no display), `BEEP_PAGE` opens a page
(`results`, `results-15` (Results showing the 15 m standard test alone), `results-two` (the 20 m and the 15 m standard tests, both picked), `progress` (the progress chart's own page), `progress-3m` (that over the last 3 months, the newest result's dot tapped), `progress-shared` (with tests over one another, which share a dot), `result`, `result-gps`, `result-arriving`, `result-nolog`, `delete`, `menu`, `watch`,
`watch-app` (a watch that has never said which Beep Test it has: the Install
button), `watch-updating` (the same, Install pressed), `settings`, `technical` (Technical settings), `settings-custom` (an 18 m
course and custom speeds, not on the watch yet), `settings-preset4` (8.5, 9.0, 9.5... chosen), `settings-police` (the UK police test chosen), `settings-heart` (the maximum heart rate's box tapped; with `BEEP_KEYBOARD=600` a keyboard 600 px tall is pretended), `levels` and `levels-police` (Settings with every level of the standard test on 20 m, or of the police test, open), `settings-table` (custom speeds with level 2 given four more shuttles: your own table), `levels-table` (the same with its levels open to change) and `level-edit` (custom speeds, level 2 being changed), `result-edit` (`result` with the score editor open, a level down and two shuttles up) and `result-edited` (that score saved, on a watch with edits, not synced yet), `result-note` (`result` with a note saved, which Results shows too), `test` (ready, with a pretend watch in step; with
`--running`, following the watch's test half way through level 8, so the whole test's ring has
7 of its 10 levels filled and the 8th half), `test-countdown` (Start pressed) or
`test-done` (a test the watch saved), `test-police` (the UK police test set, its roles' standards on
the rings: ready, or with `--running` the watch's test half way through level 5's 5th shuttle, just
past 5.4, whose label is green)), `BEEP_THEME` is `light` or `dark`, `BEEP_SIZE` is the window in
points (`411x891`, a phone's, by default), and `BEEP_SHOT` is the PNG to write a second after it
opens, after which it quits. `screenshots/` was taken this way, at twice the scale, then cut to
128 colours to keep each file small:

```sh
BEEP_DATA=/tmp/beep-demo BEEP_PAGE=result BEEP_THEME=light BEEP_SHOT=result.png \
  WINIT_X11_SCALE_FACTOR=2 xvfb-run -a -s "-screen 0 1280x2000x24" cargo run -- --demo
```

`BEEP_AT=500` with `test` and `--running` is 500 s into the test, instead of half way through level 8.

`BEEP_DAYS=0:66,3:70` with `--demo` adds tests on 20 m today (66 shuttles) and 3 days ago (70), for
today's best and the last day's on the Test page's rings.

`BEEP_BLUETOOTH=off` makes Settings act as if Bluetooth wasn't allowed, `BEEP_LOCATION=off` as if
the phone's Location was off on Android 11 or earlier, and `BEEP_FONT_SCALE=1.3` is the phone's
font size setting.

## Version

The version is Cargo.toml's major.minor and a build number, as `0.1.185`: the APK's `versionName`,
which Technical settings and the server's Phones page shows. The build number is how many
commits changed the app (`tools/build-number`: `android/` without its README, tests and tools, and
`server/priv/client_schema`), so it goes up by itself with every commit that changes the app, the
same commit has the same number on any machine, and nothing is committed for it. A build with
changes not committed yet has the number their commit will get. It's 0 where git can't say: a
shallow clone, or no checkout at all. Leave the `0.1` alone for ordinary fixes and features.

The number doesn't say which code it is: two branches with as many changes each have the same one,
and the same code can be built twice, at different times. For that, each build has a fingerprint of
what it was built from (`tools/code-id`: the app's files, committed or not, and the Rust in `../bdb`),
in the Rust side (`CODE`) and in the APK (`assets/beep-code`). The server reads its build's and sends it
with each sync token, and the Status page says "Same as the server" when the two match, or that the
server's code differs when only the version does.

The `versionCode` is the minute the APK was built instead: Android won't install over a
higher code, so this way any newer build installs over an older one, whichever branch it came from.

## Reaching the watch

The messages both ways, and what the watch does with them, are in `docs/DEVELOPMENT.md` at the repo
root ("The watch link"). This is the phone's side.

**Through Gadgetbridge** (the default). Turn on "Allow Intents" in Gadgetbridge's settings for the
Bangle.js, and open the app once after installing it: Android delivers no broadcasts to an app that
has never been opened. The app sends each line as Gadgetbridge's `com.banglejs.uart.tx` broadcast
with the extra `line`, which Gadgetbridge writes to the watch. The watch's events come back as
Gadgetbridge broadcasts of `com.cbishopvelti.beep.WATCH` to `WatchReceiver`, which Android delivers
even with the app closed, starting its process if need be. `WatchReceiver` hands the intent to Rust,
which opens the store from the files directory (if the process has just started), reads the extras
the events can have (`link::EXTRAS`), checks them (`link::parse_event`) and runs the event through
the sync engine; any line that answers it (the next `get`, say) goes out from there, with no UI.

**When it syncs**: when the app opens or comes back to the front, on **Sync watch**, after a delete on
the phone, when the direct link connects, and whenever the watch says `state` (which it does by
itself when a test starts or ends, a result is deleted on it, its settings change, a phone connects,
or going back to the clock cut a transfer off). A sync is a `beeptest-sync` line, which carries the
deletes the watch hasn't done yet, `presets` 6 (this phone knows presets 0 to 5: until a phone
has said it knows a preset, a watch on it leaves `p` out of `state`, since an older phone app refuses
a whole `state` with a `p` it doesn't know) `police` 1 (the same for the police test, `p` 3, as
a 0.0.8 watch reads it), `table` 1 (the same for a table of your own, as 0.0.10 reads it), `edit` 1 (this phone edits scores, as 0.0.11 reads it) `alt` 1 (it knows alternating levels, as 0.0.27 reads it) and `iv` 1 (interval training, as 0.0.37 reads it), and the watch answers `state`. Then:

- The phone saves what the watch said (its version, course, GPS speed, speeds when it has them,
  the running test) and
  deletes every result the watch says was deleted on it, with its log. While a test is running on
  the watch that's all: the watch would answer any `get` with `busy`, and it says `state` again
  when the test ends, which starts the next round.
- If there are deletes the watch hasn't done yet, and this `state` isn't the answer to a
  `beeptest-sync` that the phone sent in answer to a `state` with all of them, that sync goes now,
  with an `n` of its own, and the round waits for its answer, which echoes the `n`. A `state` the
  watch sent by itself (its `n` is `""`) says nothing about the deletes, and a sync sent while no
  watch was connected was dropped (Gadgetbridge drops what it can't deliver); the watch is there
  now, so this one reaches it, and if the link drops again first, the next `state` has it sent
  again. So a delete made while the watch was away goes to it as soon as it's back in touch, even
  with the app closed, and only a history fetched after the answer (or the same `hist`) settles
  it. The answer to any of the last 8 such syncs counts (one can be on its way while the next
  goes). A watch app from before `n` sends `state` without one: then the first `state` within
  10 s of such a sync is taken as its answer.
- If the watch's history isn't the one the phone last fetched whole (`hist`, its length and CRC),
  it's fetched again (`beeptest-get` `beeptest.json`), and taken in only when it arrived whole and
  its CRC matches: new results are added, known ones updated, and results the watch no longer
  lists are kept. A result deleted on the phone never comes back, and a delete stays pending until
  the watch's history no longer lists it.
- Then each result whose log isn't on the phone yet, one at a time, not the running test's: it's
  asked for from the size of what's already here (`logs/<f>.part`), so a transfer cut off (the app
  killed, the watch out of range) carries on where it stopped. Each piece is appended only if it's
  the next one and its CRC is right; a broken or short transfer is asked for again, at most 3 times
  a file a round, and a transfer that stops for 10 s while the app is open counts as broken. A
  complete log is renamed to `logs/<f>`. A `logend` shorter than what's here (the watch's file
  isn't the one the partial came from) drops the partial, and the log is asked for from the start;
  `len` `-1` marks the result as having no log, which isn't asked for again.
- `busy` (a test started on the watch mid-round) stops the round: the watch says `state` when the
  test ends, which starts the next.
- A `beeptest-sync` that gets no `state` within 10 s while the app is open shows as "The watch isn't
  answering" on Results and Watch.
- A delete on the phone stays pending (in every `beeptest-sync`) until the watch is seen without
  it after it was sent it, as above: a history fetched in that round that doesn't list it, or a
  `state` whose `hist` is the history last fetched when that doesn't list it (a result the watch
  had already forgotten leaves its history as it was, but `lib.js` keeps its log file, which only
  the delete erases). A delete made mid-round isn't settled by that round's history, which was
  asked for before it.
- Deleting the result whose log is being fetched ends the round; the watch's answer to the sync
  starts the next (or the pages say it isn't answering). A log that can't be marked as having
  none (the phone's storage full, say) is given up on for the round rather than asked for again
  at once.
- The 10 s waits count from the phone's clock as it is when they're checked, so a clock set back
  doesn't stop them.

**Speeds.** The watch's Speeds setting picks one of four speed progressions (`lib.js` `PROGS`,
`tables::PROGRESSIONS`: 0, 8.0, 9.0, 9.5... km/h, the standard; 1, 8.0, 8.5, 9.0...; 2, 8.5, 9.5,
10.0...; 4, 8.5, 9.0, 9.5..., from Beep Test 0.0.9) or the police test (3, below), and each has its own
shuttles a level, so a result is only comparable with others on the same course and progression.
A watch whose engine has them says `p` in `state` and in each history entry (and a fifth field,
the progression, on a log's start line); one from before them says none, which is read as the
standard speeds. The phone keeps a result's `p` (`results.json` from before it reads as 0), counts
its shuttles on its own tables (`src/tables.rs`), marks the best of each course and progression,
draws a progress line for each, and says the speeds on a result's card and page when they aren't
the standard ones, as the watch's result screen does. Settings always offers Speeds, since the
phone's own tests run on them; a `beeptest-set` with a `p` to a watch without them (its last
`state` had no `p`, `WatchState::p`) is ignored there, as a bad course is. A history entry with a `p` that
isn't a preset (0 to 5), or custom speeds out of range, is skipped, as one with a bad field is.
Settings, the chart and its key show the presets by their speeds, not their index
(`tables::SHOWN`): 8, 9 / 8, 8.5 / 8.5, 9 / 8.5, 9.5 / UK police (15 m), then Custom. A preset
keeps its index for good, so a new one goes on the end of `PROGRESSIONS` (and `PROGS`), and
`PRESETS` grows with it.

**Which presets a watch has.** A watch app from 0.0.9 says how many presets it has in its
`state` (`presets` `"5"`); 0.0.8 says only `police` `"1"` (4: the police test); older ones neither
(3). `link::State::presets` and `WatchState::presets` keep the number (`tables::watch_presets`),
and `WatchState::takes` sends a preset past the first three only to a watch that has it: to an
older one it stays pending, the phone's, with the too-old note on Settings and the update button,
and the Test page runs it alone. The next preset needs no new flag: the two counts carry it.

**Any course, custom speeds.** A watch with the live link (`live: "1"` in its `state`) takes any
course from 5 to 100 m and custom speeds, `[start, inc]` (km/h at level 1, and added each level),
as well as the presets. In text (`state`'s and `live`'s `p`, a log's start line) a progression is
its index or `<start>+<inc>` (`"8.5+0.25"`), in JSON (`beeptest-set`, `beeptest-start`, the
history) a number or `[8.5,0.25]`: `tables::Prog` reads and writes both. Only the standard speeds
on 15 and 20 m have the classic tables; everything else has the fewest shuttles that make each
level last over a minute, as `lib.js` works them out. The phone sends a course other than 15 or
20 m, or custom speeds, only to a watch with the live link.

**An edited score.** The runner can correct a result's score on its page (`ui/result_edit.rs`).
`results.json` keeps the recorded entry as the watch sent it and the edit beside it, `"el"` and
`"es"`, with `"ep": true` while the watch hasn't been seen with it (an edit taken off is pending
too, with no `el`). The store hands out the edited score in `TestResult::entry` (`l`, `s`, and
`d`, worked out on the result's own course and table, `store::edited_distance`) and the recorded
one in `TestResult::edited`, so Results, Best, the progress chart and the result page go by the
edited score without knowing, and Share TCX's notes say it (`beeplog::to_tcx_with`); the log is
never changed. A score its test can't have is refused (`tables::is_score`). A watch app from
0.0.11 says `edit: "1"` (`State::edit`, `WatchState::edit`) and keeps edits on its history entry
(`el`, `es`, `ed`); the phone's `beeptest-sync` says `"edit":1`. `Input::Edit`, and every `state`
from such a watch while no test runs, send each pending edit (`link::edit_line`), then a
`beeptest-sync` with an `n` of its own (as for deletes); its answer has the history fetched
(`link::parse_history_edited`, `Store::merge_history_edited`), which settles an edit when it shows
it, or when it no longer lists the result. The phone always wins: a pending edit isn't undone by a
history without it; a settled one follows the watch's history. An older watch is never sent one
(the result page says the watch shows the recorded score until it's updated); a test run on the
phone alone is edited on the phone only, never pending. A phone app from before edits ignores
`el`, `es` and `ed` (`link::history_entry` reads the recorded fields), so a history with edits
syncs to it as before (`tests/fixtures.rs` checks).

**A note.** A result's page has Notes, a box to type in (the keyboard for words, with
suggestions). What's typed stays on the page (`result::State::note`) and is saved (`Input::Note`,
`Store::set_note`) when the box is left (putting the keyboard away leaves it too), the page is
(`App::open`), or Share is pressed, so a
sync reloading the page meanwhile loses nothing. `results.json` keeps it as `"note"` on the result,
trimmed, at most 2000 characters; an empty one takes it off. It's the phone's alone: no message
carries it, so the watch (and an older phone) never sees it, a history from the watch leaves it
alone, and it goes with its result. Results shows its first line on the card; Share TCX puts it
after the result in the activity's notes (`beeplog::to_tcx_noted`); the CSV stays the log's.

**A table of your own.** Changing a level of custom speeds (Levels, from Settings) turns them into
a table: `t<speed>x<shuttles>` a level, joined by `;` (`"t8.5x7;9x8;9.5x8"`), 1 to 21 levels,
speeds 3 to 25 km/h as JavaScript prints them (two decimals at most, no trailing zeros),
shuttles 1 to 99. It's the same string in text and in JSON (`"p":"t8.5x7;9x8"`), and only the
string a table prints is read (`8.50x7` isn't). `tables::Table` keeps it inline, so `Prog` stays
`Copy`. A watch app from 0.0.10 says `table: "1"` in its `state` (`State::table`,
`WatchState::table`); the phone sends a table only to such a watch (`tables::watch_takes`), and
keeps it pending for an older one, with the too-old note. `link::EXTRAS` lists `police`,
`presets`, `table`, `edit` and `alt`, so `WatchReceiver` passes them on (before, it read neither of the first
two, so an event that came through Gadgetbridge's broadcast never said them).

**The UK police test.** Speeds' fourth preset, `p` 3 (`"3"` in text, `3` in JSON;
`Prog::POLICE`), is the UK police 15 m test: not a progression but a table, `POLICE_TABLE` in
`src/tables.rs` (17 levels, each its shuttles and its seconds a shuttle, measured from the College of
Policing's recording), always on 15 m
(`tables::course_for`). A shuttle's time is the table's, and the speed shown is 15 × 3.6 /
seconds to one decimal (`speed_text_for`). Its results are compared only with each other: the
best and the chart's line (its own blue) are the police test's own. Settings' Speeds offers it as
**UK police (15 m)**: chosen, Distance shows 15 m, not a choice, with why, and the line under
Speeds its 17 levels and the 5.4 standard, with Levels marking it in the table; another Speeds frees Distance (still at 15 m). A
`beeptest-set` with it says `m` 15 too; a course alone other than 15 m takes the setting back to
the standard speeds, as the watch's menu does. The test goes to a watch only if its `state` says
`police: "1"` (Beep Test 0.0.8 and later, `WatchState::takes`): to an older one the phone sends
only the 15 m, keeps the police test pending, says on Settings that the watch app is too old for
it (with the update button), and its Test page runs it alone, saying the watch app needs
updating. The Test page names it ("15 m · UK police test"), and its ring, shuttles and speed come
from the table.

Everything the phone needs to carry on is on disk, so a round interrupted by the app being killed
carries on at the next `state` or sync. Since the receiver is exported (Gadgetbridge has to reach
it), any app on the phone can send it an intent: file names must be the watch's
(`beeptest.<digits>.csv` or `beeptest.json`), a log is refused past 4 MB and the history past 64 KB,
`state`'s `del` past 30 names (as many as the watch remembers), and numbers must parse.

### Updating the watch app

The APK carries the Beep Test of its own commit (`src/watch-app.json`, made by `npm run watch-app`
from the watch's files; the watch's tests fail while it's out of date, and so does GitHub). The
Status page's **Watch app** row says which the watch has (its `state`'s `v`) and which the app
carries, and offers the button: **Install Beep Test &lt;version&gt;** (the version the APK carries, as in
every line below) while the watch has never said (one from
before 0.0.5, or none: the row is open then), **Update the watch app** when its version is older (compared number by
number; an old-style two-number version reads as 0.0.x, so a watch on 0.05 has 0.0.5 and is shown so, and one that
isn't a version at all counts as never said), **Reinstall Beep Test 0.0.N** when it's the same, and nothing when the watch has a newer one. It's off,
with a note, while the watch's last `state` names a running test, and the watch refuses one then
too. Nothing installs by itself. The same button is on Results while there are no results, and
under "The watch didn't answer", since a watch without a Beep Test that syncs never answers.

Pressed, the update goes the way every line goes (Gadgetbridge's broadcast, or the direct link):
Ctrl-C on its own, then a second later all of it (some 90 lines, about 50 kB) in one send. The row says
"Updating..." with "Sending &lt;version&gt; to the watch..." and "Keep this app open until the watch says
it's done", and the watch shows "Updating Beep Test". The watch answers `updated`: lines that went
missing are sent again with the last line ("Sending 2 lines again (try 2 of 8)..."); no answer in
30 s plus a second per 400 bytes, or an answer asking for nothing, sends Ctrl-C and all of it again
("Sending it all again (try 3 of 8)..."); after 8 tries it gives up and says so, or after 2 when
the watch hasn't answered this update at all (nothing is listening: Allow Intents off, Gadgetbridge
not connected to the watch, the direct link down), rather than holding the sync for a quarter of an
hour. While it's on its way, **Stop the update** under it stops it (nothing more is sent, and the
sync goes again; a watch waiting for more cleans up by itself). Installed, the row
says "Installed &lt;version&gt;" and the summary "Beep Test &lt;version&gt;, up to date"; the watch reloads and its new
boot code says `state`, and the phone syncs 6 s later unless that has started a round already. A refusal says why ("a test is
running on the watch", "the watch hasn't the room for it") and the sync goes at once. A failure
stays on the row until the watch says it has that version after all (the App Loader put it on,
say), if it hadn't before. Results offers the button only when the watch needs it (never said, or
older); sending the same version again is the Status page's.

While it's on its way the sync's lines wait (`platform::dispatch` drops them, and Sync watch and the
watch's settings are off), since a line in the middle of the update's would spoil both: a `state`
from the watch is still taken in. It needs the app open: the watch's answers arrive through it, and
the resending is done from the UI's tick. A watch left waiting cleans up by itself after 30 s and
keeps the Beep Test it had. The watch's side, line by line, is in `docs/DEVELOPMENT.md`
("Updating the watch app").

### The watch without Gadgetbridge

Settings has **Connect to the watch directly, without Gadgetbridge**, off by default. On, the phone
app is the watch's Bluetooth central itself and Gadgetbridge isn't needed, as in blink
(`src/watch_ble.rs`, `src/platform/android/ble.rs`). Nothing changes on the watch: it's the same
Nordic UART service and the same lines Gadgetbridge writes and reads. The watch takes one phone
connection at a time, so Gadgetbridge has to let go of it first (disconnect it there).

- **Turning it on** asks for "Nearby devices" (`BLUETOOTH_SCAN`, without location, and
  `BLUETOOTH_CONNECT`) on Android 12 and later, with notifications on 13 and later so the service's
  notification shows. Android 11 and earlier only find Bluetooth devices for an app with location,
  so there it asks for that instead (the manifest asks for location on those versions only). It
  opens a pop-up that scans for `Bangle.js ...` watches, nearest first; tap one. A watch connected
  to Gadgetbridge (or anything else) doesn't advertise, so it isn't listed until Gadgetbridge lets
  go of it. Android 11 and earlier also find nothing while the phone's Location is off (and say
  nothing about it), so the pop-up says to turn it on (`platform::location_off`).
- **The connection** is `connectGatt` with `autoConnect`, so Android connects whenever the watch is
  about, and again after it goes out of range. It asks for a 131-byte MTU, finds the UART service,
  turns notifications on, and is up. A timer checks every 20 s while it's wanted, for Bluetooth
  turned back on or the permission granted later, and sends the clock again after a time zone
  change or the clock being set, as Gadgetbridge does.
- **Finding the watch again** (`watch_ble::reach`): `autoConnect` only finds a device whose address
  type Android knows, and Android forgets the type of a device it isn't paired with (the watch
  isn't) when Bluetooth starts, after a reboot or turning it off and on. Taken as public, the
  watch's random static address never matches. On Android 13 and later the device comes from
  `getRemoteLeDevice(address, type)`, the type read off the address (its top two bits set:
  random). Before 13, until a scan has seen the watch or the link has connected since Bluetooth
  came on, a scan filtered by the watch's name (so it runs with the screen off) looks for it
  beside the waiting connection, and once it sees the watch the connection is made again. A
  connection still waiting after 5 minutes is made again the same way, looking for the watch too.
  On Android 10 and 11, with location allowed only while the app is in use (the manifest doesn't
  ask for it in the background), a scan started from the background (after a reboot, from
  `BootReceiver`, or the 5-minute retry with the app closed) gets nothing for as long as it runs,
  so opening the app starts it again, with the connection (`ble::in_front`, from `ui_loop`'s
  `resumed`); started then, it goes on getting results after the app is closed. Until the app is
  opened, the link waits. Android 11 and earlier also give the scan nothing while the phone's
  Location is off: the link then says so ("Turn on Location to find it", on Settings and Watch)
  rather than "Looking for it", and goes back to that within 20 s of Location coming on.
- **While the app is closed**, `WatchService` (a `connectedDevice` foreground service, started by
  the app and by `BootReceiver` after a reboot or an update) keeps the app running with a quiet
  "Watch link on" notification in its own channel, as Gadgetbridge's own service does.
- **Freeing the watch**: while the switch is on, the phone takes the watch back as soon as it
  advertises, so the App Loader or the Web IDE on a computer can't connect to it. Turn the switch
  off (which closes the connection) or the phone's Bluetooth first, and on again afterwards.
- **On connecting** the phone writes what Gadgetbridge does first: a Ctrl-C on its own (the
  console drops what comes in the same write as one), then 0.3 s later
  `setTime(...);E.setTimeZone(...)`, and then it syncs.
- **Writes** go in MTU-sized pieces, one at a time, each waiting for the last
  (`onCharacteristicWrite`), and stop while the watch says XOFF until XON. A line while the watch
  isn't connected goes to Gadgetbridge instead, as in blink: the watch may still be Gadgetbridge's,
  and the link syncs once it's up.
- **Reads**: what the watch prints is split into lines, and an intent message for
  `com.cbishopvelti.beep.WATCH` goes through the same code as `WatchReceiver`'s broadcast. Anything
  else the console prints is ignored.

## The phone's test

The Test page runs a test on the phone, in step with the watch when it can be (`src/run.rs`; the
messages are in `docs/DEVELOPMENT.md`, "The watch link").

- **The live link.** The page showing sends `beeptest-live` (on), and so does a test counting down
  or running, on any page (so a stop on the watch is heard): again every 5 s while the app is on
  screen (the UI gave an input in the last 3 s), and off once the page has gone and no test is
  active; only to a watch whose last `state` had `live`. In the background the repeats stop, and
  the watch stops sending `live` 15 s later; back on screen, `beeptest-live` goes at once. A
  dropped direct link loses the test's watch at once, and `beeptest-live` goes again when it's
  back.
- **The clock.** The phone keeps every test on its own monotonic clock (`platform::mono_s`), never
  a wall clock. On Android that's `CLOCK_BOOTTIME` (`elapsedRealtime`'s), which counts the time
  the phone was asleep: a test run alone with the phone locked is where it should be on waking
  (Rust's `Instant` is `CLOCK_MONOTONIC`, which stops while the phone sleeps). For a `live` with `st: "run"`, the test started at `received - t`; messages arrive
  late by a varying amount, so it keeps the earliest such estimate for a test (`f`). The page's
  clock doesn't jump to a new estimate: it runs up to half as fast again, or half as fast, until
  it's there (`run::SLEW`; more than 1.5 s off, it jumps), so the rings move smoothly; the
  countdown's ring drains its whole circle in as little as 1 s, where a jump of the link's delay showed. Level,
  shuttle, time left, speed and distance are worked out from `tables.rs` every frame. Heart rate
  and GPS speed are shown as last heard, and blank after 5 s without one.
- **Start** begins the phone's own countdown at once (Technical settings' Countdown, 3 s at first), and sends `beeptest-start` with the
  phone's test settings to a watch with the live link. With a watch that takes `beeptest-shift`
  (0.0.14, `state`'s `shift`) the test keeps the phone's time: the watch's `live` never moves the
  page's clock, and the phone has the watch move its start to the phone's (`run::Align`: each
  message the watch answers bounds the watch's start between `sent - t` and `heard - t`, and the
  phone asks for a move of the middle of that to its own start, up to 3 times before the last half
  second of the countdown; see "Whose clock" in `docs/DEVELOPMENT.md`). If a move isn't answered
  in 2 s, or the watch's start is still some 0.1 s off when no more can be asked, the phone
  follows the watch after all. With an older watch app the first `live` with `st: "run"` that
  comes is adopted (the watch's timeline: a shift of the link's delay, which the clock catches up
  with). With none within 3 s (no
  watch, an older watch app, the link down) the phone carries on alone, and sends `beeptest-stop`
  with `cancel`, after the start, so a start that reaches the watch late doesn't leave a test
  running there. A test the watch then reports anyway, starting within a few seconds of the
  phone's, is that one: it's cancelled again (and once more on Stop), and never followed, even once
  the phone's test is done. Any other test that appears on the watch doesn't take a phone-alone
  test over. With no test on the phone, a test the watch reports
  is followed. A test followed that the phone hears nothing of for 10 s carries on by the phone's
  clock ("lost"), without heart rate.
- **Pause** keeps the test as it was (`Snapshot::paused`) while its clock runs on underneath, and
  sends `beeptest-pause`; Resume moves the start later by the pause, Rejoin doesn't, and both send
  `beeptest-resume`. Until the watch's `live` agrees (`ps`) its time isn't followed, and after 2 s
  it's told again; one that went on by its own menu is followed. A watch app before 0.0.33 isn't
  told, and only Rejoin goes on then. Finish while paused scores the test as of the pause, and so
  does an hour of it (`run.rs`, "Pausing"). The heart rate heard meanwhile is kept aside, for the
  rings' and the graph's faded parts (`ui/heart.rs`, `Trail`): Rejoin makes it the test's, Resume
  drops it. The watch does the same with its log.
- **Stop** sends `beeptest-stop` (Finish) or `beeptest-stop` with `cancel` (Cancel, Delete) for a test in step
  with the watch; before the start it's a cancel. A `live` with `st: "idle"` and `end` ends the
  test followed: saved (its result comes through the sync, `Finished::f` names it) or cancelled
  (Ready again, saying so). A test the phone stopped isn't followed again until the watch's `idle`
  for it: the watch's events come in order, so a `live` of that name after it is a new test.
- **An end the phone didn't hear.** A `state` whose `run` isn't the test followed (stopped on the
  watch while `live` was off), or an `idle` with no `end` while following, ends it with no score
  worked out on the phone's clock (`Finished::unheard`): past the test's end it's complete, in
  the countdown it's cancelled, and otherwise it's "ended on the watch" until a sync round
  (`run::Input::Synced`) brings the watch's result, whose score it then shows, or finishes,
  after a `state` since, without one: then it was cancelled, and the page is ready again. A
  `state` without the test while the watch is joining is left alone (it may predate the start).
- **Closing the app** (swiped away in Recents) stops the test, as Finish does: a test in step
  with the watch is stopped and saved there too (cancelled in its countdown, or while the watch
  is joining), and one run alone is saved on the phone (`run::Input::Closed`,
  `platform::closing`). Without that the watch, hearing nothing more, would run on alone.
  `TestService` keeps the process while a test runs, so a swipe doesn't just end it: its
  `onTaskRemoved` and `MainActivity`'s `onDestroy` (finishing) both say so, and the first stops
  the test; over the direct link it then waits up to 1.5 s for the line to be written before the
  process ends. Back and Home only hide the app, and the test goes on. A test the watch started
  while the app was hidden has no `TestService` (Android refuses one from the background), so a
  swipe may end the process before it's heard.
- **A test run alone** is saved on the phone as a result of its own, `beepphone.<secs>.csv`, a log
  in the watch's CSV format (without heart rate) and its entry in `results.json`; its delete
  leaves no tombstone, since the watch never had it.
- **The cues** (a tick each second of the countdown, one beep a shuttle, two a level, one long at
  the end) are played by the phone at its own times, each once, when "Beep on the phone" is on.
  The end of a shuttle that is a target (a police role's standard, 5.4, 5.7, ... 10.5, with
  Settings' "Police role levels on the rings" on, or one of the runner's own from the Levels
  pop-up; on another test than the police test, the same level and shuttle of its table) also
  rings a bell (`Cue::Role`): once a point, however many targets share it, when "Bell at each
  target and new PB" is on, whether
  "Beep on the phone" is or not (the watch may be doing the buzzing). On a shuttle it rings in
  the shuttle's beep's place, on the beat (`Cue::Bell`, `run::sounds`; the beep is back with the
  bell off). At a level's last shuttle it comes with the level's two beeps and is heard after
  them: that sound starts with half a second's silence (`Beeper.java`), and a cue rewinds only
  its own track, so neither cuts the other short.
- **Passing the personal best** (the purple PB line on the whole-test ring: the best result of
  the test type being run, its course, speeds and treadmill setting, `Store::personal_best`)
  rings the same bell, with the same switch, as the test passes it: as its shuttle is completed,
  where the ring's fill crosses the PB line (9.4 completed for a 9.4), with targets or none; a target at that point shares its bell. With
  no result of the type yet there is none to pass. Looked up at the first beep after the test
  begins (or its type changes, following the watch's test), so a result saved meanwhile
  counts from the next test.
- **What's said at each new level.** As each level begins, level 1 as the test starts,
  with its two beeps, the phone says it with Android's text to speech, as Settings' "Say at each
  new level" has it (three switches, all on at first, whether "Beep on the phone" is on or not):
  "Level 6." "11.5 kilometres an hour." (the speed the Test page shows, a whole number without
  ".0": "12 kilometres an hour."), on a treadmill "Incline 3.4 percent.", "Heart rate 152."
  (the mean of the heart rates the watch sent over the level just finished, a sample each, a
  second apart, to the nearest bpm: left out when none was heard, as with the phone alone, and
  at the start). Only the parts switched on, in that order; nothing when all are off. It's said once the cues it comes with are over (the level's two beeps, and
  the bell when a role's standard was the level's last shuttle: `Beeper` knows how long each
  cue it played lasts), on the media volume, a new line cutting one still being said short. The
  voice is started as a test starts counting down, when any of the three is on, so it's ready
  by the start (a slower one says level 1 once it is, up to 4 s late), and let go with the tones
  after the test; with no text to speech engine, or no voice, nothing is said (logged once).
- **What's said as a target is reached.** With the bell (whether it rings or not), when
  Settings' "Say each target and new PB" (on at first) is on, the phone says the
  targets at that point: "PSU level achieved.", "Dog handler and Mounted level achieved.", "My
  best level achieved." (`run::Reached`, the roles' short names and the runner's own), then
  "Personal best passed." as the test passes it (`run::PB_PASSED`). Where a standard
  falls on a level's last shuttle it's said in the same line as the new level, first: "Cyclist
  level achieved. Level 6. ..." (`run::words`), so neither cuts the other short. The voice is
  got ready for a test with this on alone too (`TestSettings::speaks`). In `test.json`'s `say`
  as `role`.
  The cues and what's said come from the frames: the UI's while it draws (the screen is kept on
  while a test counts down or runs), and, once those stop for 50 ms (the power button turned the
  screen off, or another app is in front), the test clock's (`platform::start_test_clock`, a
  thread that looks every 10 ms while a test is active, and passes on the motion sensors'
  readings too). Meanwhile `TestService`, a media playback foreground service with a "Beep test
  running" notification and a partial wake lock, started and stopped with the screen kept on,
  keeps the process from being frozen and the CPU running, so the test beeps and speaks with the
  screen off. (Android refuses it to a test that starts while the app is in the background, a
  test the watch started: that one beeps only on screen.) A cue more than 0.5 s late is dropped
  rather than played late, and what's said with it too. A line still waiting for its beeps, or
  being said, is dropped when the test ends (Finish, Delete, the watch's stop), so it's
  never said over the end's tone.
  Inputs from outside the UI (the watch's events, the link) never play one themselves: the end's
  beep that a `live` brings waits for the next frame, and is dropped if that's more than 0.5 s
  later. Back mid-test leaves it running: Results shows a banner, for the phone's own test too,
  with the way back to the Test page.
- **The test settings** (course, speeds, GPS speed, Beep on the phone, and the phone's own
  beside them) are kept in `test.json`.
  The first three are the watch's too: a change on the phone goes with `beeptest-set` at once and
  is pending until a `state` says it; a `state` that doesn't goes again, unless the watch changed
  that setting itself since its last `state` (the later change wins), or hasn't taken it after 3
  tries; one that isn't pending follows the watch. That's by the values, for a watch app before
  0.0.25. From 0.0.25 each `beeptest-set` carries an `sn` (the phone's clock in ms, or one past
  its last: each new and higher) and every `state` says the last one the watch took, so a
  `state` says which of the phone's lines it includes (`sync::Answer`): a switch tapped a few
  times quickly gets the earlier taps' answers after the last tap, and by their `sn` they aren't
  changes made on the watch, so the phone's last stands, pending until the `state` with its own
  line's `sn` (whose value then stands, whatever it is: nothing is given up on, or told from the
  time). A `state` with the same `sn` as the watch's last one means the line didn't get there
  (or they crossed): it goes again with a new `sn`, unless the setting changed on the watch.
  `tests/ui_toggle_replay.rs` runs Settings against a pretend watch that answers late, says
  `state` unasked and loses lines. With the police test on either side (or on the
  watch before), the course and the speeds are one setting: a change of either on the watch since
  its last `state` makes both the watch's, so a course pending on the phone never undoes the
  police test chosen on the watch since, nor the other way round. A course other than 15 or 20 m,
  or custom speeds, stay pending, the phone's, until a watch with the live link takes them; the
  police test until one with `police` does, and 8.5, 9.0, 9.5... until one with `presets` 5 does.
The police test is kept (and saved) with `m` 15.

## Sharing an export

**Share TCX** and **Share CSV** on a result write the file to `exports/` in the files directory
(`Store::export`) and open Android's share sheet: `ACTION_SEND` with a `content://` uri from the
app's `FileProvider` (androidx.core's, authority `com.cbishopvelti.beep.files`, which hands out
`exports/` and nothing else, `app/src/main/res/xml/file_paths.xml`) and the read permission for the
app picked, in the chooser. On the desktop the file stays in `beep-data/exports/`.

## The Java side

Each stub's native methods and the Rust functions they land in (names as JNI mangles them:
`Java_com_cbishopvelti_beep_<Class>_<method>`). Each class with native methods loads
`libbeep_android.so` first.

| Class | Java | Rust |
| --- | --- | --- |
| `WatchReceiver` (a `BroadcastReceiver`, `com.cbishopvelti.beep.WATCH`) | `nativeWatch(Context, Intent)` | `platform/android.rs` |
| `BootReceiver` (`BOOT_COMPLETED`, `MY_PACKAGE_REPLACED`) | `nativeBoot(Context)` | `platform/android.rs` |
| `WatchGatt` (a `BluetoothGattCallback`) | `nativeState(BluetoothGatt, int status, int state)`, `nativeMtu(BluetoothGatt, int mtu, int status)`, `nativeServices(BluetoothGatt, int)`, `nativeDescriptor(BluetoothGatt, int)`, `nativeWritten(BluetoothGatt, int)`, `nativeChanged(BluetoothGatt, byte[])` | `platform/android/ble.rs` |
| `WatchScan` (a `ScanCallback`) | `nativeFound(String address, String name, int rssi)` | `platform/android/ble.rs` |
| `WatchService` (a foreground `Service`) | `nativeStarted(Service)`, `nativeStopped()` | `platform/android/ble.rs` |
| `ThemeStub` | none: Rust calls its static `lightBars(Activity, boolean)` | `platform/android.rs` |
| `TextInputStub` (a `View`) | `nativeCompose(int generation, String)`, `nativeCommit(int, String)`, `nativeDelete(int, int before, int after)`, `nativeRecompose(int, int back, String)`, `nativeKey(int, int keyCode)`, `nativeKeyboard(int px)`; Rust calls its static `attach(Activity)` and `restart(Activity, int generation, int field, boolean active)` | `platform/android.rs`, `ime.rs` |
| `Beeper` | none: Rust calls its static `play(int cue)` (0 a countdown tick, 1 a shuttle, 2 a level, 3 the end, 4 a police role's bell, 5 a beep reached late, 6 a police role's bell in a shuttle's beep's place), `voice(Context)` (starts the text to speech engine), `say(Context, String)` (says a new level once the cues just played are over) and `screen(Activity, boolean)` (on starts `TestService`; off stops it and hushes the voice) | `platform/android.rs` |
| `TestService` (a foreground `Service`, media playback) | `nativeClosing()` (static, from `onTaskRemoved`: swiped away in Recents). `Beeper.screen` starts and stops it; it holds a partial wake lock while a test counts down or runs, so the test clock (`platform/mod.rs`) beeps on with the screen off | `platform/android.rs` |
| `Notices` | none: Rust calls its static `shown(Context)` (whether Android shows the test's notification) and `allow(Activity)` (asks to allow notifications the first time on Android 13+, else opens the app's notification settings) | `platform/android.rs` |
| `MainActivity` (the `NativeActivity`, the manifest's launcher) | `nativeClosing()`, when it's finishing (swiped away), before its `onDestroy` ends the process | `platform/android.rs` |

**Why `MainActivity`.** `NativeActivity.onDestroy` blocks Android's main thread until
`android_main` returns, and it never does: winit 0.30 drops `onDestroy`, and it allows one event
loop per process, so `android_main` couldn't run again in that process anyway. When the activity
is destroyed and the process lives on (swiped away in Recents while `WatchService` keeps the
process, or a configuration change), the main thread would hang, and every broadcast with it,
until Android killed the app for not answering. So `MainActivity` ends the process first.
`WatchService` is `START_STICKY`, so Android starts it again in a new process, and the next launch
gets a new process too. The manifest's `configChanges` lists every change the window takes as it is
(size, font scale, locale, dark mode, ...), so those don't destroy the activity at all (the app
looks at the font scale every couple of seconds, as at the theme). Back on
Results doesn't either: winit reports every key as handled, so Android wouldn't act on it, and
the app calls `moveTaskToBack` itself (`platform::leave`), which keeps the activity.

Everything else is Rust calling Android's own classes over JNI, from whatever thread it's on
(attached to the JavaVM for good), loading the app's own classes and androidx's `FileProvider`
through the app's class loader, since a native thread's `FindClass` only sees Android's.

## Shared fixtures

The phone's tests and the watch's read the same files in `tests/fixtures/` at the repo root, so a
change on one side that the other doesn't expect fails a test:

- `phone-lines.txt`: one of each line the phone sends, exactly as `link.rs` builds them.
  `tests/fixtures.rs` fails when the file is out of date; `BEEP_BLESS=1 cargo test --test fixtures`
  writes it again, and then the watch's `tests/fixtures.test.js` checks the watch reads every line.
- `watch-lines.txt`: what the watch printed for a scripted exchange, written by the watch's tests
  (`BEEP_BLESS=1 node tests/run.js tests/fixtures.test.js` at the repo root). `tests/fixtures.rs`
  feeds it through `link.rs` and the sync engine and checks the results and logs it leaves (one of
  them on speed progression 1, as an engine with the Speeds setting writes it). After the exchange
  (its first 21 lines) comes the live link: two tests started from the phone on 18 m with custom
  speeds, one cancelled, one saved; then the UK police test, set on 15 m, started from the phone and run on the watch
  to its end after level 13, its result and log fetched; then a table of your own
  (`t12x2;14.4x1;18x2`, three levels on 10 m, from a watch that says `table`) set and started from
  the phone with the Test page open and run on the watch to its end, 12.5 s in, its result and log
  fetched. `tests/fixtures.rs` checks each event as the phone reads it,
  then replays the whole file through the engine with the phone's own inputs: it must send
  exactly the lines the watch's script sent (the table part's repeats of `beeptest-live` on as
  the phone's own timer has them), follow the watch's timeline (on the table, level by level),
  and end with the saved tests' results and logs. The exchange's
  `beeptest-sync` carries the `n` the phone's engine gives its sync at the time the test runs it
  (`N` on both sides).
- `update-watch.txt`: what the watch printed for an update that lost lines 3 and 10 and corrupted
  line 20 (`BEEP_BLESS=1 node tests/run.js tests/update.test.js` writes it). `tests/fixtures.rs`
  feeds it to an `Updater` over the update this app carries: the first answer must send exactly
  those three lines and the last, the second leave it installed. The update's own lines are
  `src/watch-app.json` itself, which the watch's tests send to the emulator as it is.
- `beeplog/`: logs (`police.log` a UK police 15 m test, `speeds4.log` a test on 8.5, 9.0, 9.5...), and the TCX, CSV and result text `beeplog.js` makes of them
  (`node tests/fixtures/beeplog/make.js` makes them again after a change to `beeplog.js`), which
  `tests/beeplog.rs` compares the port with, byte for byte.
- `tables.json`: `lib.js`'s `position` and `result` at every shuttle of each course and speed
  progression (custom courses and speeds among them, tables of your own (3 levels, and 21 uneven ones), and the police test, asked for on 15 and 20 m), also written by `make.js` (after a change
  to `lib.js`'s tables), which
  `tests/tables.rs` compares `src/tables.rs` with. GitHub runs `make.js` on every pull request and
  fails when what it writes isn't what's checked in.
- `table-strings.json`: which custom table strings `lib.js` takes and refuses, with each valid one's
  levels, and the table the first edit makes of custom speeds (`made`), also written by `make.js`;
  `tests/tables.rs` checks the phone takes and refuses the same and makes those tables byte for
  byte, and the watch's `engine.test.js` that the emulator does too.

## What has been tested

**Nothing has run on a real phone yet, or against a real watch or Gadgetbridge.** The APK hasn't
been built here either: the Android SDK can't be fetched where this was written, so the first build
is GitHub's workflow's.

What was checked without them:

- On the desktop: `cargo test` (the sync engine against a fake watch over a lossy link, the store,
  the link's lines and checks, the log port byte for byte against `beeplog.js`, and the pages
  clicked through headlessly), and every page looked at in both themes, at 411 and 360 points wide (the Test page and Settings at 320 too, with the largest text).
- The watch's side, in the emulator (`npm test` at the repo root), including the shared fixtures:
  the watch reads every line the phone builds, and the phone's sync engine takes what the watch
  printed for a scripted exchange and stores the right results and logs.
- The Android code type-checks for `aarch64-linux-android` and `x86_64-linux-android` and passes
  clippy, and a static build of the library for `aarch64-linux-android` exports
  `ANativeActivity_onCreate`, `android_main` and every `Java_com_cbishopvelti_beep_*` function.
- The Java stubs compile (`javac` against Robolectric's `android-all` jar for Android 16), the
  headers `javac -h` writes from them match the Rust functions' names and parameters, and every
  Android method and field the Rust calls (85 calls, and since then the direct link's search for
  the watch, `getRemoteLeDevice`, `LocationManager` and `Configuration.fontScale`) was checked by
  name, signature and static-ness against that jar's classes. Only `FileProvider.getUriForFile`, which is androidx's,
  wasn't (its documented signature is used). `Beeper.say`, `Beeper.voice` and `Beeper.hush`, and the
  `TextToSpeech` and `Handler` calls they make, compile against that jar too, and their descriptors are the
  ones `platform/android.rs` calls.

What to check first on a phone, in this order (the app's logcat, [above](#building), shows what it does):

1. **It installs and opens**: the icon, the Test page ready to start (the app opens on it), the
   Results page with its empty-state words, the status and navigation bars clear of the page and
   their icons readable in both themes, the menu (it follows a finger dragging it left and shuts,
   or springs back after a short drag), pull down to sync on Results and Watch, and Back (closes
   the menu, then back to Test, then the app goes to the background and opens again where it
   was).
2. **Gadgetbridge, phone to watch**: with "Allow Intents" on, Sync watch reaches the watch (the
   first `adb` line in `docs/DEVELOPMENT.md`'s "Trying it by hand" does the same by hand), and
   Gadgetbridge shows no "Malformed JSON" pop-up.
3. **Gadgetbridge, watch to phone**: the watch's `state` arrives (Watch says when it was last heard
   from), then the results and their logs, with "Fetching 1 of N logs..." on Results.
4. **With the app closed** (swiped away, not force-stopped, which stops Android delivering
   broadcasts to it until it's opened again): finish a test on the watch; its result and log are
   there when the app next opens. Delete a result on the watch: it goes from the phone.
5. **Delete on the phone**: the result goes from the watch's Results menu at the next sync. Delete
   one with the watch out of range and the app then closed: it goes from the watch once the watch
   is back and Gadgetbridge connects to it.
6. **Updating the watch app** (Watch, the Watch app row), through Gadgetbridge and over the direct
   link: onto a watch with 0.03 (0.0.3) or 0.05 (0.0.5), and with the current one (Reinstall). The watch shows
   "Updating Beep Test", then starts again with its results and settings as they were; the row says
   "Installed"; the launcher still lists Beep Test, its widget shows during a test, and the App
   Loader sees the new version. With a test running the button is off. How long it takes, and how
   many tries, in the app's logcat ("watch app: ...").
7. **Settings' Beep test**: 15 m and GPS speed reach the watch's start screen and the "not on the
   watch yet" note goes once it answers; so do the speeds, and an 18 m course and custom speeds
   with a 0.0.7 watch (a few taps on a stepper go as one change). A change on the watch shows on
   the phone. With a 0.0.6 watch, custom speeds say the watch app is too old, with the update
   button. **Not yet on a phone**: the UK police test (Speeds' UK police (15 m)) reaching a 0.0.8
   watch as 15 m and "Police 15m", the watch's start screen saying "UK police test", and a 0.0.7
   watch getting only the 15 m while the phone says the watch app is too old for it and runs it
   alone; 8.5, 9 reaching a 0.0.9 watch (its Speeds menu shows "8.5, 9", its start screen "8.5,
   9.0, 9.5... km/h"), and a 0.0.8 watch not getting it, with the too-old note. The Status page's
   line says the same as the watch.
8. **The Test page**: the rings turn smoothly, and the level, heart rate and speed read at arm's
   length, in both themes. The innermost ring has 10 levels (or Settings' Levels on the test
   ring), fills a level at a time, and on passing its last level adds one and shares the circle
   out again. With Police role levels on the rings on (it goes on with the UK police test), the roles' standards are
   ticked and named on the outer ring at levels 5, 6, 7, 9 and 10, the names inside the ring,
   upright on the lower half, readable on the track, the fill and the heart rate's colours, cut
   where the next begins; and ticked on the innermost ring, each with its name inside the circle
   along the radius to its tick, never upside down, none over another nor over Start, the
   countdown or the score; with another test, at the same levels and shuttles of its table; with it off, none. Start on the phone starts the watch's countdown with it ("In step with
   the watch"); a test started on the watch shows on the phone, with its heart rate; Stop & save
   or Cancel on either ends it on both, and its result comes over with the next sync. The beeps,
   with "Beep on the phone" on, fall with the watch's buzzes (within a tenth of a second or so),
   and stop when the app goes to the background; the screen stays on while a test counts down or
   runs, and goes off by itself afterwards. With the watch off or out of range, the phone runs the
   test alone and its result is on Results, marked as run on the phone. **Not yet on a phone**:
   the targets' bell (Settings' "Bell at each target"): two rising notes ringing at
   each standard (first at 5.4, 3:35 in), heard after the shuttle's beep rather than over it, at
   about the beeps' loudness, with "Beep on the phone" on and off, and none with it or Role
   levels on the rings off; and an achieved standard's label green on the rings, readable on the
   heart rate's colours. **Not yet on a phone** either: the voice at each new level ("Level 2. 9
   kilometres an hour. Heart rate 152."), heard in English, at the media volume, from level 1 at
   the start of a test (the engine started as it counted down); after the level's two beeps,
   not over them, nor late for the level; nothing said once Stop & save or Cancel is pressed
   just after a level begins, nor after Home there; the countdown's ticks and the start's beeps
   on time while the engine starts; each of Settings' three switches leaving its part out,
   and nothing with all off; the heart rate near what the result's levels table later shows for
   the level before; and a phone with no text to speech engine (or one with no voice) saying
   nothing, logging it once, and the test going on as ever. **Not yet on a phone** either: the
   roles said as each standard is reached ("PSU level achieved."), after the bell, with "Say each
   target and new PB" on, and not with it or Police role levels on the rings off; the bell and
   "Personal best passed." as the ring crosses the PB line.
9. **Share TCX and Share CSV**: the share sheet opens and the file arrives whole in another app
   (Strava, Drive, a mail).
10. **The direct link** (Settings): the permission requests on Android 12 and later (and location on
   11 and earlier, where the picker says to turn Location on while it's off), the picker lists the
   watch once Gadgetbridge lets go of it, the connection comes up with its notification, syncs,
   survives the app being swiped away, a reboot and Bluetooth off and on (on Android 12 and earlier
   too, where it looks for the watch first: the app's logcat says "looking for the watch too",
   then "found the watch"), and comes back after the watch goes out of range. With the switch off,
   the App Loader on a computer can connect to the watch.
11. **The font size**: with Settings > Display > Font size turned up, the text grows (up to 1.3
   times), a result's levels table still fits, and changing it while the app is open follows within
   a couple of seconds.
12. **`MainActivity` ending the process** when the activity is destroyed: Android starts
   `WatchService` again, and the app opens again cleanly.
13. **Swiping the app away during a test** (through Gadgetbridge, and with the direct link):
   swiping the app away in Recents mid-test stops the watch's test and saves it (it's on Results
   after the next sync), in the countdown cancels it, and with the watch off saves the phone's own
   result; Back or Home leaves it running.
