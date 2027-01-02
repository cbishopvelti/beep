//! What the UI and the engine call on the phone. The process's one store and
//! sync engine live here: every input goes through [`dispatch`], which runs
//! it through [`crate::sync::Engine::handle`] under one lock and sends the
//! lines it returns ([`send_line`]). On Android the rest is JNI calls into
//! the platform (`android.rs`, and `android/ble.rs` for the direct link); on
//! the desktop it logs, so the same UI runs there.
//!
//! **Where inputs come from.**
//!
//! - The UI: [`crate::sync::Input::Opened`] on its first frame,
//!   [`crate::sync::Input::Tick`] about once a second while it's open, and
//!   Sync watch, Delete and the watch's settings from the pages. On Android
//!   `android/ui_loop.rs` also dispatches `Opened` each time the app comes
//!   back to the front (`resumed` after `suspended`).
//! - The watch, through Gadgetbridge: `WatchReceiver` (Java) hands the
//!   broadcast to `Java_com_cbishopvelti_beep_WatchReceiver_nativeWatch` in
//!   `android.rs`, which opens the store if the process has just started
//!   ([`open`], with the context's files directory), reads the extras named
//!   in [`crate::link::EXTRAS`] into a map and calls [`from_watch`]. No UI
//!   is needed: the engine's answer goes out from there.
//! - The watch, over the direct link: `android/ble.rs` splits what the
//!   watch prints into lines ([`crate::watch_ble::Reader`]) and calls
//!   [`from_console`] for each; once the link is set up (Ctrl-C, then the
//!   clock) it dispatches [`crate::sync::Input::LinkConnected`].
//!
//! **Updating the watch app** ([`crate::watch_app`]): [`update_watch_app`]
//! starts it (the Watch page's button), and the updater lives beside the
//! engine, under the same lock (taken after the engine's), so its lines and
//! the engine's go out one input at a time. [`dispatch`] gives it the ticks
//! and the watch's `updated` answers; while an update is on its way the
//! engine's lines aren't sent (the inputs that only ask for a sync, Opened,
//! Sync watch, the direct link connecting and the watch's settings, aren't run
//! at all), so nothing lands between two of the update's lines, and when it
//! ends (installed, a little later, once the watch has reloaded) it syncs.
//!
//! **The phone's test** ([`crate::run`], inside the engine): the UI
//! dispatches [`crate::sync::Input::Test`] for Start, Stop and the Test
//! page, and a `Frame` on every frame while [`test_active`]. Each dispatch
//! gives the engine the monotonic clock ([`mono_s`]) beside the wall clock,
//! plays the cues it returns ([`beep`], the beeps when the test settings'
//! "Beep on the phone" is on, the police roles' bell when "Role levels on
//! the rings" and "Bell at each role's level" are: `run::Cue::plays`), then
//! says, in one line, the roles whose standard was just reached with "Say
//! each role reached" (`run::Reached::words`) and what Settings' "Say at
//! each new level" has of each level begun ([`say`],
//! `run::NewLevel::words`), and keeps the screen on while a test counts
//! down or runs ([`keep_screen_on`]), getting the voice ready as it starts
//! when any of those is on ([`ready_voice`], `TestSettings::speaks`: it goes with the
//! tones once the test is over). The cues and what's said come from the
//! frames: the UI's while it draws, and on Android the test clock's
//! ([`start_test_clock`]) once those stop, with the screen off or the app
//! in the background, so the test beeps on (`TestService`, started with
//! the screen kept on, keeps the process and the CPU going meanwhile). A
//! line still waiting for its cues to end, or being said, is dropped as
//! the test ends (`Beeper.screen` off). The test's lines (`beeptest-live`, `-start`,
//! `-stop`) are held back during an update like the sync's: the test goes
//! on, by the phone's clock.
//!
//! **How the UI hears of it.** [`generation`] goes up whenever an input
//! changed what the pages show ([`crate::sync::Output::changed`]), or the
//! direct link's status changed ([`changed`]): the UI compares it each
//! frame and reloads from the store when it moved. Every dispatch also asks
//! the UI to draw again ([`set_repaint`] gives this module the egui
//! context), so the sync's progress ([`progress`]) shows as it goes, from
//! whichever thread the input came on.

