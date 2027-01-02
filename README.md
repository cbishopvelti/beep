# Beep Test

The multistage fitness test ("beep test") on a 20 m or 15 m course (or any length from 5 to
50 m, with your own speeds, set from the [phone app](#phone-app-android))
for Bangle.js 2, with heart rate logging you can export to your phone or fitness
service.

Tap the screen to start (the button never starts a test). The watch buzzes once at
the end of each shuttle and three times at each new level, and shows your level,
shuttle, a green bar for the shuttle (it fills over one shuttle and empties over the next, full or
empty at each buzz) and a blue one for the level, your heart rate and the target speed in
km/h side by side, and the distance so far.
Press the button for a menu: before a test it has the course, mode, GPS speed and past
results; during a test **Back to test**, **Stop & save** and **Cancel test**, and while it's
paused from the phone app **Resume** and **Rejoin**.

## Install

Open [cbishopvelti.github.io/beep](https://cbishopvelti.github.io/beep/) in Chrome
or Edge, press **Connect**, pick the watch and press the install button on Beep Test.
It's the normal Bangle.js App Loader with only Beep Test on it, rebuilt from main on
every push. Other ways to install (including trying a pull request before it's
merged) are in [docs/DEVELOPMENT.md](https://github.com/cbishopvelti/beep/blob/main/docs/DEVELOPMENT.md).
The watch takes one connection at a time: if a phone is connected to it, the watch doesn't
show under **Connect** (disconnect it in Gadgetbridge, or turn off the
[phone app](#phone-app-android)'s direct link, first).

## Usage

1. Mark out two lines 20 m or 15 m apart.
2. Open **Beep Test**. To change the course, press the button and pick **Course**
   (20m or 15m), and **Mode** for the speeds, or intervals (both are remembered; the
   start screen shows them). Tap the screen to start (or choose **Start test**
   in the menu). You get a 3 second countdown, a short buzz each second (**Countdown** in the
   menu, or in the phone app's Settings, makes it 1 to 60 seconds; press the button
   or swipe right to cancel). The [phone app](#phone-app-android) can start a test too: the
   watch opens Beep Test and counts down with it, and either can stop it.
3. Run to the other line before each cue:
   * **1 buzz**: end of a shuttle, turn and go.
   * **3 buzzes**: new level, the pace gets faster.
4. When you can no longer reach the line in time, **press the button** and choose
   **Stop & save**. The moment you pressed the button is what counts, so take your time
   in the menu. Your result is shown as `level.shuttle` (the last shuttle you completed),
   with total distance and average / max heart rate. A level run to its end counts as the
   next level reached: stopping after level 6's last shuttle scores 7.0, not 6.9 (from watch
   app 0.0.19; older results show that way too).
5. To abandon a test instead (a false start, say), choose **Cancel test**: nothing is
   saved and its heart rate log is deleted.
6. Past results are under **Results** in the menu, where you can also delete them.

### GPS speed

Turn on **GPS speed** in the menu to show live GPS speed on the test screen and record speed
and position in the log (and the TCX export). It is off by default: on 20 m / 15 m shuttles
GPS speed lags and is only accurate to a few metres, it rarely gets a fix indoors, and it
uses a lot of battery. The target speed for the level is always shown.

### Auto stop (turn detection)

The beep test's rule is that you're out after two beeps in a row that you don't reach the line
for. With **Auto stop** on (the menu: **Off**, **Warn only**, or **1** to **5 late**; **2 late**
at first) the watch's compass watches you turn at each end, and stops the test for you:

* The compass sees which way you're facing. In the middle of each shuttle (where you must be
  running that way) the watch learns what "out" and "back" look like, so it works whichever way
  the course lies and however you wear the watch. Its reading is averaged over a second, so the
  swing of your arm evens out, and readings while the watch buzzes are left out (the motor is a
  magnet).
* You must have turned by about 1.5 s after a beep. If you haven't (or you've stopped), it's a
  late beep: **two short buzzes**, and the test screen says **LATE 1/2** in red.
* Turn in time for the next beep and the count starts again. That many late in a row stops
  the test: the score is the last shuttle you reached in time (the time and heart rate log run
  to when it stopped), and the result says "stopped: 2 late".
* **Count late** (the menu, **In a row** at first) can count late beeps **In test** instead:
  that many in the whole test stop it, even with beeps made in between.
* **Warn only** gives the same two buzzes for each late beep (the screen says **LATE 3**, how
  many in a row) but never stops the test.
* Until the watch can tell out from back clearly (the first shuttle or two, or if the compass
  can't, near steel or with the watch badly placed), no beep counts as late: it never stops a
  test it isn't sure about. Stop & save works as ever.

The Beep Test phone app sets it with the rest (Settings, Auto stop), shows a late beep on its
Test page while it follows the watch, and says on a result that Auto stop ended it.

**On the phone alone.** A test the phone runs with no watch does the same with the phone's own
sensors, when the phone is on you (a pocket, an armband, your hand; it has to stay unlocked
for the beeps anyway):

* Its gyro and accelerometer give its orientation, which turns half a circle with you at each
  end. As on the watch, it learns "out" and "back" mid-shuttle and averages over a second.
* A late beep is **two short, low beeps**, and the Test page says **Late for the beep: 1 of 2**.
  The test stops at the same number in a row, scored the same way, and the result says so.
* If the phone is still (on the floor, on a bench) for 4 s, it isn't on you: the page says
  **Phone isn't on you: Auto stop is off**, and no beep counts as late until it moves with you
  again. Standing at the line before the start doesn't count.
* With the watch, it's the watch's detection, not the phone's.

### Treadmill

Turn on **Treadmill** in the menu (or in the phone app's Settings) to run the test on a treadmill
instead of between two lines. You run without stopping, at each level's speed, and the treadmill's
incline makes up for the turns you no longer do:

* At each end you speed up again from a stop: the kinetic energy ½ m v², once a shuttle. Running
  a shuttle's length L up a slope takes m g L sin a, so the slope that takes as much work has
  **sin a = v² / (2 g L)** (your weight drops out). The incline shown is its grade, 100 tan a, to
  one decimal.
* Two options, in the phone app's Settings under Treadmill (both on at first; the watch follows
  them, but only the phone sets them): **Count braking too**, as stopping takes work from your
  muscles as well, with a **Braking effort** slider for how much of it (5 to 100%; all of it at
  first): all of it is twice the work in the slope (sin a = v² / (g L)), half 1.5 times, and **Count air resistance**, the air you don't push through on a
  treadmill: its drag, ½ ρ C<sub>d</sub>A v², as a slope for your **Body weight** (set under it,
  70 kg at first), sin a = ½ ρ C<sub>d</sub>A v² / (m g), with ρ 1.225 kg/m³ and C<sub>d</sub>A
  0.4 m². It grows with the square of the speed: about 0.2% at 8 km/h, 0.9% at 18.5 for 70 kg.

  | | 20 m, level 1 (8 km/h) | 20 m, level 21 (18.5 km/h) | 15 m, level 1 | 15 m, level 21 |
  |---|---|---|---|---|
  | Speeding up only | 1.3% | 6.7% | 1.7% | 9.0% |
  | Braking too | 2.5% | 13.6% | 3.4% | 18.2% |
  | Air too (70 kg) | 1.4% | 7.7% | 1.9% | 10.0% |
  | Braking and air (the default, 70 kg) | 2.7% | 14.5% | 3.5% | 19.2% |
* Or a fixed incline (the phone's **Fixed incline** switch under Treadmill, then the **Incline**
  box, 0.0% to 15.0%, typed or stepped by 0.1%): the same at every level, and the options
  don't apply.
* The countdown says what to set the treadmill to for level 1 ("8.0km/h 2.7%"). While it runs,
  the test screen shows the level's incline where the distance was (the distance moves beside the
  time), and on a level's last shuttle the line under the bars says the next level's speed and
  incline ("NEXT 9.0km/h 3.4%"), to set at the three buzzes.
* The phone's **Shuttle beeps** switch under Treadmill turns the beep and buzz for each shuttle
  off, keeping each level's (when the incline changes) and the targets' bells.
* There are no turns to see, so Auto stop (turn detection) is off whatever it's set to: stop the
  test yourself when you can't keep up.
* The start screen says **Treadmill**, and the result says "on a treadmill" (`tm` in Results).
  Each result keeps the setting it ran with (options, fixed incline, weight): the phone's
  Results page has a filter chip for each, such as "20 m · Treadmill (braking, air)" or
  "20 m · Treadmill 2.0%", and Best compares a result only with its own.
* It leaves out the extra speed between turns that the turns cost you in the real test.
  Treadmills often stop at 12% or 15%: past that, set the most yours has.

### Alternating levels

A test that steps back to an easier level after each new one: levels 1, 2, 1, 3, 1, 4, 2, 5, 3,
6, 4... It works on any course and speeds, the UK police test, a table of your own and a treadmill
included, from watch app 0.0.27. Turn on **Alternating levels** in the phone app's Settings, or
**Alternating** in the watch's menu; how it alternates is set on the phone:

* **Levels back**: how far each step back goes, 1 to 20 levels (2 at first), never below level 1.
* **Step back length**: how much of the level it goes back to is run, 1 to 200% of its shuttles
  (100% at first), to the nearest whole shuttle, a half rounded up, and always at least one: half of
  7 is 4, half of 9 is 5. At 200% it's run twice over (over 100% needs watch app 0.0.32). The new
  levels are always run in full.

A step back starts with the 3 buzzes of any level, and the phone says "Back to level 3." The last
level has no step back after it. A new level is reached once the step back before it is done:
stopping as level 5 ends scores **5.9** (it has 9 shuttles), 3 shuttles into the step back after it
**5.9+3**, and at the end of the step back **6.0**. Your personal best counts them in that order, and
the distance and time count every shuttle run. (The watch shows them so from 0.0.36; before, 6.0 from
the end of level 5 on.)

On the phone's Test page the inner ring, the whole test's, shows the levels in the order you run
them, each step back a segment of its own, as long as it is. Your personal best is marked in the step back
you stopped in, and the bell for passing it goes there.

A test that alternates has its own results: they're compared, and have a personal best, only with
tests on the same course and speeds that alternate the same way, with a filter chip of their own
("20 m · Alternating").

### Interval training

Hard parts and recoveries by the clock, rather than a beep test: 4 × 4 minutes hard with 3 minutes of
recovery between them at first, and 10 minutes of warm-up before them, for training between tests. It sets no
speed or incline: run each part at whatever brings your heart rate to where it should be. Pick **Intervals**
as the **Mode**, in the phone app's Settings or the watch's menu (from watch app 0.0.37). How they go is set
on the phone. Tap a time there to pick it: turn the minutes and seconds wheels (the seconds go by 5,
round and round, and take the minutes with them), or type any time in the boxes over them.

* **Warm-up**: 1 to 30 minutes, or none. It's for getting up to about 70% of your maximum heart rate.
* **How many**: 1 to 20. There's no recovery after the last one planned: that's the end, and the time to press
  **Pause** and then **Finish**. Until you do, it goes on by itself to an extra one, its recovery first and
  then its hard part, and another (three hours at the longest).
* **Hard part** (30 seconds to 20 minutes) and **Recovery** (30 seconds to 10 minutes).
* **Spoken prompts**: the phone says each part as it starts, and in a hard part, once its first 2
  minutes are over (your heart rate takes that long to climb), **Go faster** when the last 10
  seconds were under 90% of your maximum heart rate and **Ease off** when they were over 95%, at
  most every half a minute. The Test page shows the same. After a pause your heart rate gets as long to
  climb again as the pause was, 2 minutes at the most. Recovery is for getting down to about 70%.
  They go by the maximum in Settings; without one there are no targets.

The beeps are a level's as each hard part starts and a shuttle's as each recovery does. There's nothing to
turn for, so Auto stop and Treadmill don't apply.

On the phone's Test page the outer ring is the interval, its hard part and its recovery each as long
as it takes, and the innermost one the session, a segment for the warm-up and each hard part and recovery. The
one between is the part being run. In the warm-up, and in the last one planned, the outer ring goes round once
with it; an extra one has its recovery first. An interval counts once its
hard part is run to the end. The result has how many were run ("5 intervals"), and its page the
average, highest and lowest heart rate of each hard part and recovery. It has no level, so it's never a personal best
and isn't on the progress chart by level, but it's there by heart rate; its filter chip is "Intervals".

### What the progress chart shows

The progress chart on the phone (on Results, and on its own page when you tap it) and the website's **Graph**
go up by what you pick above them, for every type of test:

* **Level**: the score. Interval training has none.
* **Levels**: how many levels you completed, each step back of alternating levels one too. For interval training,
  how many intervals.
* **Time**: how long it took, in minutes. For interval training, all of it, the warm-up and recoveries too.
* **♥ Average**: the average heart rate of all of it, the warm-up and recoveries of interval training too.
* **♥ Hard part**: the average over interval training's hard parts alone. A beep test is hard all the way, so
  it's that test's own average. A hard part stopped before its end is left out, unless it's all there is. It
  comes from the heart rate log, so a session is there once its log is.
* **♥ Max**: the highest heart rate.

Results with no heart rate are left out of those three. With your maximum heart rate in the phone's Settings, dotted
lines show where each heart rate zone begins, as on a result's own graph.

### Buttons and swipes

| | Short press | Long press or swipe right |
|---|---|---|
| Before a test | Menu (start, course, speeds, GPS, results) | Back to the clock |
| During a test | Menu (back to test, stop & save, cancel) | Back to the clock, **test keeps running** |

Swipe right works on the app's own screens (start, countdown, running, result), not
inside a menu. During the countdown it cancels the test, as the button does; a long press
there leaves it counting down at the clock (the widget shows the seconds to go).

While a test is running in the background, cues carry on and a **widget** on the clock
face shows the current `level.shuttle` and your heart rate. Tap the widget (or open the app
again) to get back to the full screen or to stop the test.

Bangle.js 2 has no speaker, so cues are vibrations.

The watch locks and the backlight goes off as usual during a test (the buzzes and
logging carry on), so sweaty taps can't press anything. When it's locked, the first
button press may only wake it: press again for the menu.

## Courses and timings

**Mode** in the menu picks one of four progressions, or the UK police test
([below](#the-uk-police-15-m-test)), in this order. Each progression has 21 levels, and after
level 2 every level adds 0.5 km/h:

| Mode | Levels 1, 2, 3... | Level 21 | |
|---|---|---|---|
| **8, 9** (default) | 8.0, 9.0, 9.5... km/h | 18.5 km/h | The standard beep test |
| **8, 8.5** | 8.0, 8.5, 9.0... km/h | 18.0 km/h | Léger & Lambert's original 1982 test |
| **8.5, 9** | 8.5, 9.0, 9.5... km/h | 18.5 km/h | From watch app 0.0.9 |
| **8.5, 9.5** | 8.5, 9.5, 10.0... km/h | 19.0 km/h | |

With the default speeds, both courses use the standard tables below. Each level lasts
about a minute, so the 15 m course has more shuttles per level:

| Level | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Shuttles | 7 | 8 | 8 | 8 | 9 | 9 | 10 | 10 | 10 | 11 | 11 | 12 | 12 | 13 | 13 | 13 | 14 |
| Seconds a shuttle | 6.826 | 6.429 | 6.075 | 5.752 | 5.47 | 5.213 | 4.976 | 4.757 | 4.561 | 4.377 | 4.21 | 4.049 | 3.907 | 3.777 | 3.648 | 3.534 | 3.42 |
| km/h | 7.9 | 8.4 | 8.9 | 9.4 | 9.9 | 10.4 | 10.9 | 11.4 | 11.8 | 12.3 | 12.8 | 13.3 | 13.8 | 14.3 | 14.8 | 15.3 | 15.8 |

The speed is 15 m over the shuttle's time (15 × 3.6 / seconds, in km/h, to one decimal).
All 17 levels take 813.2 s (13:33), 178 shuttles, 2670 m.

Where the numbers come from: the College of Policing's own recording of the test (its
practice MP3, `JRFT MSSR test_01.mp3`, linked from its job-related fitness standards page),
timed beep by beep: a level's time is the time between the double beeps around it, over its
shuttles. **5.4** (level 5, shuttle 4: 35 shuttles, 525 m, 215.71 s in, 3:36) is the College's
standard for officers. The College's printed table (levels 1 to 5 only: 6.9, 6.4, 6.1, 5.6,
5.5 s) rounds these, and its 5.6 s for level 4 is 5.75 s in the recording, which made level
4 look almost as fast as level 5. Watch apps 0.0.8 to 0.0.20, 0.0.22 and 0.0.23 used that printed
table for levels 1 to 5 and a third-party 15 m table for 6 to 13; 0.0.21 used the third-party
table throughout. The table is in one place on each side:
`POLICE_T` in `lib.js` and `POLICE_TABLE` in `android/src/tables.rs` (and
`tests/fixtures/tables.json`, which checks they agree).

The printed times are kept as a choice: **Police doc** in the watch's Mode (after **UK
police**), or the switch **Printed times for levels 1 to 5, not the recording's** under the
phone's Mode when the police test is chosen. It runs levels 1 to 5 on 6.9, 6.4, 6.1, 5.6 and
5.5 s and the rest on the recording's times, with the same shuttles (`p` 5, `POLICE_DOC`; 5.4
comes at 215.1 s, 3:35). Results on it are kept apart from the recording's, as "UK police
(printed)". A watch app before 0.0.24 doesn't know it: the phone keeps the choice and says so.

**Other courses and custom speeds** are set in the phone app's Settings: any course from
5 to 50 m, and speeds that start at a given km/h and go up by the same amount every level
(8.5 km/h then 0.25 more a level, say). The watch's **Course** and **Mode** then offer them
too, after the standard ones (as `18m` and `8.5 +0.25`). On those, as on any course other
than 20 m and 15 m with the default speeds, each level has the fewest shuttles that take
over a minute. With custom speeds the phone's Levels table can be changed level by level
too (a level's speed and its shuttles, a level added or the last taken off, 1 to 21 levels):
that makes a table of your own, and every later level starts that much later. A table goes
up to 25 km/h, so with custom speeds that pass it the levels past it are dimmed and a change
keeps only the levels before them.

**Custom tables** are made in the phone app too, from its Levels with Mode on Custom: each
level's own speed and number of shuttles, from 1 to 21 levels (1 to 99 shuttles a level, 3 to
25 km/h), on any course. The watch runs the table as it is, level by level, and the test ends
after its last level. **Mode** offers the last table the phone set as **Table**, after the
others; the start, countdown and result screens say "Custom table" (the running screen shows
each level's km/h), and Results lists such a
result as `table` (where it would give the course), as short as a police one. Tables are made
on the phone only (from watch app 0.0.10).

A result is `level.shuttle` within its own course and speeds, so compare results run with
the same ones (a police result only with other police results, a table's only with results on
the same table and course). The result screen shows which speeds a test used.

Cue times are worked out from the test start time, so they do not drift, even when you
switch apps. If the watch goes flat or restarts during a test, the test is saved as it
stood when the watch stopped logging, the next time it's on.

## Heart rate log and export

While the test runs, the watch writes one line a second to a `beeptest.<time>.csv` file
with elapsed time, heart rate, HRM confidence, level, shuttle and distance (plus GPS
speed and position when that's on). It keeps
logging while you're on the clock face.

The [phone app](#phone-app-android) copies it to your phone by itself. Without it, to get
it off the watch, connect in the App Loader you installed from,
find **Beep Test** under *My Apps* and click its **download (interface) icon**. Each test
can be downloaded as:

* **TCX** (Garmin Training Center XML): a standard activity format with time, distance
  and heart rate, split into one lap per level. Upload it to Strava (*Upload activity → File*),
  Garmin Connect (*Import data*), Runalyze, Intervals.icu, Golden Cheetah, or open it in
  most phone fitness apps. Without GPS speed it shows as an indoor run.
* **CSV** for spreadsheets.

A score corrected on the phone (below) is listed there as corrected, with the recorded one,
and a TCX's summary says it. Both end at the moment you pressed the button to stop. A test that is still running on
the watch shows as *In progress*: you can download it so far, but not delete it.

There is an option to drop low-confidence HR readings. The wrist HRM struggles with the
arm movement of hard running; for better data pair a chest strap with the
[BTHRM](https://banglejs.com/apps/?id=bthrm) app, which this app picks up automatically.

Make sure the watch's clock is set (the App Loader sets it when you connect) so the
exported activity has the right date.

## Phone app (Android)

The Beep Test phone app keeps every result and heart rate log on your phone, and stays in
sync with the watch:

* Results and their heart rate logs come off the watch by themselves. The phone keeps them
  all (the watch only keeps its last 30).
* A result deleted on either side is deleted on both.
* It runs a test too, on its **Test** page, in step with the watch or on its own (below).
* The test's course, speeds and GPS speed are set in its **Settings**, and kept the same on the
  watch.
* It carries Beep Test for the watch, and can put it there or bring it up to date (the
  **Watch** page), so the App Loader isn't needed for that.
* Each result has a heart rate chart with the levels marked and, with your maximum heart rate in
  Settings, a dotted line where each heart rate zone begins, a table with a row per level,
  and **Share TCX** and **Share CSV** (to Strava, Garmin Connect, a mail, ...), with the same
  option to leave out low-confidence readings as the download page.
* A result's score can be corrected (below).
* Results can sync with a Beep server of your own, and through it between phones (below).

<p>
<img src="https://raw.githubusercontent.com/cbishopvelti/beep/main/android/screenshots/results.png" width="240" alt="Results on the phone: a progress chart and a card per result">
<img src="https://raw.githubusercontent.com/cbishopvelti/beep/main/android/screenshots/result.png" width="240" alt="A result on the phone: the heart rate chart with the levels, and a row per level">
<img src="https://raw.githubusercontent.com/cbishopvelti/beep/main/android/screenshots/test-running.png" width="240" alt="The Test page during a test: the three rings, and under them the level and shuttle, the heart rate and speed">
</p>

It needs Android 8 or later. It syncs with Beep Test 0.0.5 or later on the watch, which it can
install itself (below). It is new: it hasn't
yet been tried on a real phone, so expect rough edges, and please report them as issues on
GitHub.

### Getting it

The app isn't in an app store. Download `beep-android.apk` from the
[android-latest](https://github.com/cbishopvelti/beep/releases/tag/android-latest) release on
the phone (it's rebuilt from main whenever the app changes) and open it. Android asks you to
allow installing apps from your browser or file manager the first time. A newer APK installs
over an older one and keeps your results.

To try a pull request before it's merged, open its **Android app** check on GitHub, then
**Summary**, and download `beep-android-apk` under *Artifacts* (you need to be signed in to
GitHub). It's a zip with `beep-android.apk` in it.

### Connecting to the watch

**Through Gadgetbridge** (the usual way, if the watch is already paired with
[Gadgetbridge](https://gadgetbridge.org/)):

1. In Gadgetbridge, open the Bangle.js's settings (the gear on its card) and turn on
   **Allow Intents**. Beep Test's messages go through Gadgetbridge as intents, both ways.
2. Open the Beep Test app once. Android doesn't pass messages to an app that has never been
   opened; after that the watch can reach it even when it's closed.

**Directly, without Gadgetbridge**: in the app's **Settings**, turn on **Connect to the watch
directly, without Gadgetbridge**, allow "Nearby devices" (location on Android 11 and earlier,
which also need the phone's Location switched on to find the watch), and pick the watch from
the list. The watch takes one phone connection at a time, so disconnect it in Gadgetbridge
first. While the switch is on the app shows a quiet notification, which keeps the watch
connected when the app is closed, and after the phone restarts. On Android 10 and 11, open the
app once after the phone restarts (or Bluetooth is turned off and on): until then it can't look
for the watch, and the app's Status page says "Turn on Location to find it" while the phone's
Location is off.

The watch takes one connection at a time from a computer too. To connect the App Loader or
the Web IDE to it (to install a new version, or download exports), turn the switch off first,
or the phone's Bluetooth, and on again afterwards: while it's on, the phone takes the watch
back as soon as it's free.

### Putting Beep Test on the watch

Connect to the watch first (above: through Gadgetbridge, **Allow Intents** must be on, since
the watch says how the update went that way). Then on the app's **Watch** page, the **Watch
app** row says which Beep Test the watch has and which the app has, with a button:
**Install Beep Test** and the version the app carries (say **Install Beep Test 0.0.14**) when
the watch has never said (an older Beep Test, or none),
**Update the watch app** when the app has a newer one, or **Send it again**. Keep the app open
while it goes (a minute or two): the watch shows "Updating Beep Test", then starts again with
your results and settings as they were, and the app says "Installed" and syncs. A lost line is
sent again by itself, and **Stop the update** stops it. It won't update while a test is running
on the watch, and it says so if the watch hasn't the room, or if the watch didn't answer at all
(check Gadgetbridge is connected to the watch, with Allow Intents on). The App Loader still works as before, and sees the new version.

### Running a test from the phone

Open **Test** from the menu. The big ring is **Start**; under it are the test it will run
(**Settings**, at the top right, or **Change** sets it) and how it stands with the watch. Tap Start, put the phone
down where you can see it, and run. There are three rings: two thin ones and, inside them, a wide one. The outer one is the level, with a segment for each of its
shuttles. The middle one is the shuttle you're running: it fills over one shuttle and drains over
the next, turn about, reaching full or empty at each beep; the first shuttle of every level fills it. The innermost one is the whole test, a segment for
each level: the levels you've run are filled, and the one you're running fills as you run its shuttles. It
shows 10 levels (or as many as **Test ring levels** in Settings says), and when you get past them it
adds a segment for each new level and shares the circle out again, up to all the test's levels (21, the police
test's 13). Each segment has its number in it: the shuttle's on the outer ring, the level's on the
innermost. While you run, with a watch that hears your heart and your maximum heart rate set in Settings,
the rings are in the colour of your heart rate as you ran each part: the two thin ones in a continuous range
through the zones' colours, the wide one in one colour a zone. And
the wide ring is as high as your heart rate was, on a scale of zones 1 to 5: empty at half your maximum or less
(under zone 1 isn't shown), all of it at your maximum, so it draws your heart rate through the test round the
circle. Four thin dotted lines across it are where zones 2, 3, 4 and 5 begin (60, 70, 80 and 90% of your
maximum): the ring changes colour as its top crosses one. Once you go past your maximum, the scale grows to
the highest you've reached: the zones' lines move down and a fifth line marks your maximum. The rings have nothing else written in them while you run, but for the UK police roles'
standards (a shuttle's number is left out where a name or its tick is; a level's is written over the ticks), with **Police role levels on the rings** on in Settings
(it goes on when you choose the UK police test, and you can turn it on with any other speeds): on the innermost ring each standard has a tick where the test reaches it (5.4 for every officer,
5.7 for dog handlers and the mounted branch, 6.3 for the support units, 7.6 for firearms officers,
up to 10.5 for dynamic intervention), with its name inside the circle, written along the line from
the centre out to its tick (the first of the roles that share a standard, where there isn't room
for them all, and only the tick where Start, the countdown or the score leaves no room for a
whole name); and on the outer ring the standards of the level you're
running sit at the end of their shuttle, each a tick across the ring and its name written round
it, cut short where the next one starts. The box under them has the level, the
shuttle and the seconds to the next beep, then your heart rate, the level's
speed (and your GPS speed, if the watch records it), the test's average, lowest and highest heart
rate so far (each in its zone's colour), the distance and the time. Under the box is a graph of
your heart rate through the test so far, with the levels marked, its line in the zones' colours.

The buttons are in the corners round the rings. In the countdown there's **Cancel**; while the test runs
there's only **Pause**, which stops the beeps (and the watch's buzzes) and shows, one in each corner:

* **Resume at 5.4**: goes on from where you paused, the next beep as far off as it was then.
* **Rejoin at 6.2**: goes on from where the test would be by now if you had never paused it (the
  number counts on while you wait).
* **Finish**: ends the test and keeps it, with the score you had when you paused.
* **Delete**, in red: throws the test away. Hold it for a second; a tap does nothing.

While it's paused the rings stay as they were, and go on in a faded colour to where the test would be
by now, where Rejoin takes you. The outer two soon go round again, over what you've run, which is a
shade stronger as far as that has got; once it's in another level, the outer ring shows how much of that
level is gone. Your heart rate goes on too: the faded part of the rings is in its colour (and the whole
test's as high), and the graph's line goes on faded. **Rejoin** makes that part of the test, here and in
the result; **Resume** leaves it out. (In the result it takes watch app 0.0.35.)

If you've scrolled the rings off the screen, **Pause** is at the foot of it. A test left paused for an
hour ends by itself, and is kept. A watch app from before 0.0.33 can't pause, so its test goes on
buzzing: the phone says so, and only Rejoin and Finish go on from there. When a test is over the page
shows your result, with **See the result**, **New test** and **Settings**; leave the page, and it's a new test when
you come back.

**In step with the watch** means the phone and the watch run the same test: Start on the phone
opens Beep Test on the watch and starts its countdown with the phone's, a test started on the
watch shows on the phone, and pausing it, or ending it on either, does so on both (a paused one can
be resumed from the watch's menu too). The watch keeps
the result and its heart rate log as usual, and they come over with the next sync. If the test
ends on the watch while the phone isn't listening (the app in the background, or the watch out
of range), the phone shows it as ended on the watch, and its score once the result has come
over (or that it was cancelled, if none does). This needs
Beep Test 0.0.7 or later on the watch (the page offers the update otherwise) and the watch
connected (through Gadgetbridge or directly).

**Without the watch** (it's off, out of range, or its Beep Test is older), the phone runs the
test by itself and says so. If the watch doesn't join within 3 s of Start, the phone carries on
alone and tells the watch to cancel, so a start that reaches it late doesn't leave a second test
running there. Its result is saved on the phone only, with no heart rate, and
marked "Run on the phone" on Results.

**Beeps.** With **Beep on the phone** on (Settings), the phone beeps as the watch buzzes: a
tick each second of the countdown (3 s at first; **Countdown** in Technical settings sets it, 1 to 60 s, for
the watch too, from watch app 0.0.29: an older one counts down 10 s at most with the phone), a beep at the end of each shuttle, two at a new level, and a
long one at the end. It beeps only while the app is on the screen, so the screen stays on while
a test counts down or runs. Switch the app away or lock the phone and it goes quiet (the watch,
if it's in step, carries on); come back and it's where the test has got to, beeping from the
next beep on. Pressing Back leaves the test running: Results says so, with the way back to it.

**Correcting a score.** If the watch's score isn't the level you really reached (you stopped
it late, say, or a shuttle was missed), tap **Edit** by the score on the result's page: **Level**
and **Shuttle** with big **-** and **+**, only as far as that test goes (21.16 on the standard
test, 13.12 on the police test, a table's last level's last shuttle; a level's last shuttle is
the next level's 0, so Shuttle goes from 6.9 up to 7.0), with what the score gives
("7.3: 1080 m") and the recorded score under it. **Done** keeps it; **Cancel**, Back or a tap
outside drop it. The recorded score is kept for good: the page says "Edited. Recorded: 8.1",
with **Back to the recorded score**. The edited score is the one everywhere a score, level or
distance is shown or compared: the result's summary, its card on Results ("Edited · recorded
8.1"), Best, the progress chart and the summary in a shared TCX. The heart rate log, and the
chart and levels drawn from it, are as recorded. It goes to the watch at the next sync (from
watch app 0.0.11; an older watch shows the recorded score until it's updated), where Results,
the result screen and "Last:" show it with a `*` (`7.3*`), and the result screen the recorded
score under it. A test run on the phone alone is corrected on the phone only. Scores are
corrected on the phone only; the watch shows them.

**Settings**, under **Beep test**:

* **Mode**: the four on the watch, in order of speed (8, 9; 8, 8.5; 8.5, 9; 8.5, 9.5 km/h
  for the first two levels), **UK police (15 m)** ([the police test](#the-uk-police-15-m-test)), or **Custom**: the
  starting speed (4 to 14 km/h) and how much faster each level gets (0 to 2 km/h). Under them,
  what these give in a line ("21 levels, 8.5 to 18.5 km/h, 22 min"), and **Levels**, which
  opens every level in a pop-up: its speed, shuttles, seconds a shuttle, the time and
  metres by its end, and how long it lasts. On **Custom** the levels can be changed: tap one
  for its speed and shuttles, with big **-** and **+** and the time it lasts and ends at
  following as you go, then **Done** (or **Cancel**); **Add a level** and **Remove the last
  level** are under the rows. Every level after a changed one follows: give level 2 four more
  shuttles (32 s) and every later level ends 32 s later. Settings then says "Your own table"
  in place of the steppers, with **Start again from a starting speed** (it asks first) to
  go back to a start and an increase. The police test fixes Distance at 15 m (shown, not a choice, with why);
  a switch under it picks the College's printed times for levels 1 to 5 over the recording's
  ([above](#the-uk-police-15-m-test)); its line says the 5.4 standard too, and its Levels marks it, with a word on where levels 6
  and up come from. Other modes free Distance again. The Test page has the same Levels button
  beside the test it's about to run.
  Last is **Intervals**: hard parts and recoveries in place of a beep test
  ([Interval training](#interval-training)), with the heart rates that gives. Only what it uses shows while it's
  on. It needs Beep Test 0.0.37 on a watch, and says so on an older one, which leaves it to the phone
  alone (with no heart rate).
* **Distance**: 20 m, 15 m, or **Other**, any length from 5 to 50 m with **-** and **+**.
* **Record GPS speed on the watch**, and **Beep on the phone**.
* **Auto stop**: the watch stops a test after so many beeps in a row you're late to turn for
  (**Off**, or 1 to 5 late, with **-** and **+**; 2 at first): [Auto stop](#auto-stop-turn-detection).
  **Warn only** warns for each late beep without stopping the test, and **Count late beeps in the
  whole test** counts them whether in a row or not (both need Beep Test 0.0.17 on a watch).
  With a watch it needs Beep Test 0.0.15 there, and says so on an older one; a test on the
  phone alone uses the phone's own sensors.
* **Alternating levels**: a step back to an easier level after each new one
  ([Alternating levels](#alternating-levels)). Under it while it's on, the order that gives,
  **Levels back** (typed or with **-** and **+**) and **Step back length** (typed, or a slider by
  5%). It needs Beep Test 0.0.27 on a watch, and says so on an older one, which leaves such tests to
  the phone alone.
* **Treadmill**: run the test on a treadmill ([Treadmill](#treadmill)). Under it while it's on:
  **Fixed incline** (off: each level's own; on: an **Incline** box, 0.0% to 15.0%, typed or
  stepped by 0.1%), and with each level's own
  **Count braking too (stopping takes work as well)** with, while it's on, a **Braking effort**
  slider for how much of it counts (5 to 100% by 5%; 100% at first; the watch needs Beep Test
  0.0.20 for a share) and **Count air resistance** (both on at first) with **Body weight** (typed or stepped, 30 to 200 kg); and **Shuttle beeps** (on at
  first): off, no beep on the phone or buzz on the watch for each shuttle, only each level's
  and the targets' bells (the watch needs Beep Test 0.0.20 for its buzz). The Test page shows the
  level's incline under its speed, and on a level's last shuttle the next level's speed and
  incline; the countdown says level 1's. With "Its speed" said at each new level, the incline is
  said after it ("Incline 3.4 percent"), level 1's as the test starts. Auto stop is hidden while it's on (there are no turns),
  and results run on one say so. With a watch it needs Beep Test 0.0.16 there.
* **Test ring levels**: how many levels the Test page's innermost ring shows, 1 to 21,
  typed or with **-** and **+** (10 at first). Or **Test ring to my best**, a switch above it:
  the highest level you've reached so far on the distance and speeds you're running (on any
  test if you've none on those, and 10 if you've no results yet), shown beside it ("(level
  7)"). Either way the ring grows when you go past it.
* **Police role levels on the rings** (off at first; choosing the UK police test turns it on,
  and you can turn it on or off with any speeds): whether the Test page's rings name the level
  each police role needs, where it's reached. These are the College of Policing's recommended
  job-related fitness standards on its 15 m test, as best they could be gathered (some are still
  to be checked against its page: `android/src/police.rs` says which). With other speeds they're
  at the same level and shuttle of that test (5.4 is level 5, shuttle 4, of whatever you run),
  as a guide: it isn't the same effort as the police test's 5.4.
* **Rounder test buttons** (on at first, in Technical settings): whether the buttons round the Test
  page's rings have every corner as round as the outer one, or only that one.

Mode, Distance, GPS speed, Treadmill and Auto stop are the watch's settings too (Beep on the phone, Levels on
the test ring and Police role levels on the rings are the phone's alone): a change goes to the watch straight away, and the section
says "not on the watch yet" until the watch has it. A change made on the watch shows on the
phone. A watch app too old for another distance, custom speeds, the police test (one before
0.0.8), 8.5, 9 (one before 0.0.9) or a table of your own (one before 0.0.10) says so, with the button to update it; until then such a
test is the phone's alone. The other way round, a phone app from before the police test sees a
watch set to it as on the standard speeds (15 m), and one from before 8.5, 9 a watch set to that
as on the standard speeds too; neither can follow or list such a test until it's updated. The **Watch** page shows the watch's settings in a line.

### What syncs and when

The app syncs when you open it, when you press **Sync watch**, and whenever the watch has
something new for it: a test starting or ending, a result deleted, the course or GPS speed
changed on the watch, or the phone connecting. So with the phone connected, a test's result
shows on the phone a few seconds after it ends, and its heart rate log follows (the card says
"Heart rate log still on the watch" until it has arrived). While a test is running on the
watch nothing is copied, so the cues are never delayed: the sync carries on when the test
ends.

A result deleted on the phone (it asks first; there's no undo) is deleted on the watch
straight away if it's connected, or else at the next sync, which is as soon as the watch is
back in touch (even with the app closed). A result deleted on the watch (its **Results**
menu, or the App Loader's download page) is deleted on the phone the next time they sync. A result the watch drops to make room
for newer ones stays on the phone.

### Syncing with a server

The results can also sync with a Beep server of your own ([server/](server/README.md): an
account, a Results page on the web, and the phone app's versions built and installed over
adb). Start it, open its **Phones** page and press **Link a phone**, then on the phone open
**Servers**, tap **Scan QR code** (or **Add a server** with its address, then type the code
it shows and **Sign in**). Add as many servers as you like: **Use** switches between them,
and each keeps its sign-in, so switching back needs no new code. Results, their heart rate
logs, edited scores, notes and deletes go both ways between the server in use and every phone
signed in to the account: when the app opens, on a pull to
sync, after a result comes in or changes, and on **Sync now**. Signing out leaves the
results on the phone.

## More

- Source, issues and development builds: [github.com/cbishopvelti/beep](https://github.com/cbishopvelti/beep)
- Developing and testing: [docs/DEVELOPMENT.md](https://github.com/cbishopvelti/beep/blob/main/docs/DEVELOPMENT.md)