use crate::link::{self, WatchEvent};
use crate::run::{self, Clock, Snapshot};
use crate::store::{Store, TestSettings, WatchState};
use crate::sync::{Engine, Input, Output, Progress};
use crate::watch_app::{self, Update, Updater};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[cfg(target_os = "android")]
pub mod android;

static STORE: Mutex<Option<Arc<Store>>> = Mutex::new(None);
static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
/// The update of the watch app; taken only with [`ENGINE`] held first (or
/// on its own to read).
static UPDATE: Mutex<Option<Updater>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static REPAINT: Mutex<Option<egui::Context>> = Mutex::new(None);
/// Whether [`keep_screen_on`] was last told on.
static SCREEN_ON: AtomicBool = AtomicBool::new(false);
/// What [`motion_sensors`] was last told.
static MOTION_ON: AtomicBool = AtomicBool::new(false);
/// When the last test frame was dispatched, from the UI or the test clock
/// ([`mono_s`], as `f64` bits).
static LAST_FRAME: AtomicU64 = AtomicU64::new(0);

/// The process's one store, opened on `files_dir` the first time (the
/// activity and the broadcast receivers run in the same process and share
/// it; a later call with another directory gets the first). Also tells
/// [`crate::watch_ble`] where its setting is.
pub fn open(files_dir: &Path) -> std::io::Result<Arc<Store>> {
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(store) = guard.as_ref() {
        return Ok(store.clone());
    }
    let store = Arc::new(Store::open(files_dir)?);
    crate::watch_ble::init(files_dir);
    *guard = Some(store.clone());
    Ok(store)
}

/// The store, once [`open`] has opened it.
pub fn store() -> Option<Arc<Store>> {
    STORE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Runs `input` through the sync engine and sends the watch the lines it
/// returns, in order. One input at a time, from any thread: the lines are
/// sent with the lock held, so two inputs' lines can't interleave. Then the
/// UI hears of it (see the module's docs). Before [`open`], the input is
/// logged and dropped.
pub fn dispatch(input: Input) {
    let Some(store) = store() else {
        return log::error!("input before the store opened: {input:?}");
    };
    // The app opened or asked to sync: the server too, if signed in to one.
    let server = matches!(input, Input::Opened | Input::SyncNow);
    if matches!(input, Input::Test(run::Input::Frame)) {
        LAST_FRAME.store(mono_s().to_bits(), Ordering::Relaxed);
    }
    let (changed, cues, said, reached, coach, active, motion) = {
        let mut engine = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let engine = engine.get_or_insert_with(Engine::new);
        let mut update = UPDATE.lock().unwrap_or_else(|e| e.into_inner());
        let now = now_ms();
        let clock = Clock {
            mono: mono_s(),
            wall_ms: now,
        };
        // The update's turn first: its answer, or the waits.
        let mut sync = false;
        if let Some(u) = update.as_mut() {
            let was = u.status().clone();
            let out = match &input {
                Input::Tick => u.tick(now),
                Input::Watch(WatchEvent::Updated(a)) => u.answer(a, now),
                _ => watch_app::Output::default(),
            };
            for text in &out.texts {
                send_line(text);
            }
            sync = out.sync;
            if *u.status() != was {
                GENERATION.fetch_add(1, Ordering::Relaxed);
            }
        }
        let updating = update.as_ref().is_some_and(Updater::in_flight);
        let only_asks = matches!(
            input,
            Input::Opened | Input::SyncNow | Input::LinkConnected | Input::SetWatch { .. }
        );
        let mut changed = false;
        let mut cues = Vec::new();
        let mut said = Vec::new();
        let mut reached = Vec::new();
        let mut coach = Vec::new();
        if !(updating && only_asks) {
            let output = engine.handle_at(&store, input, clock);
            changed = send(&output, updating);
            cues = output.cues;
            said = output.say;
            reached = output.reached;
            coach = output.coach;
        }
        // The update is over: sync (any round started meanwhile had its
        // lines held back), unless it installed and the watch's own state
        // after its reload has started a round already.
        let installed = update
            .as_ref()
            .is_some_and(|u| matches!(u.status(), Update::Installed { .. }));
        if sync && !updating && !(installed && engine.progress().active()) {
            changed |= send(&engine.handle_at(&store, Input::SyncNow, clock), false);
        }
        (
            changed,
            cues,
            said,
            reached,
            coach,
            engine.test_active(),
            engine.wants_motion(),
        )
    };
    if changed {
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    // Results that changed go to the server too, after a test rather than
    // during it.
    if (server || changed) && !active {
        crate::server::sync_soon(&store);
    }
    if !(cues.is_empty() && said.is_empty() && reached.is_empty() && coach.is_empty()) {
        let settings = store.test_settings();
        for cue in run::sounds(&cues, &settings) {
            beep(cue);
        }
        // After the beeps: the voice waits for them to finish.
        let words = run::words(&reached, &said, &settings);
        let prompts = run::prompts(&coach, &settings);
        let text: Vec<String> = [words, prompts].into_iter().flatten().collect();
        if !text.is_empty() {
            say(&text.join(" "));
        }
    }
    if SCREEN_ON.swap(active, Ordering::Relaxed) != active {
        if active && store.test_settings().speaks() {
            ready_voice();
        }
        keep_screen_on(active);
        #[cfg(target_os = "android")]
        if active {
            start_test_clock();
        }
    }
    if MOTION_ON.swap(motion, Ordering::Relaxed) != motion {
        motion_sensors(motion);
    }
    repaint();
}

/// The app is being closed (swiped away in Recents; on Android
/// `MainActivity` finishing, or `TestService` hearing its task was
/// removed): a test counting down or running ends as Stop & save ends it,
/// and so does the watch's in step with it ([`crate::run::Input::Closed`]),
/// so the watch doesn't run on alone. Then waits (at most
/// [`CLOSING_WAIT`]) for the direct link to have written the line, since
/// the process ends next. Nothing with no test.
pub fn closing() {
    if !test_active() {
        return;
    }
    dispatch(Input::Test(crate::run::Input::Closed));
    flush_link(CLOSING_WAIT);
}

/// How long [`closing`] waits for the direct link to write the stop.
pub const CLOSING_WAIT: std::time::Duration = std::time::Duration::from_millis(1500);

/// The phone's test now, for the Test page ([`crate::run::Run::snapshot`]):
/// `watch` and `settings` as the page last loaded them from the store.
pub fn test_snapshot(watch: &WatchState, settings: &TestSettings) -> Snapshot {
    let now = mono_s();
    match ENGINE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        Some(engine) => engine.test_snapshot(now, watch, settings),
        None => Engine::new().test_snapshot(now, watch, settings),
    }
}

/// A test is counting down or running: the UI dispatches a
/// `Input::Test(run::Input::Frame)` every frame, and draws every frame.
pub fn test_active() -> bool {
    ENGINE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(Engine::test_active)
}

/// How long the test clock sleeps between looks.
#[cfg(target_os = "android")]
const CLOCK_EVERY: std::time::Duration = std::time::Duration::from_millis(10);

/// The UI's frames count as stopped after this long without one, s (it
/// draws one every 16 ms or so while a test runs on screen).
#[cfg(target_os = "android")]
const FRAMES_GONE_S: f64 = 0.05;

/// The test clock is running.
#[cfg(target_os = "android")]
static CLOCK_RUNNING: AtomicBool = AtomicBool::new(false);

/// Starts the test clock, unless it's running: a thread that, while a
/// test counts down or runs, gives it the frames (and the motion sensors'
/// readings) the UI stops giving when the screen goes off or the app goes
/// to the background, so its cues still play and its levels are still
/// said. While the UI draws, it leaves the frames to it.
#[cfg(target_os = "android")]
fn start_test_clock() {
    if CLOCK_RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("test clock".into())
        .spawn(test_clock);
    if let Err(e) = spawned {
        CLOCK_RUNNING.store(false, Ordering::Release);
        log::error!("can't start the test clock: {e}");
    }
}

#[cfg(target_os = "android")]
fn test_clock() {
    loop {
        std::thread::sleep(CLOCK_EVERY);
        if !test_active() {
            CLOCK_RUNNING.store(false, Ordering::Release);
            // A test that started meanwhile found this one still running
            // and left the frames to it.
            if test_active() && !CLOCK_RUNNING.swap(true, Ordering::AcqRel) {
                continue;
            }
            return;
        }
        let last = f64::from_bits(LAST_FRAME.load(Ordering::Relaxed));
        // The last frame, the UI's or this one's.
        if mono_s() - last >= FRAMES_GONE_S {
            let readings = take_motion();
            if !readings.is_empty() {
                dispatch(Input::Test(run::Input::Motion(readings)));
            }
            dispatch(Input::Test(run::Input::Frame));
        }
    }
}

/// Sends the engine's lines, unless an update is on its way (then they're
/// logged and dropped: the round starts again when it ends). Whether the
/// pages changed.
fn send(output: &Output, updating: bool) -> bool {
    for line in &output.lines {
        if updating {
            log::info!(
                "watch app update on its way: not sending {}",
                line.trim_end()
            );
        } else {
            send_line(line);
        }
    }
    output.changed
}

/// Starts sending the watch the Beep Test this app carries
/// ([`crate::watch_app`]): the Watch page's button. Nothing while one is on
/// its way, or if the app carries none.
pub fn update_watch_app() {
    let Some(payload) = watch_app::carried() else {
        return log::error!("no watch app to send");
    };
    // What the watch last said it has, for the page once it's over.
    let had = store().and_then(|s| s.watch_state().version);
    {
        let _engine = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let mut update = UPDATE.lock().unwrap_or_else(|e| e.into_inner());
        let u = update.get_or_insert_with(|| Updater::new(payload.clone()));
        for text in &u.start(now_ms(), had.as_deref()).texts {
            send_line(text);
        }
    }
    changed();
}

/// Stops the update of the watch app on its way (the page's Stop): nothing
/// more of it is sent, and the sync goes again.
pub fn stop_watch_app_update() {
    let Some(store) = store() else {
        return;
    };
    {
        let mut engine = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let engine = engine.get_or_insert_with(Engine::new);
        let mut update = UPDATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(u) = update.as_mut()
            && u.stop().sync
        {
            send(&engine.handle(&store, Input::SyncNow, now_ms()), false);
        }
    }
    changed();
}

/// How the update of the watch app is going.
pub fn watch_app_update() -> Update {
    UPDATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|u| u.status().clone())
        .unwrap_or_default()
}

/// A watch event's extras (Gadgetbridge's broadcast, or a line over the
/// direct link): checked ([`crate::link::parse_event`]) and dispatched, or
/// logged and dropped if refused.
pub fn from_watch(extras: &BTreeMap<String, String>) {
    match link::parse_event(extras) {
        Ok(event) => {
            // The settings a `state` says, beside the lines sent
            // (`send_line`): what a setting that won't stay put went by.
            if let WatchEvent::State(s) = &event {
                log::info!(
                    "watch state: m {} p {:?} gps {} miss {:?} tm {:?} mt {:?} mw {:?} cd {:?} n {:?} sn {:?}",
                    s.m,
                    s.p,
                    s.gps,
                    s.miss,
                    s.tm,
                    s.mt,
                    s.mw,
                    s.cd,
                    s.n,
                    s.sn
                );
            }
            dispatch(Input::Watch(event))
        }
        Err(why) => log::warn!("watch event refused: {why}"),
    }
}

/// A line the watch printed over the direct link: an event for this app
/// goes to [`from_watch`]; anything else (the prompt, Android Integration's
/// own messages) is ignored.
pub fn from_console(line: &str) {
    if let Some(extras) = link::extras_from_line(line) {
        from_watch(&extras);
    }
}

/// What the sync is doing now.
pub fn progress() -> Progress {
    ENGINE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|e| e.progress().clone())
        .unwrap_or_default()
}

/// Goes up whenever what the pages show changed: a newer one than the UI
/// last loaded means reload.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Something the pages show changed outside the engine (the direct link's
/// status, a watch found by the scan): bumps [`generation`] and redraws.
pub fn changed() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    repaint();
}

/// Gives this module the UI's egui context, so inputs from other threads
/// can have it draw again. The UI calls it on its first frame.
pub fn set_repaint(ctx: &egui::Context) {
    *REPAINT.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx.clone());
}

fn repaint() {
    if let Some(ctx) = REPAINT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        ctx.request_repaint();
    }
}

/// The phone's clock, Unix ms: the time [`dispatch`] gives the engine.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The monotonic clock, seconds since the process first asked: the time
/// the phone's test keeps ([`crate::run::Clock::mono`]), which a change of
/// the wall clock doesn't move. On Android it counts the time the phone
/// was asleep too (`CLOCK_BOOTTIME`, `elapsedRealtime`'s clock): a test run
/// alone with the phone locked is where it should be when it wakes.
/// (`Instant` is `CLOCK_MONOTONIC`, which stops while the phone sleeps.)
pub fn mono_s() -> f64 {
    static START: OnceLock<f64> = OnceLock::new();
    let now = boot_s();
    (now - *START.get_or_init(|| now)) * fast()
}

/// The desktop's `BEEP_FAST`: its clock runs that many times as fast (for
/// screenshots of a test well under way). 1 on the phone.
fn fast() -> f64 {
    #[cfg(not(target_os = "android"))]
    {
        static FAST: OnceLock<f64> = OnceLock::new();
        *FAST.get_or_init(|| {
            std::env::var("BEEP_FAST")
                .ok()
                .and_then(|s| s.parse().ok())
                .filter(|&f: &f64| f > 0.0)
                .unwrap_or(1.0)
        })
    }
    #[cfg(target_os = "android")]
    {
        1.0
    }
}

/// `CLOCK_BOOTTIME`, seconds: monotonic, and counting suspend (a Linux
/// desktop has it too, so the tests run this).
#[cfg(any(target_os = "android", target_os = "linux"))]
fn boot_s() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid timespec to write to; CLOCK_BOOTTIME is
    // always there (Linux 2.6.39 and later, so every Android 5 and up).
    unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut ts) };
    ts.tv_sec as f64 + ts.tv_nsec as f64 / 1e9
}

/// Elsewhere, the monotonic clock, seconds since the first call.
#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn boot_s() -> f64 {
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}

/// Whether this device can connect to the watch itself
/// ([`crate::watch_ble`]): the phone can, the desktop has no Bluetooth link.
pub const HAS_BLUETOOTH: bool = cfg!(target_os = "android");

#[cfg(target_os = "android")]
pub use android::{
    allow_notice, beep, density, device_name, flush_link, font_scale, install_apk, keep_screen_on,
    keep_watch, keyboard_wanted, leave, light_bars, motion_sensors, nav_bar_px, notice_shown,
    ready_voice, restart_keyboard, say, scan_qr, send_line, share_file, status_bar_px, system_dark,
    take_motion,
};

/// Whether [`scan_qr`] does anything here: the phone has Google's code
/// scanner, the desktop has no camera to scan with.
pub const CAN_SCAN: bool = cfg!(target_os = "android");

/// Opens the camera to scan a server's QR code (Android only): what it
/// reads goes to [`crate::server::set_pending_link`].
#[cfg(not(target_os = "android"))]
pub fn scan_qr() {}

#[cfg(target_os = "android")]
pub use android::ble::{
    allowed as bluetooth_allowed, location_off, request_permission as request_bluetooth,
    scan as scan_watches,
};

/// Sends the watch a line (Android: through Gadgetbridge, or the direct
/// link when it's on and up). The desktop has no watch: it logs the line.
#[cfg(not(target_os = "android"))]
pub fn send_line(line: &str) {
    if line.len() > 200 {
        log::info!(
            "watch: {} lines, {} bytes",
            line.lines().count(),
            line.len()
        );
    } else {
        log::info!("watch: {}", line.trim_end());
    }
    #[cfg(debug_assertions)]
    {
        let mut sent = SENT.lock().unwrap_or_else(|e| e.into_inner());
        if sent.len() >= 100 {
            sent.remove(0);
        }
        sent.push(line.to_string());
    }
}

/// What [`send_line`] sent the watch since the last call, the last 100 (the
/// desktop's debug builds only, for the tests).
#[cfg(not(target_os = "android"))]
pub fn take_sent() -> Vec<String> {
    #[cfg(debug_assertions)]
    return std::mem::take(&mut *SENT.lock().unwrap_or_else(|e| e.into_inner()));
    #[cfg(not(debug_assertions))]
    Vec::new()
}

#[cfg(all(not(target_os = "android"), debug_assertions))]
static SENT: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Plays a cue of the phone's test (Android: `Beeper`, through the media
/// volume). The desktop logs it, and its debug builds keep it for
/// [`take_beeps`].
#[cfg(not(target_os = "android"))]
pub fn beep(cue: crate::run::Cue) {
    log::info!("beep: {cue:?}");
    #[cfg(debug_assertions)]
    {
        let mut beeps = BEEPS.lock().unwrap_or_else(|e| e.into_inner());
        if beeps.len() >= 100 {
            beeps.remove(0);
        }
        beeps.push(cue);
    }
}

/// What [`beep`] played since the last call, the last 100 (the desktop's
/// debug builds only, for the tests).
#[cfg(not(target_os = "android"))]
pub fn take_beeps() -> Vec<crate::run::Cue> {
    #[cfg(debug_assertions)]
    return std::mem::take(&mut *BEEPS.lock().unwrap_or_else(|e| e.into_inner()));
    #[cfg(not(debug_assertions))]
    Vec::new()
}

#[cfg(all(not(target_os = "android"), debug_assertions))]
static BEEPS: Mutex<Vec<crate::run::Cue>> = Mutex::new(Vec::new());

/// Says `text` aloud, after the cue just played (Android: `Beeper.say`,
/// text to speech on the media volume, once the beeps are over). The
/// desktop logs it, and its debug builds keep it for [`take_said`].
#[cfg(not(target_os = "android"))]
pub fn say(text: &str) {
    log::info!("say: {text}");
    #[cfg(debug_assertions)]
    {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if said.len() >= 100 {
            said.remove(0);
        }
        said.push(text.to_string());
    }
}

/// What [`say`] said since the last call, the last 100 (the desktop's
/// debug builds only, for the tests).
#[cfg(not(target_os = "android"))]
pub fn take_said() -> Vec<String> {
    #[cfg(debug_assertions)]
    return std::mem::take(&mut *SAID.lock().unwrap_or_else(|e| e.into_inner()));
    #[cfg(not(debug_assertions))]
    Vec::new()
}

#[cfg(all(not(target_os = "android"), debug_assertions))]
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Gets the voice ready ahead of the start, so level 1 isn't said late
/// (Android: `Beeper.voice`, the text to speech engine, which can take a
/// second or two to start). [`dispatch`] calls it as a test starts
/// counting down, when any part of Say at each new level is on; it's let
/// go with the tones, after the test ([`keep_screen_on`] off). The desktop
/// logs it; [`voice_ready`] says whether it's ready now.
#[cfg(not(target_os = "android"))]
pub fn ready_voice() {
    log::info!("voice ready");
    VOICE.store(true, Ordering::Relaxed);
}

#[cfg(not(target_os = "android"))]
static VOICE: AtomicBool = AtomicBool::new(false);

/// Whether [`ready_voice`] was called since [`keep_screen_on`] was last
/// told off (the desktop only, for the tests).
#[cfg(not(target_os = "android"))]
pub fn voice_ready() -> bool {
    VOICE.load(Ordering::Relaxed)
}

/// Keeps the screen on, or lets it go off again (Android: the window's
/// `FLAG_KEEP_SCREEN_ON`, through `Beeper.screen`, which then lets the
/// tones and the voice go). [`dispatch`] calls it when a test starts
/// counting down and when it's over. The desktop logs it;
/// [`screen_kept_on`] says the last.
/// Waits, at most `max`, for the lines sent to have gone (Android: the
/// direct link's writes; Gadgetbridge's broadcast has gone once sent). The
/// desktop has nothing to wait for.
#[cfg(not(target_os = "android"))]
pub fn flush_link(_max: std::time::Duration) {}

#[cfg(not(target_os = "android"))]
pub fn keep_screen_on(on: bool) {
    log::info!("screen kept on: {on}");
    KEPT_ON.store(on, Ordering::Relaxed);
    if !on {
        VOICE.store(false, Ordering::Relaxed);
    }
}

#[cfg(not(target_os = "android"))]
static KEPT_ON: AtomicBool = AtomicBool::new(false);

/// Starts the phone's motion sensors (the rotation vector and the
/// accelerometer), or stops them: a test the phone runs alone with Auto
/// stop on ([`crate::turns`]). [`dispatch`] calls it as that starts and
/// ends. The desktop has none: it can pretend a runner carries it
/// (`BEEP_PHONE_RUNNER`, [`take_motion`]).
#[cfg(not(target_os = "android"))]
pub fn motion_sensors(on: bool) {
    log::info!("motion sensors: {on}");
    *DESK_MOTION.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The desktop's pretend runner: when its readings got to, mono s.
#[cfg(not(target_os = "android"))]
static DESK_MOTION: Mutex<Option<f64>> = Mutex::new(None);

/// The sensors' readings since the last call (the UI's frame passes them
/// on: `crate::run::Input::Motion`), oldest first, timed on [`mono_s`]'s
/// clock. The desktop, with `BEEP_PHONE_RUNNER` set, pretends a runner has
/// the phone ([`crate::turns::pretend`]: `late` for one who's late from
/// the 6th beep on, `still` for the phone left on the floor, anything else
/// one who turns in time).
#[cfg(not(target_os = "android"))]
pub fn take_motion() -> Vec<crate::turns::Motion> {
    let Ok(how) = std::env::var("BEEP_PHONE_RUNNER") else {
        return Vec::new();
    };
    if !MOTION_ON.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let snap = test_snapshot(&WatchState::default(), &TestSettings::default());
    let now = mono_s();
    let mut last = DESK_MOTION.lock().unwrap_or_else(|e| e.into_inner());
    let from = last.unwrap_or(now - 0.1).max(now - 5.0);
    *last = Some(now);
    let mut out = Vec::new();
    let mut at = from + 0.02;
    while at <= now {
        // (the snapshot's `t` is now's)
        let t = snap.t - (now - at);
        out.extend(crate::turns::pretend(&how, snap.m, snap.p, t, at));
        at += 0.02;
    }
    out
}

/// What [`keep_screen_on`] was last told (the desktop only, for the tests).
#[cfg(not(target_os = "android"))]
pub fn screen_kept_on() -> bool {
    KEPT_ON.load(Ordering::Relaxed)
}

/// Offers the file at `path` (in the store's `exports/`) to other apps
/// with the share sheet (Android, through the `FileProvider`). On the
/// desktop the file stays where it is, which is logged.
#[cfg(not(target_os = "android"))]
pub fn share_file(path: &Path, mime: &str) -> Result<(), String> {
    log::info!("share: {} ({mime}) is left in exports/", path.display());
    Ok(())
}

/// Hands the APK at `path` (in the store's `updates/`) to Android's
/// installer, which asks before installing it over this app. The desktop
/// has nothing to install it on: it's logged and left there.
#[cfg(not(target_os = "android"))]
pub fn install_apk(path: &Path) -> Result<(), String> {
    log::info!("install: {} is left in updates/", path.display());
    Ok(())
}

/// Follows the direct-link setting (Android: keeps the link and
/// `WatchService` going, or stops them). The desktop says it has no
/// Bluetooth.
#[cfg(not(target_os = "android"))]
pub fn keep_watch() {
    use crate::watch_ble::{self, Status};
    watch_ble::set_status(if watch_ble::direct() {
        Status::Unsupported
    } else {
        Status::Off
    });
    changed();
}

/// Looks for watches to connect to, or stops looking (Android only): each
/// one found goes to [`crate::watch_ble::found`], then [`changed`].
#[cfg(not(target_os = "android"))]
pub fn scan_watches(_on: bool) {}

/// Whether the app may use Bluetooth (Android's "Nearby devices"); the
/// desktop has nothing to ask. `BEEP_BLUETOOTH=off` pretends it wasn't
/// allowed, for the Settings page.
#[cfg(not(target_os = "android"))]
pub fn bluetooth_allowed() -> bool {
    std::env::var("BEEP_BLUETOOTH").as_deref() != Ok("off")
}

/// Whether the phone's Location is off where scanning for watches needs it
/// on (Android 11 and earlier). `BEEP_LOCATION=off` pretends so on the
/// desktop.
#[cfg(not(target_os = "android"))]
pub fn location_off() -> bool {
    std::env::var("BEEP_LOCATION").as_deref() == Ok("off")
}

/// Asks for "Nearby devices" (Android only).
#[cfg(not(target_os = "android"))]
pub fn request_bluetooth() {}

/// Whether Android shows the "Beep test running" notification while a
/// test runs (`TestService`'s): Technical settings says so. The desktop
/// has none to show: shown, unless `BEEP_NOTICE=off` pretends otherwise.
#[cfg(not(target_os = "android"))]
pub fn notice_shown() -> bool {
    std::env::var("BEEP_NOTICE").as_deref() != Ok("off")
}

/// Technical settings' button for that notification: Android asks to
/// allow notifications, or opens the app's notification settings. The
/// desktop counts it ([`notice_asked`]).
#[cfg(not(target_os = "android"))]
pub fn allow_notice() {
    log::info!("notification settings");
    NOTICE_ASKED.fetch_add(1, Ordering::Relaxed);
}

#[cfg(not(target_os = "android"))]
static NOTICE_ASKED: AtomicU64 = AtomicU64::new(0);

/// How many times [`allow_notice`] was called (the desktop only, for the
/// tests).
#[cfg(not(target_os = "android"))]
pub fn notice_asked() -> u64 {
    NOTICE_ASKED.load(Ordering::Relaxed)
}

/// The name a server's Phones page shows for this device: the phone's
/// model on Android.
#[cfg(not(target_os = "android"))]
pub fn device_name() -> String {
    "Beep Test on the desktop".into()
}

/// Whether the system is in dark mode, where the app can ask: on the
/// desktop egui follows the system itself.
#[cfg(not(target_os = "android"))]
pub fn system_dark() -> Option<bool> {
    None
}

/// Back with nowhere to go back to: Android moves the app to the
/// background. The desktop stays as it is, and counts it ([`left`]).
#[cfg(not(target_os = "android"))]
pub fn leave() {
    LEFT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(not(target_os = "android"))]
static LEFT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many times [`leave`] was called (the desktop only, for the tests).
#[cfg(not(target_os = "android"))]
pub fn left() -> usize {
    LEFT.load(std::sync::atomic::Ordering::Relaxed)
}

/// The status and navigation bars' icons, dark on a light theme (Android
/// only).
#[cfg(not(target_os = "android"))]
pub fn light_bars(_light: bool) {}

/// Starts the phone's keyboard afresh on another field (Android only; see
/// [`crate::ime`]).
#[cfg(not(target_os = "android"))]
pub fn restart_keyboard(_generation: i32, _field: crate::ime::Field, _active: bool) {}

/// Whether a text field wants the keyboard. On the phone the keyboard
/// reports itself (see [`crate::ime::keyboard_px`]); on the desktop,
/// `BEEP_KEYBOARD=<px>` pretends one that tall comes up, to try layouts.
#[cfg(not(target_os = "android"))]
pub fn keyboard_wanted(wanted: bool) {
    if let Some(px) = std::env::var("BEEP_KEYBOARD")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        crate::ime::set_keyboard_px(if wanted { px } else { 0.0 });
    }
}

/// How much of the top of the window the status bar covers, pixels (the
/// safe area; Android only).
#[cfg(not(target_os = "android"))]
pub fn status_bar_px() -> f32 {
    0.0
}

/// How much of the bottom the navigation bar covers, pixels (Android only).
#[cfg(not(target_os = "android"))]
pub fn nav_bar_px() -> f32 {
    0.0
}

/// The screen's pixels per point, where the platform says (Android's
/// display density); egui's own guess on the desktop.
#[cfg(not(target_os = "android"))]
pub fn density() -> Option<f32> {
    None
}

/// The phone's font size setting, as a factor (Android's
/// `Configuration.fontScale`); `BEEP_FONT_SCALE` on the desktop, else
/// none.
#[cfg(not(target_os = "android"))]
pub fn font_scale() -> Option<f32> {
    std::env::var("BEEP_FONT_SCALE").ok()?.parse().ok()
}
