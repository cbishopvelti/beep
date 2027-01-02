//! The egui UI, laid out for a phone as blink's: Android-sized text and
//! touch targets, cards, and a menu that slides out from the header (and
//! that a finger pulls shut). The pages:
//!
//! - **Results** (`ui/results.rs`): a card a result, newest
//!   first, the progress chart above, the running-test banner, the sync
//!   button and what the sync is doing (and pull down to sync).
//! - **A result** (`ui/result.rs`, from tapping a card): the summary, the
//!   heart rate chart with the levels marked, a row per level, Share TCX
//!   and Share CSV, Delete; Edit by the score, to correct it
//!   (`ui/result_edit.rs`), and with a score edited, Back to the recorded
//!   score.
//! - **Test** (`ui/test.rs`, the page the app opens on): a beep test on
//!   the phone, in step with the watch when it can be: the rings that
//!   count down the shuttle and fill with the level's shuttles and the
//!   test's levels, the heart rate and the speed.
//! - **Watch** (`ui/watch.rs`): how the watch is connected, when it was last
//!   heard from and synced, its app's version, Sync watch (or pull down to
//!   sync), and its settings in a line, with a link to Settings.
//! - **Settings** (`ui/settings.rs`): the test's settings ("Beep test",
//!   `ui/test_settings.rs`: distance, speeds, GPS speed, Beep on the phone,
//!   Test ring levels, Police role levels on the rings), the heart rate
//!   ("Heart rate", `ui/heart.rs`), the theme, the direct link with its
//!   picker, the app's version.
//!
//! What the pages draw from, without reaching into the engine:
//!
//! - the store ([`crate::store::Store`]): `results()` (each with its
//!   `LogState`), `bests()`, `watch_state()` (the running test, the watch's
//!   version and settings), `log(f)` with [`crate::beeplog::level_rows`] and
//!   [`crate::beeplog::hr_series`], `export(f, kind, min_confidence)` for
//!   [`crate::platform::share_file`], and `theme()` / `set_theme()`;
//! - the sync's progress ([`crate::platform::progress`]:
//!   [`crate::sync::Progress::words`] and `active()`);
//! - the phone's test ([`crate::platform::test_snapshot`] with the store's
//!   `test_settings_pending()`, and [`crate::platform::test_active`]);
//! - [`crate::health::last_seen`] with the store's directory, for when the
//!   watch was last heard from and last synced;
//! - [`crate::watch_ble::settings`], `status()` and `found_watches()` for
//!   the direct link;
//! - and for what the user does, [`crate::platform::dispatch`] with
//!   [`crate::sync::Input`] `SyncNow`, `Delete(f)`, `Edit`, `SetTest`,
//!   `SetRing`, `SetRoles` and `Test`
//!   (Start, Stop, New, and the Test page showing or not: `Page(true)` when
//!   it opens and `Page(false)` when it goes, which drives the watch's
//!   `live` events).
//!
//! Each frame the app compares [`crate::platform::generation`] with the one
//! it last loaded and reloads what it shows from the store when it moved
//! ([`View`]); inputs from other threads also ask for a repaint, through the
//! context given to [`crate::platform::set_repaint`]. On its first frame it
//! dispatches `Input::Opened`, and it dispatches `Input::Tick` about once a
//! second while open (`request_repaint_after`).
//!
//! **The back key** (Android's, which reaches egui as `Key::BrowserBack`;
//! Escape on the desktop) undoes the last step ([`App::back`]): the menu or
//! a pop-up closes first, then a result goes back to Results, then
//! Results, Watch or Settings goes back to Test, the page the app opens
//! on. On Test Android's back moves the app to the background
//! ([`crate::platform::leave`]): winit reports every key as handled, so
//! Android wouldn't do it itself.
//!
//! **Gestures**, as blink's. The menu (the header's button) slides out over
//! a scrim; a tap on the scrim or on the button shuts it, and so does a drag
//! to the left anywhere, which pulls it with the finger: let go past a
//! third of its width, or with a flick, and it slides the rest of the way
//! shut, else it springs back open (`DrawerMotion`). Taps on its rows
//! still open their pages, and a vertical drag leaves it where it is. On
//! Results and Watch, a pull down from the top of the page dispatches
//! `Input::SyncNow` as their Sync watch buttons do (`ui/pull.rs`), but not
//! while the menu or a pop-up is open or the watch app is being updated.
//!
//! [`App::show`] is a frame without eframe, so the tests drive the pages
//! headlessly (`tests/ui_*.rs`, with `egui_kittest`).

use crate::beeplog;
use crate::platform;
use crate::store::{Pending, Store, TestResult, TestSettings, WatchState};
use crate::sync::Input;
use egui::emath::GuiRounding as _;
use egui::{Color32, CornerRadius, FontId, Frame, Margin, RichText, Stroke, TextStyle, Vec2};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub mod chart;
mod chip;
pub mod demo;
mod dialog;
mod heart;
mod levels;
pub mod progress;
mod pull;
mod result;
mod result_edit;
mod results;
mod ring_buttons;
mod ring_text;
mod roles;
mod say;
mod server;
mod settings;
mod status;
mod status_page;
mod technical;
mod test;
mod test_settings;
mod time_picker;
mod toggle;
mod watch;

/// How long a state of the Test page shows before its buttons take a tap
/// (so a double tap does one thing), s of egui's time.
pub const TEST_SETTLE_S: f64 = test::SETTLE_S;

/// The pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    Results,
    /// A result, by its log's file name.
    Result(String),
    /// Results' progress chart on a page of its own.
    Progress,
    /// The phone's beep test.
    Test,
    /// How the watch and this app are doing (it was the Watch page).
    Status,
    Settings,
    /// Technical settings, in the menu after Settings.
    Technical,
}

impl Page {
    /// The pages the menu offers, in order, Test first: the page the app
    /// opens on (a result opens from Results); Status under Settings,
    /// above Technical settings (Chris, 2026-12-17).
    pub const MENU: [Page; 5] = [
        Page::Test,
        Page::Results,
        Page::Settings,
        Page::Status,
        Page::Technical,
    ];

    /// What the header and the menu call it.
    pub fn title(&self) -> &'static str {
        match self {
            Page::Results => "Results",
            Page::Result(_) => "Result",
            Page::Progress => "Progress",
            Page::Test => "Test",
            Page::Status => "Status",
            Page::Settings => "Settings",
            Page::Technical => "Technical settings",
        }
    }

    /// The menu's icon for it.
    fn icon(&self) -> &'static str {
        match self {
            Page::Results | Page::Result(_) | Page::Progress => "🏆",
            Page::Test => "⏱",
            Page::Status => "🚦",
            Page::Settings => "🏃",
            Page::Technical => "🔧",
        }
    }
}

/// What the back key does next ([`App::back_step`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    /// Shuts the menu.
    Menu,
    /// Closes the pop-up showing (Delete's confirm, the score editor,
    /// Cancel's on the Test page, the watch picker, the levels).
    Dialog,
    /// Goes back from a result to Results.
    ToResults,
    /// Goes back to Test, the page the app opens on.
    ToTest,
}

/// The pop-ups a page can have open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Dialog {
    /// "Delete this result?", for the result whose log is this.
    Delete(String),
    /// Editing the score of the result whose log is `f`
    /// (`ui/result_edit.rs`): the score as the steppers have it so far.
    EditScore {
        f: String,
        score: crate::tables::Score,
    },
    /// Settings' watch picker, looking since then (and whether the scan was
    /// started).
    Picker { since: Instant, scanning: bool },
    /// Every level of the test `p` on `m` m (`ui/levels.rs`), from
    /// Settings' or the Test page's Levels button: `editable` from
    /// Settings' with Speeds on Custom, the level whose row is `open` to
    /// show its targets, the level `editing` in the level editor on top,
    /// while one is, and the target being added or changed in the target
    /// editor (`target`), while one is.
    Levels {
        m: u32,
        p: crate::tables::Prog,
        editable: bool,
        open: Option<u32>,
        editing: Option<levels::Editing>,
        target: Option<levels::TargetEdit>,
    },
    /// "Start again from a starting speed?", for Settings' table of the
    /// user's own (`ui/test_settings.rs`).
    StartAgain(crate::tables::Table),
    /// Picking one of Settings' interval training times
    /// (`ui/time_picker.rs`), as it stands.
    Time(time_picker::TimeEdit),
    /// "Update your maximum heart rate?": a test saw a rate past the one in
    /// Settings (`ui/heart.rs`).
    Heart(crate::heart::Suggest),
    /// "Delete <server>?", for the saved server with this id
    /// (`ui/server.rs`).
    DeleteServer(u64),
    /// "Sign in to <address>?", for a link that opened the app: the
    /// server's address and the code (`ui/server.rs`).
    SignInLink(String, String),
}

/// What the pages show from the store, read again when
/// [`platform::generation`] moves.
#[derive(Debug, Default)]
pub(crate) struct View {
    /// Newest first.
    pub results: Vec<TestResult>,
    /// The best result on each course and speed progression: (course in
    /// m, `p`) to its log's name.
    pub bests: BTreeMap<crate::store::Kind, String>,
    /// How far the best result of each day got, by type ([`day_bests`]).
    pub days: DayBests,
    pub watch: WatchState,
    /// The test settings, and which aren't on the watch yet.
    pub settings: TestSettings,
    pub pending: Pending,
    /// The open result's log, read whole, while it's complete.
    pub log: Option<(String, beeplog::Log)>,
    /// The runner's age and heart rates (Settings' "Heart rate").
    pub heart: crate::heart::Heart,
    /// A rate a test saw past those, to ask about.
    pub suggest: Option<crate::heart::Suggest>,
}

/// How far the best result of each day got, by the type of test
/// (`Entry::kind`, as [`View::bests`]).
pub(crate) type DayBests =
    BTreeMap<crate::store::Kind, BTreeMap<crate::health::Day, crate::tables::Point>>;

/// The best of each day in `results`, on the phone's calendar: the
/// furthest distance, as the best of them all is (`Store::bests`).
pub(crate) fn day_bests(results: &[TestResult]) -> DayBests {
    let mut best: BTreeMap<_, BTreeMap<_, &crate::store::Entry>> = BTreeMap::new();
    // (Interval training has no score, so no best.)
    let scored = |e: &&crate::store::Entry| e.p.intervals().is_none();
    for e in results.iter().map(|r| &r.entry).filter(scored) {
        let Some(day) = crate::health::local_day(e.t.div_euclid(1000)) else {
            continue;
        };
        let of = best.entry(e.kind()).or_default().entry(day).or_insert(e);
        if e.d > of.d {
            *of = e;
        }
    }
    best.into_iter()
        .map(|(kind, days)| {
            let days = days.into_iter().map(|(day, e)| (day, e.point()));
            (kind, days.collect())
        })
        .collect()
}

impl View {
    fn load(store: &Store, page: &Page) -> View {
        let log = match page {
            Page::Result(f) => store.log(f).map(|l| (f.clone(), l)),
            _ => None,
        };
        let (settings, pending) = store.test_settings_pending();
        let results = store.results();
        let suggest = crate::heart::refresh(store, &results);
        View {
            days: day_bests(&results),
            results,
            bests: store.bests(),
            watch: store.watch_state(),
            settings,
            pending,
            log,
            heart: crate::heart::load(store),
            suggest,
        }
    }

    pub fn result(&self, f: &str) -> Option<&TestResult> {
        self.results.iter().find(|r| r.entry.f == f)
    }

    /// Whether `r` is the best on its course and speed progression.
    pub fn is_best(&self, r: &TestResult) -> bool {
        self.bests.get(&r.entry.kind()) == Some(&r.entry.f)
    }
}

/// The accent: buttons, the selected page, switches, the 20 m line (on
/// the standard speeds).
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x4f, 0x7c, 0xff);
/// Green, amber and red: a dot's colours, as blink's Status page.
pub(crate) const GREEN: Color32 = Color32::from_rgb(0x2e, 0xb8, 0x5c);
pub(crate) const AMBER: Color32 = Color32::from_rgb(0xf0, 0xa8, 0x20);
pub(crate) const RED: Color32 = Color32::from_rgb(0xe0, 0x4a, 0x4a);
const MARGIN: f32 = 16.0;
/// The bold face's family name (`fonts/Ubuntu-Medium.ttf`, beside egui's
/// own Ubuntu Light; UFL).
pub(crate) const BOLD: &str = "bold";

/// How often the engine hears the clock while the app is open.
const TICK: Duration = Duration::from_secs(1);

/// The app: the page open and what it shows.
pub struct App {
    pub(crate) store: Arc<Store>,
    pub(crate) page: Page,
    pub(crate) view: View,
    pub(crate) dialog: Option<Dialog>,
    /// The result page's own state (the confidence option, what a share
    /// said).
    pub(crate) result: result::State,
    /// Results' own state (the test type it shows, the progress chart's
    /// range and the dot picked on it).
    pub(crate) results: results::State,
    /// The open result was opened from the progress chart, so back goes
    /// there.
    from_progress: bool,
    /// The Test page's own state (when its state last changed).
    pub(crate) test: test::State,
    /// Settings' "Beep test" section's (stepper taps not sent yet).
    pub(crate) test_settings: test_settings::State,
    /// Settings' "Heart rate" section's (stepper taps not saved yet).
    pub(crate) heart: heart::State,
    /// The servers' forms (on the Status page).
    pub(crate) server: server::Form,
    /// What the engine was last told about the Test page showing.
    test_page: bool,
    pub(crate) themer: settings::Themer,
    /// An error to show at the top of the page (a setting that didn't
    /// save), until the page changes.
    pub(crate) error: Option<String>,
    menu_open: bool,
    /// Where the menu is as it slides, and the finger dragging it shut.
    menu_motion: DrawerMotion,
    /// Where the header's menu button was drawn, so the one over the open
    /// menu sits exactly on it.
    menu_button: Option<egui::Rect>,
    /// Pull down from the top of Results or Watch to sync.
    pull: pull::State,
    styled: bool,
    opened: bool,
    /// The generation [`View`] was loaded at.
    generation: Option<u64>,
    last_tick: Option<Instant>,
    /// When the phone's font size was last looked at.
    text_checked: Option<Instant>,
    /// Scroll the page back to the top (after opening a page other than
    /// Results, which keeps its place: back from a result is where it was).
    to_top: bool,
    /// How far down the page the screen reached on the last frame (points
    /// from the page's top): the page is kept at least that long, so a
    /// part that gets shorter (Fixed incline swapping Treadmill's options
    /// for its box) doesn't pull what's above it down under the finger.
    /// It lets go as the page is scrolled up; 0 for a page just opened.
    floor: f32,
    /// The keyboard's height on the last frame (points), to scroll the
    /// field typed in into sight when it comes up.
    keyboard: f32,
    /// The field the keyboard types into and where it is, kept over a frame
    /// the field isn't drawn in sight (as the keyboard comes up over it).
    typing: Option<(egui::Id, egui::output::IMEOutput)>,
}

impl App {
    pub fn new(store: Arc<Store>) -> App {
        let themer = settings::Themer::new(&store);
        App {
            store,
            page: Page::Test,
            view: View::default(),
            dialog: None,
            result: result::State::default(),
            results: results::State::default(),
            from_progress: false,
            test: test::State::default(),
            test_settings: test_settings::State::default(),
            heart: heart::State::default(),
            server: server::Form::default(),
            test_page: false,
            themer,
            error: None,
            menu_open: false,
            menu_motion: DrawerMotion::default(),
            menu_button: None,
            pull: pull::State::default(),
            styled: false,
            opened: false,
            generation: None,
            last_tick: None,
            text_checked: None,
            to_top: false,
            floor: 0.0,
            keyboard: 0.0,
            typing: None,
        }
    }

    /// Gives Settings' heart rate box `name` focus, as a tap would
    /// ("Age", "Resting heart rate, bpm" or "Max heart rate, bpm"; the
    /// desktop's screenshots).
    pub fn focus_heart_box(&mut self, name: &'static str) {
        self.heart.focus = Some(name);
    }

    /// The page open.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// The test types Results shows (a course, speed progression and
    /// treadmill setting each), in the order they were picked; none for
    /// all of them.
    pub fn results_filter(&self) -> &[crate::store::Kind] {
        &self.results.filter
    }

    /// The dates the progress chart's page covers, and the results whose
    /// dot was tapped there.
    pub fn progress_state(&self) -> (progress::Range, &[String]) {
        (self.results.range, &self.results.picked)
    }

    /// What the progress chart goes up by.
    pub fn progress_metric(&self) -> chart::Metric {
        self.results.metric
    }

    /// Has the progress chart go up by `metric` (the desktop's
    /// screenshots).
    pub fn set_progress_metric(&mut self, metric: chart::Metric) {
        self.results.metric = metric;
    }

    /// Shows test types `filter` on Results, none for all of them (the
    /// desktop's screenshots).
    pub fn set_results_filter(&mut self, filter: Vec<crate::store::Kind>) {
        self.results.filter = filter;
    }

    /// Opens the progress chart's page over `range` with the newest result
    /// picked, or none (the desktop's screenshots).
    pub fn show_progress(&mut self, range: progress::Range, pick_newest: bool) {
        self.open(Page::Progress);
        self.results.range = range;
        self.results.picked = if pick_newest {
            let results = self.store.results();
            results.iter().take(1).map(|r| r.entry.f.clone()).collect()
        } else {
            Vec::new()
        };
    }

    /// Opens `page` (and what it shows read again).
    pub fn open(&mut self, page: Page) {
        if page != self.page {
            if matches!(self.page, Page::Settings | Page::Technical) {
                // The steppers' last taps go now, not after the page.
                self.test_settings.flush();
                self.heart.flush(&mut self.error, &self.store);
            }
            // A server half added or edited is dropped as its page (Status,
            // where the servers are) is left.
            if self.page == Page::Status {
                self.server.leave();
            }
            // A note being typed is saved as its page is left.
            if let Page::Result(f) = &self.page {
                let saved = self.view.result(f).map(|r| r.note.as_str());
                self.result.save_note(f, saved);
            }
            if matches!(page, Page::Result(_)) {
                self.from_progress = self.page == Page::Progress;
            }
            self.to_top = page != Page::Results;
            self.floor = 0.0;
            self.page = page;
            self.result = result::State::default();
            self.error = None;
        }
        self.menu_open = false;
        self.generation = None;
    }

    /// Slides the menu out, as its button does.
    pub fn open_menu(&mut self) {
        self.menu_open = true;
    }

    /// Opens the Status page's servers with the saved server `id` in its edit
    /// form, or the add form when `None` (the desktop's screenshots; its
    /// Edit and Add a server do the same).
    pub fn edit_server(&mut self, id: Option<u64>) {
        self.open(Page::Status);
        server::edit_form(self, id);
    }

    /// Opens the pop-up that picks how long interval training's hard part is
    /// (the desktop's screenshots), its box tapped with `typing`.
    pub fn pick_hard_part(&mut self, typing: bool) {
        if let Some(iv) = self.view.settings.p.intervals() {
            let mut edit = time_picker::TimeEdit::new(time_picker::Part::Work, iv);
            edit.typing = typing;
            self.dialog = Some(Dialog::Time(edit));
        }
    }

    /// Asks "Delete <server>?" for the saved server `id` (the desktop's
    /// screenshots; its Delete does the same).
    pub fn ask_delete_server(&mut self, id: u64) {
        self.open(Page::Status);
        self.dialog = Some(Dialog::DeleteServer(id));
    }

    /// Asks "Sync with <address>?", as a link that opened the app does (the
    /// desktop's screenshots).
    pub fn ask_sign_in_link(&mut self, address: &str, code: &str) {
        self.open(Page::Status);
        self.dialog = Some(Dialog::SignInLink(address.into(), code.into()));
    }

    /// Asks "Delete this result?" for the open result (the desktop's
    /// screenshots use it; the page's Delete button does the same).
    pub fn ask_delete(&mut self) {
        if let Page::Result(f) = &self.page {
            self.dialog = Some(Dialog::Delete(f.clone()));
        }
    }

    /// Opens the score editor on the open result, at its score moved
    /// `levels` levels and then `shuttles` shuttles (the desktop's
    /// screenshots use it; Edit by the score does the same with 0 and 0).
    pub fn edit_score(&mut self, levels: i32, shuttles: i32) {
        let Page::Result(f) = &self.page else {
            return;
        };
        let Some(r) = self.view.result(f) else {
            return;
        };
        let mut s = r.score();
        for _ in 0..levels.unsigned_abs() {
            s = result_edit::step_level(r, s, levels.signum());
        }
        for _ in 0..shuttles.unsigned_abs() {
            s = result_edit::step_shuttle(r, s, shuttles.signum());
        }
        self.dialog = Some(Dialog::EditScore {
            f: f.clone(),
            score: s,
        });
    }

    /// Opens every level of `p` on `m` m (the desktop's screenshots use
    /// it; the Levels buttons do the same).
    pub fn show_levels(&mut self, m: u32, p: crate::tables::Prog) {
        self.dialog = Some(Dialog::Levels {
            m,
            p,
            editable: false,
            open: None,
            editing: None,
            target: None,
        });
    }

    /// Opens every level of `p` on `m` m to edit them, as Settings' Levels
    /// button does with Speeds on Custom (`ui/levels.rs`).
    pub fn edit_levels(&mut self, m: u32, p: crate::tables::Prog) {
        self.dialog = Some(Dialog::Levels {
            m,
            p,
            editable: true,
            open: None,
            editing: None,
            target: None,
        });
    }

    /// Opens the level editor on `level` of the levels open to edit (the
    /// desktop's screenshots use it; a tap on the level's row does the
    /// same), with its shuttles `more` up (or down).
    pub fn edit_level(&mut self, level: u32, more: i32) {
        if let Some(Dialog::Levels {
            m,
            p,
            editable: true,
            open,
            editing,
            ..
        }) = &mut self.dialog
        {
            *open = Some(level);
            let Some(mut e) = levels::Editing::level(*m, *p, level) else {
                return;
            };
            for _ in 0..more.unsigned_abs() {
                e.step_shuttles(more.signum());
            }
            *editing = Some(e);
        }
    }

    /// Opens `level`'s row of the levels showing, to its targets (the
    /// desktop's screenshots use it; a tap on the row does the same).
    pub fn open_level(&mut self, level: u32) {
        if let Some(Dialog::Levels { open, .. }) = &mut self.dialog {
            *open = Some(level);
        }
    }

    /// Opens the target editor on the levels showing (the desktop's
    /// screenshots use it; Add a target and a tap on a target do the
    /// same): on the runner's own target `index`, or with `None` a new one
    /// on `level` named `name`.
    pub fn edit_target(&mut self, level: u32, index: Option<usize>, name: &str) {
        let own = self.view.settings.targets.clone();
        if let Some(Dialog::Levels {
            m, p, open, target, ..
        }) = &mut self.dialog
        {
            let t = match index {
                Some(i) => levels::TargetEdit::change(&own, i),
                None => Some(levels::TargetEdit {
                    name: name.to_string(),
                    ..levels::TargetEdit::add(*m, *p, level)
                }),
            };
            if let Some(t) = t {
                *open = Some(t.level);
                *target = Some(t);
            }
        }
    }

    /// What the back key would do now; `None` on Test (the page the app
    /// opens on) with nothing open, where Android's back moves the app to
    /// the background ([`crate::platform::leave`]) and Escape does nothing.
    pub fn back_step(&self) -> Option<Back> {
        if self.menu_open {
            Some(Back::Menu)
        } else if self.dialog.is_some() {
            Some(Back::Dialog)
        } else {
            match self.page {
                Page::Test => None,
                Page::Result(_) | Page::Progress => Some(Back::ToResults),
                _ => Some(Back::ToTest),
            }
        }
    }

    /// Does what the back key does ([`App::back_step`]); false when it was
    /// left alone.
    pub fn back(&mut self) -> bool {
        match self.back_step() {
            Some(Back::Menu) => self.menu_open = false,
            Some(Back::Dialog) => self.close_dialog(),
            Some(Back::ToResults) => self.open(self.up()),
            Some(Back::ToTest) => self.open(Page::Test),
            None => return false,
        }
        true
    }

    /// Where back goes from a result or the progress chart: the chart, for
    /// a result opened from it, else Results.
    fn up(&self) -> Page {
        if matches!(self.page, Page::Result(_)) && self.from_progress {
            Page::Progress
        } else {
            Page::Results
        }
    }

    pub(crate) fn close_dialog(&mut self) {
        if let Some(Dialog::Picker { scanning: true, .. }) = self.dialog {
            platform::scan_watches(false);
        }
        // The level editor and the target editor go back to the levels,
        // their change dropped.
        if let Some(Dialog::Levels {
            editing, target, ..
        }) = &mut self.dialog
            && (editing.is_some() || target.is_some())
        {
            (*editing, *target) = (None, None);
            return;
        }
        self.dialog = None;
    }

    /// Tells the engine when the Test page starts or stops showing (it
    /// keeps the watch sending `live` events while it shows).
    fn tell_test_page(&mut self) {
        let showing = self.page == Page::Test;
        if showing != self.test_page {
            self.test_page = showing;
            platform::dispatch(Input::Test(crate::run::Input::Page(showing)));
        }
    }

    /// Reads what the pages show from the store again when it changed.
    pub fn reload(&mut self) {
        let generation = platform::generation();
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            self.view = View::load(&self.store, &self.page);
            // A result deleted (here or on the watch) while open: back to
            // the list.
            if let Page::Result(f) = &self.page
                && self.view.result(f).is_none()
            {
                self.open(Page::Results);
                self.generation = Some(generation);
                self.view = View::load(&self.store, &self.page);
            }
            if let Some(Dialog::Delete(f) | Dialog::EditScore { f, .. }) = &self.dialog
                && self.view.result(f).is_none()
            {
                self.dialog = None;
            }
            // The levels open to edit while the test's course or speeds
            // changed (on the watch, say): they show the new ones, and a
            // level being changed is dropped, so Done can't save a table
            // of the old ones over them. Speeds that can't be edited shut
            // them.
            let s = &self.view.settings;
            if let Some(Dialog::Levels {
                m,
                p,
                editable: true,
                editing,
                ..
            }) = &mut self.dialog
                && (*m, *p) != (s.m, s.p)
            {
                if s.p.is_own() {
                    (*m, *p, *editing) = (s.m, s.p, None);
                } else {
                    self.dialog = None;
                }
            }
        }
    }

    /// One frame of the app, with no eframe around it: what
    /// [`eframe::App::update`] runs, and what the tests drive.
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.styled {
            apply_theme(ctx);
            platform::set_repaint(ctx);
            self.styled = true;
            // The fonts are there from the next frame: the bold face
            // isn't yet.
            ctx.request_repaint();
            return;
        }
        self.themer.apply(ctx);
        // The phone's font size, followed when it's changed in its
        // settings (the activity isn't made again for it: `configChanges`).
        if self
            .text_checked
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
        {
            self.text_checked = Some(Instant::now());
            let scale = scale_for(platform::font_scale());
            if scale != text_scale() {
                set_text_sizes(ctx, scale);
            }
        }
        // A QR code from the scanner, or one whose page opened the app.
        server::take_link(self);
        if !self.opened {
            self.opened = true;
            platform::dispatch(Input::Opened);
            self.last_tick = Some(Instant::now());
        }
        if self.last_tick.is_none_or(|t| t.elapsed() >= TICK) {
            self.last_tick = Some(Instant::now());
            platform::dispatch(Input::Tick);
        }
        // A test counting down or running: its clock and cues every frame.
        if platform::test_active() {
            // The phone's sensors' readings first (its turn detection, on
            // a test it runs alone), then the frame.
            let readings = platform::take_motion();
            if !readings.is_empty() {
                platform::dispatch(Input::Test(crate::run::Input::Motion(readings)));
            }
            platform::dispatch(Input::Test(crate::run::Input::Frame));
            ctx.request_repaint();
        }
        ctx.request_repaint_after(TICK);
        self.reload();
        self.tell_test_page();

        // Android's back key, or Escape on the desktop (only when there's
        // somewhere to go back to). Back on Test leaves the app.
        if self.back_step().is_some() {
            let pressed = ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack)
                    || (cfg!(not(target_os = "android"))
                        && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            });
            if pressed {
                self.back();
                self.reload();
            }
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack)) {
            platform::leave();
        }

        let ppp = ctx.pixels_per_point();
        let top = platform::status_bar_px() / ppp;
        // The page ends above the keyboard while it's up: Android doesn't
        // shrink the window for it. `bottom` is what's covered at the
        // bottom of the screen, for what floats over the page.
        let covered = crate::ime::keyboard_px() / ppp;
        let bottom = (platform::nav_bar_px() / ppp).max(covered);
        // Keep the field in sight as the keyboard comes up and while typing.
        let reveal = covered != std::mem::replace(&mut self.keyboard, covered)
            || (covered > 0.0
                && ctx.input(|i| {
                    i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Text(_)
                                | egui::Event::Ime(_)
                                | egui::Event::Key { pressed: true, .. }
                        )
                    })
                }));
        let bar = ctx.style().visuals.panel_fill;
        let mut go_back = false;
        // The Test page has no title: its rings go up beside the menu's button
        // (Chris, 30 Dec), which is on the page itself.
        let untitled = self.page == Page::Test;
        if !untitled {
            egui::TopBottomPanel::top("header")
                .frame(Frame::new().fill(bar).inner_margin(Margin {
                    left: 4,
                    right: MARGIN as i8,
                    top: (top + 8.0).min(f32::from(i8::MAX)) as i8,
                    bottom: 4,
                }))
                .show_separator_line(false)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if matches!(self.page, Page::Result(_) | Page::Progress) {
                            go_back = back_arrow(ui).on_hover_text("Back").clicked();
                        } else {
                            let r = hamburger(ui).on_hover_text("Menu");
                            if r.clicked() {
                                self.menu_open = !self.menu_open;
                            }
                            self.menu_button = Some(r.rect);
                        }
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(self.page.title()).font(medium(24.0)).strong(),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                });
        }
        if go_back {
            self.open(self.up());
            self.reload();
        }
        if covered > 0.0 {
            egui::TopBottomPanel::bottom("keyboard")
                .frame(Frame::new().fill(bar))
                .show_separator_line(false)
                .exact_height(covered)
                .show(ctx, |_| {});
        }
        // Under the page's end: the phone's buttons, unless the keyboard's
        // room already covers them.
        let below = if covered > 0.0 { 0.0 } else { bottom };
        if self.page == Page::Test {
            test::foot_buttons(self, ctx, bottom);
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(bar).inner_margin(Margin {
                top: if untitled {
                    top.min(f32::from(i8::MAX)) as i8
                } else {
                    0
                },
                ..Margin::symmetric(MARGIN as i8, 0)
            }))
            .show(ctx, |ui| {
                // Pull down to sync where Sync watch is, while it's on.
                let may_sync = matches!(self.page, Page::Results | Page::Status)
                    && !self.menu_open
                    && self.dialog.is_none()
                    && !platform::watch_app_update().in_flight();
                let pull = self.pull.update(ctx, may_sync);
                // Results scrolls on its own, so it keeps its place while
                // a result (or another page) is open.
                let id = if self.page == Page::Results {
                    "results"
                } else {
                    "page"
                };
                let mut scroll = egui::ScrollArea::vertical()
                    .id_salt(id)
                    .auto_shrink([false, false]);
                if std::mem::take(&mut self.to_top) {
                    scroll = scroll.vertical_scroll_offset(0.0);
                    self.floor = 0.0;
                }
                let floor = self.floor;
                let scrolled = scroll.show(ui, |ui| {
                    if untitled {
                        // Nearly where it is on the other pages, until it's scrolled.
                        let at = egui::pos2(
                            ctx.content_rect().min.x + 4.0,
                            ui.cursor().min.y + MENU_TOP_UNTITLED,
                        );
                        let menu = egui::Rect::from_min_size(at, Vec2::splat(MENU_BUTTON));
                        self.menu_button = Some(menu);
                        if self.error.is_some() {
                            ui.add_space(MENU_TOP_UNTITLED + MENU_BUTTON + 4.0);
                        }
                    } else {
                        ui.add_space(8.0);
                    }
                    if let Some(pull) = pull {
                        pull::indicator(ui, pull);
                        ui.add_space(4.0);
                    }
                    if let Some(e) = self.error.clone() {
                        card(ui, |ui| {
                            ui.colored_label(ui.visuals().error_fg_color, e);
                        });
                    }
                    match self.page.clone() {
                        Page::Results => results::show(self, ui),
                        Page::Result(f) => result::show(self, ui, &f),
                        Page::Progress => progress::show(self, ui),
                        Page::Test => test::show(self, ui),
                        Page::Status => status_page::show(self, ui),
                        Page::Settings => settings::show(self, ui),
                        Page::Technical => technical::show(self, ui),
                    }
                    // Over the rings' square, whose corner it's in.
                    if let Some(at) = self.menu_button.filter(|_| untitled) {
                        self.page_menu_button(ui, at);
                    }
                    // Clear of the navigation bar at the end.
                    ui.add_space(24.0 + below);
                    // No shorter than what the screen showed last frame:
                    // scrolled to the end, a part getting shorter would
                    // otherwise move the page down by as much.
                    let short = floor - ui.min_rect().height();
                    if short > 0.0 {
                        ui.add_space(short);
                    }
                    let typing = self.typing.map(|(_, ime)| ime);
                    if reveal && let Some(ime) = ctx.output(|o| o.ime).or(typing) {
                        ui.scroll_to_rect(ime.rect.expand(12.0), None);
                    }
                });
                self.pull.scrolled(scrolled.state.offset.y);
                self.floor = scrolled.state.offset.y + scrolled.inner_rect.height();
            });
        dialog::set_bottom(ctx, bottom);
        result::delete_dialog(self, ctx);
        server::delete_dialog(self, ctx);
        server::link_dialog(self, ctx);
        result_edit::dialog(self, ctx);
        settings::picker(self, ctx);
        levels::dialog(self, ctx);
        heart::dialog(self, ctx);
        test_settings::start_again_dialog(self, ctx);
        time_picker::dialog(self, ctx);
        self.drawer(ctx, top, platform::nav_bar_px() / ppp);
        // Whatever a page dispatched shows from the next frame.
        self.reload();
        heart::offer(self);
        heart::track(self);
        self.tell_test_page();
        self.keyboard_field(ctx);
    }

    /// The menu's button on a page with no title, `at` its place in the page's
    /// margin.
    fn page_menu_button(&mut self, ui: &mut egui::Ui, at: egui::Rect) {
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(at));
        // (The page is clipped to within its margins.)
        let clip = ui.clip_rect();
        ui.set_clip_rect(clip.with_min_x(at.min.x));
        if hamburger(&mut ui).on_hover_text("Menu").clicked() {
            self.menu_open = !self.menu_open;
        }
    }

    /// Tells the phone's keyboard which field it types into (see
    /// [`crate::ime`]), as blink's. A tap in the field it's in also brings
    /// the keyboard back if it was put away.
    fn keyboard_field(&mut self, ctx: &egui::Context) {
        let focus = ctx.memory(|m| m.focused());
        let ime = match ctx.output(|o| o.ime) {
            Some(ime) => Some(ime),
            // The field still has focus but wasn't drawn in sight (the
            // keyboard just came up over it): it keeps the keyboard, and
            // the page scrolls it back into view.
            None => self
                .typing
                .filter(|(id, _)| Some(*id) == focus)
                .map(|(_, ime)| ime),
        };
        self.typing = ime.zip(focus).map(|(ime, id)| (id, ime));
        if let Some(ime) = ime {
            ctx.output_mut(|o| o.ime = Some(ime));
        }
        let field = self.typing.map(|(id, _)| id);
        platform::keyboard_wanted(field.is_some());
        let tapped = ctx.input(|i| i.pointer.any_pressed());
        if let Some((generation, kind)) = crate::ime::focused(field, tapped) {
            platform::restart_keyboard(generation, kind, field.is_some());
            if field.is_some() && tapped {
                ctx.send_viewport_cmd(egui::ViewportCommand::IMEAllowed(true));
            }
        }
    }

    /// The slide-out menu, as blink's: a scrim over the page and a drawer
    /// from the left, the full height of the screen with its items clear of
    /// the status bar and the navigation bar (`nav`, in points). A tap on
    /// the scrim, or on the menu button over it, shuts it; so does a drag
    /// to the left anywhere, which pulls it with the finger
    /// ([`DrawerMotion`]): let go past a third of the way, or with a flick,
    /// and it slides the rest of the way shut, else it springs back open.
    fn drawer(&mut self, ctx: &egui::Context, top: f32, nav: f32) {
        let screen = ctx.content_rect();
        let width = (screen.width() * 0.8).min(320.0);
        let (released, moved, velocity, dt) = ctx.input(|i| {
            let d = match (i.pointer.press_origin(), i.pointer.interact_pos()) {
                (Some(from), Some(to)) => Some(to - from),
                _ => None,
            };
            (
                i.pointer.any_released(),
                d,
                i.pointer.velocity(),
                // Real time: egui's stable_dt is a guess at the frame rate.
                i.unstable_dt.min(1.0 / 60.0),
            )
        });
        if self
            .menu_motion
            .update(self.menu_open, width, dt, released, moved, velocity)
        {
            self.menu_open = false;
        }
        if self.menu_motion.moving(self.menu_open) {
            ctx.request_repaint();
        }
        let t = self.menu_motion.pos;
        if t <= 0.0 {
            return;
        }
        let under = if self.page == Page::Test {
            MENU_TOP_UNTITLED
        } else {
            MENU_TOP
        };
        let place = egui::Rect::from_min_size(
            egui::pos2(screen.min.x + 4.0, screen.min.y + top + under),
            Vec2::splat(MENU_BUTTON),
        );
        // (Not higher, where the Test page may have scrolled it to.)
        let button = self
            .menu_button
            .filter(|b| self.page != Page::Test || b.min.y > place.min.y)
            .unwrap_or(place);
        let scrim = egui::Id::new("scrim");
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, scrim))
            .rect_filled(screen, 0.0, Color32::from_black_alpha((140.0 * t) as u8));
        // It takes taps only while the menu is meant open: once it's shut
        // (a row picked, a swipe), the page under it has them again while it
        // slides away, rather than a tap there going nowhere.
        if self.menu_open {
            let tapped = egui::Area::new(scrim)
                .order(egui::Order::Foreground)
                .fixed_pos(screen.min)
                .show(ctx, |ui| {
                    ui.allocate_exact_size(screen.size(), egui::Sense::click())
                        .1
                        .clicked()
                })
                .inner;
            if tapped {
                self.menu_open = false;
            }
        }
        let fill = ctx.style().visuals.window_fill;
        let bottom_margin = (12.0 + nav).round().min(f32::from(i8::MAX)) as i8;
        let mut picked = None;
        egui::Area::new(egui::Id::new("drawer_panel"))
            .order(egui::Order::Tooltip)
            .constrain(false)
            .fixed_pos(egui::pos2(screen.min.x - width * (1.0 - t), screen.min.y))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(fill)
                    .corner_radius(CornerRadius {
                        nw: 0,
                        sw: 0,
                        ne: 20,
                        se: 20,
                    })
                    .inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 0,
                        bottom: bottom_margin,
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 24.0);
                        ui.set_min_height(screen.height() - f32::from(bottom_margin));
                        ui.add_space(button.min.y - screen.min.y);
                        ui.allocate_ui_with_layout(
                            Vec2::new(ui.available_width(), button.height()),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add_space(48.0);
                                ui.label(
                                    RichText::new("Beep Test").font(medium(24.0)).color(ACCENT),
                                );
                            },
                        );
                        ui.add_space(16.0);
                        for page in Page::MENU {
                            let on = self.page == page
                                || (page == Page::Results
                                    && matches!(self.page, Page::Result(_) | Page::Progress));
                            let text = RichText::new(format!("{}   {}", page.icon(), page.title()))
                                .size(18.0 * text_scale());
                            let text = if on {
                                text.color(ACCENT).strong()
                            } else {
                                text
                            };
                            let item = egui::Button::new(text)
                                .fill(if on {
                                    ACCENT.gamma_multiply(0.18)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(24))
                                .min_size(Vec2::new(ui.available_width(), 52.0));
                            if ui.add(item).clicked() {
                                picked = Some(page);
                            }
                        }
                    });
            });
        if let Some(page) = picked {
            self.open(page);
        }
        // The menu button stays where it was, over the drawer, to shut it.
        egui::Area::new(egui::Id::new("drawer_toggle"))
            .order(egui::Order::Debug)
            .constrain(false)
            .fixed_pos(button.min)
            .show(ctx, |ui| {
                if hamburger(ui).on_hover_text("Close the menu").clicked() {
                    self.menu_open = false;
                }
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(ctx);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        crate::ime::drain(ctx, &mut raw_input.events);
    }
}

/// How far a drag has to go sideways before the menu follows it, so a tap
/// or a scroll doesn't nudge it.
const DRAG_SLOP: f32 = 8.0;
/// Let go past this much of the menu's width and it shuts.
const CLOSE_FRACTION: f32 = 1.0 / 3.0;
/// Or flick it left at least this fast (points a second), over this far.
const FLING: f32 = 600.0;
const FLING_MIN: f32 = 24.0;
/// How quickly it settles once let go (or opened or shut with a tap): most
/// of the way in about a fifth of a second, easing in at the end.
const SETTLE: f32 = 14.0;

/// Where the menu is, from 0 (shut) to 1 (open), as blink's. While a finger
/// drags it to the left it follows the finger; let go and it slides on from
/// there to open or shut. egui forgets where the press started on the frame
/// the finger lifts, so this keeps the drag from the frames before.
#[derive(Debug, Default)]
struct DrawerMotion {
    pos: f32,
    /// How far left the finger has pulled it, while it's held.
    drag: Option<f32>,
    /// The finger's sideways speed on the drag's last frame.
    velocity: f32,
}

impl DrawerMotion {
    /// Feeds one frame: whether the menu is meant to be open, its width, the
    /// frame's time, whether the pointer was released, how far it has moved
    /// since the press, and its velocity. True when a swipe shuts the menu.
    fn update(
        &mut self,
        open: bool,
        width: f32,
        dt: f32,
        released: bool,
        moved: Option<Vec2>,
        velocity: Vec2,
    ) -> bool {
        if !open {
            self.drag = None;
        } else if let Some(d) = moved
            && (self.drag.is_some() || (d.x < -DRAG_SLOP && d.x.abs() > d.y.abs()))
        {
            self.drag = Some((-d.x).clamp(0.0, width));
            self.velocity = velocity.x;
        }
        let mut close = false;
        if released && let Some(px) = self.drag.take() {
            close = px > width * CLOSE_FRACTION || (px > FLING_MIN && self.velocity < -FLING);
        }
        match self.drag {
            Some(px) => self.pos = 1.0 - px / width,
            None => {
                let target = if open && !close { 1.0 } else { 0.0 };
                let step = 1.0 - (-dt.clamp(0.0, 0.1) * SETTLE).exp();
                self.pos += (target - self.pos) * step;
                if (target - self.pos).abs() < 0.003 {
                    self.pos = target;
                }
            }
        }
        close
    }

    /// Whether it's still on its way somewhere, so needs another frame.
    fn moving(&self, open: bool) -> bool {
        self.drag.is_none() && self.pos != if open { 1.0 } else { 0.0 }
    }
}

/// Android-like sizes, as blink's: 17 sp body text (times the phone's font
/// size setting, [`set_text_sizes`]), 48 dp touch targets, and the bold
/// face.
pub(crate) fn apply_theme(ctx: &egui::Context) {
    add_fonts(ctx);
    if let Some(density) = platform::density() {
        ctx.set_pixels_per_point(density);
    }
    set_text_sizes(ctx, scale_for(platform::font_scale()));
    ctx.all_styles_mut(|style| {
        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(10.0, 12.0);
        s.button_padding = Vec2::new(18.0, 12.0);
        s.interact_size = Vec2::new(48.0, 48.0);
        s.icon_width = 26.0;
        s.icon_width_inner = 14.0;
        s.icon_spacing = 12.0;
        s.scroll.bar_width = 4.0;
        // A phone's text isn't picked up by a press: a press on a card
        // opens it.
        style.interaction.selectable_labels = false;
        let v = &mut style.visuals;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
        v.hyperlink_color = ACCENT;
        let radius = CornerRadius::same(12);
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = radius;
        }
        v.widgets.inactive.expansion = 0.0;
    });
}

/// Adds the bold face (`fonts/Ubuntu-Medium.ttf`) to egui's own fonts, as
/// the family [`BOLD`].
fn add_fonts(ctx: &egui::Context) {
    use egui::FontFamily;
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Ubuntu-Medium".into(),
        egui::FontData::from_static(include_bytes!("../fonts/Ubuntu-Medium.ttf")).into(),
    );
    let mut bold = vec!["Ubuntu-Medium".to_string()];
    bold.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold);
    ctx.set_fonts(fonts);
}

/// The medium (bold) face at `size`, times the phone's text size
/// ([`text_scale`]).
pub(crate) fn medium(size: f32) -> FontId {
    FontId::new(size * text_scale(), egui::FontFamily::Name(BOLD.into()))
}

/// The most and least the phone's font size setting scales the text by:
/// past 1.3 the pages' rows (a result card's score beside its course, the
/// levels table on a small phone) no longer fit.
pub const TEXT_SCALE: std::ops::RangeInclusive<f32> = 0.85..=1.3;

thread_local! {
    /// The text scale applied ([`set_text_sizes`]). The UI draws on one
    /// thread, and it's that thread's: each test (a thread of its own)
    /// has its own, so tests at different sizes don't change each other's.
    static SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// What the text sizes are multiplied by: Android's font size setting
/// (`Configuration.fontScale`), kept within [`TEXT_SCALE`]; 1 until known.
pub(crate) fn text_scale() -> f32 {
    SCALE.get()
}

/// The scale for the phone's font size setting `asked` (1 when it can't
/// say), within [`TEXT_SCALE`].
pub fn scale_for(asked: Option<f32>) -> f32 {
    asked
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or(1.0)
        .clamp(*TEXT_SCALE.start(), *TEXT_SCALE.end())
}

/// The text styles at `scale` times the app's own sizes (17 sp body text,
/// as blink's), and [`medium`]'s too from now on.
pub fn set_text_sizes(ctx: &egui::Context, scale: f32) {
    SCALE.set(scale);
    ctx.all_styles_mut(|style| {
        use egui::FontFamily::Proportional;
        style.text_styles = [
            (TextStyle::Heading, FontId::new(26.0 * scale, Proportional)),
            (TextStyle::Body, FontId::new(17.0 * scale, Proportional)),
            (TextStyle::Button, FontId::new(17.0 * scale, Proportional)),
            (
                TextStyle::Monospace,
                FontId::new(15.0 * scale, egui::FontFamily::Monospace),
            ),
            (TextStyle::Small, FontId::new(14.0 * scale, Proportional)),
        ]
        .into();
    });
}

/// How wide `text` is on one line of body text.
pub(crate) fn body_width(ui: &egui::Ui, text: &str) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER)
        .size()
        .x
}

/// An outline round a text box's `response`, so it reads as a box to type
/// into on either theme: the accent while it has focus.
pub(crate) fn outline(ui: &egui::Ui, response: &egui::Response) {
    let stroke = if response.has_focus() {
        egui::Stroke::new(1.5_f32, ACCENT)
    } else {
        egui::Stroke::new(1.0_f32, ui.visuals().weak_text_color().gamma_multiply(0.6))
    };
    ui.painter().rect_stroke(
        response.rect,
        ui.visuals().widgets.inactive.corner_radius,
        stroke,
        egui::StrokeKind::Inside,
    );
}

/// A card, as blink's: a faint fill, a hairline edge, round corners.
pub(crate) fn card<R>(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> (R, egui::Response) {
    let shown = Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(16, chip::GAP as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    ui.add_space(4.0);
    (shown.inner, shown.response)
}

/// A full-width filled button.
pub(crate) fn primary(ui: &mut egui::Ui, text: &str) -> bool {
    let button = egui::Button::new(RichText::new(text).color(Color32::WHITE).strong()).fill(ACCENT);
    ui.add_sized([ui.available_width(), 48.0], button).clicked()
}

/// A full-width outlined button, in `color` (the accent when `None`).
pub(crate) fn secondary(ui: &mut egui::Ui, text: &str, color: Option<Color32>) -> bool {
    let color = color.unwrap_or(ACCENT);
    let button = egui::Button::new(RichText::new(text).color(color))
        .stroke(Stroke::new(1.5_f32, color))
        .fill(Color32::TRANSPARENT);
    ui.add_sized([ui.available_width(), 48.0], button).clicked()
}

/// A page with nothing on it yet: a title and a few words.
pub(crate) fn empty(ui: &mut egui::Ui, title: &str, detail: &str) {
    ui.add_space(32.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).font(medium(20.0)).strong());
        ui.add_space(4.0);
        ui.label(RichText::new(detail).weak());
    });
}

/// A small heading over a card.
pub(crate) fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(title).weak());
}

/// A small spinner, the size of a line of text: something's under way.
pub(crate) fn spinner(ui: &mut egui::Ui) {
    ui.add(egui::Spinner::new().size(18.0));
}

/// The menu button's size, square.
const MENU_BUTTON: f32 = 44.0;
/// How far under the status bar it is, in the middle of the title's line, and
/// on the Test page, which has none: its lines' top as far from the screen's
/// edge there as their left ends are (Chris, 30 Dec).
const MENU_TOP: f32 = 10.0;
const MENU_TOP_UNTITLED: f32 = 1.0;

/// Three lines; opens the menu. It starts on a whole pixel, so the same
/// button drawn over the open menu lines up with it to the pixel.
fn hamburger(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(MENU_BUTTON), egui::Sense::click());
    let rect =
        egui::Rect::from_min_size(rect.min.round_to_pixels(ui.pixels_per_point()), rect.size());
    let color = ui.visuals().text_color();
    let stroke = Stroke::new(2.5_f32, color);
    let c = rect.center();
    for dy in [-7.0, 0.0, 7.0] {
        ui.painter().line_segment(
            [
                egui::pos2(c.x - 11.0, c.y + dy),
                egui::pos2(c.x + 11.0, c.y + dy),
            ],
            stroke,
        );
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Menu"));
    response.with_new_rect(rect)
}

/// An arrow pointing left: back to Results.
fn back_arrow(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(MENU_BUTTON), egui::Sense::click());
    let stroke = Stroke::new(2.5_f32, ui.visuals().text_color());
    let c = rect.center();
    let painter = ui.painter();
    let tip = c + Vec2::new(-10.0, 0.0);
    painter.line_segment([tip, c + Vec2::new(10.0, 0.0)], stroke);
    painter.line_segment([tip, c + Vec2::new(-3.0, -7.0)], stroke);
    painter.line_segment([tip, c + Vec2::new(-3.0, 7.0)], stroke);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Back"));
    response
}

/// "9:03", or "1:02:03" past the hour, for `s` seconds.
pub(crate) fn duration(s: f64) -> String {
    let s = if s.is_finite() {
        s.max(0.0).round() as u64
    } else {
        0
    };
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Store::open(dir.path()).unwrap());
        (dir, App::new(store))
    }

    #[test]
    fn back_closes_what_is_open_first_then_goes_back_to_test() {
        let (_dir, mut app) = app();
        // The app opens on Test, where with nothing open the back key is
        // Android's (which moves the app to the background).
        assert_eq!(app.page, Page::Test);
        assert_eq!(app.back_step(), None);
        assert!(!app.back());

        app.open(Page::Result("beeptest.1764334800.csv".into()));
        app.ask_delete();
        app.menu_open = true;
        assert_eq!(app.back_step(), Some(Back::Menu));
        assert!(app.back());
        assert_eq!(app.back_step(), Some(Back::Dialog));
        assert!(app.back());
        assert_eq!(app.dialog, None);
        assert_eq!(app.page, Page::Result("beeptest.1764334800.csv".into()));
        assert_eq!(app.back_step(), Some(Back::ToResults));
        assert!(app.back());
        assert_eq!(app.page, Page::Results);

        for page in [Page::Results, Page::Status, Page::Settings, Page::Technical] {
            app.open(page);
            assert_eq!(app.back_step(), Some(Back::ToTest));
            assert!(app.back());
            assert_eq!(app.page, Page::Test);
            assert_eq!(app.back_step(), None);
        }
    }

    #[test]
    fn delete_is_only_asked_on_a_result() {
        let (_dir, mut app) = app();
        app.ask_delete();
        assert_eq!(app.dialog, None);
        app.open(Page::Result("beeptest.1.csv".into()));
        app.ask_delete();
        assert_eq!(app.dialog, Some(Dialog::Delete("beeptest.1.csv".into())));
    }

    #[test]
    fn the_text_follows_the_phones_font_size_within_reason() {
        assert_eq!(scale_for(None), 1.0);
        assert_eq!(scale_for(Some(1.15)), 1.15);
        assert_eq!(scale_for(Some(2.0)), 1.3);
        assert_eq!(scale_for(Some(0.5)), 0.85);
        assert_eq!(scale_for(Some(f32::NAN)), 1.0);
        let ctx = egui::Context::default();
        set_text_sizes(&ctx, 1.3);
        let body = ctx.style().text_styles[&TextStyle::Body].size;
        let bold = medium(16.0).size;
        set_text_sizes(&ctx, 1.0);
        assert!((body - 22.1).abs() < 1e-4, "{body}");
        assert!((bold - 20.8).abs() < 1e-4, "{bold}");
        assert_eq!(ctx.style().text_styles[&TextStyle::Body].size, 17.0);
        assert_eq!(medium(16.0).size, 16.0);
    }

    #[test]
    fn the_text_scale_is_the_drawing_threads_own() {
        // Another test (or anything else) at another size, at the same
        // time, on its thread: this one's sizes stay as they are.
        set_text_sizes(&egui::Context::default(), 1.0);
        std::thread::spawn(|| {
            set_text_sizes(&egui::Context::default(), 1.3);
            assert!((medium(16.0).size - 20.8).abs() < 1e-4);
        })
        .join()
        .unwrap();
        assert_eq!(medium(16.0).size, 16.0);
        assert_eq!(text_scale(), 1.0);
    }

    const W: f32 = 300.0;
    const FRAME: f32 = 1.0 / 60.0;

    /// An open menu, settled.
    fn open() -> DrawerMotion {
        let mut m = DrawerMotion::default();
        for _ in 0..120 {
            m.update(true, W, FRAME, false, None, Vec2::ZERO);
        }
        assert_eq!(m.pos, 1.0);
        m
    }

    /// Drags it by `d`, frame by frame at `speed`, then lets go: whether it
    /// shut.
    fn swipe(m: &mut DrawerMotion, d: Vec2, speed: f32) -> bool {
        for i in 1..=10 {
            m.update(
                true,
                W,
                FRAME,
                false,
                Some(d * (i as f32 / 10.0)),
                Vec2::new(-speed, 0.0),
            );
        }
        // On release egui no longer has the press origin.
        m.update(true, W, FRAME, true, None, Vec2::ZERO)
    }

    #[test]
    fn it_slides_open_and_shut_rather_than_jumping() {
        let mut m = DrawerMotion::default();
        m.update(true, W, FRAME, false, None, Vec2::ZERO);
        assert!(m.pos > 0.0 && m.pos < 0.5, "{}", m.pos);
        let m = &mut open();
        m.update(false, W, FRAME, false, None, Vec2::ZERO);
        assert!(m.pos < 1.0 && m.pos > 0.5, "{}", m.pos);
        for _ in 0..120 {
            m.update(false, W, FRAME, false, None, Vec2::ZERO);
        }
        assert_eq!(m.pos, 0.0);
        assert!(!m.moving(false));
    }

    #[test]
    fn it_follows_the_finger_while_held() {
        let mut m = open();
        m.update(
            true,
            W,
            FRAME,
            false,
            Some(Vec2::new(-100.0, 5.0)),
            Vec2::ZERO,
        );
        assert!((m.pos - (1.0 - 100.0 / W)).abs() < 1e-4, "{}", m.pos);
        // Not past fully open, if the finger goes back right.
        m.update(
            true,
            W,
            FRAME,
            false,
            Some(Vec2::new(40.0, 5.0)),
            Vec2::ZERO,
        );
        assert_eq!(m.pos, 1.0);
    }

    #[test]
    fn letting_go_past_a_third_shuts_it_from_where_the_finger_left_it() {
        let mut m = open();
        assert!(swipe(&mut m, Vec2::new(-150.0, 10.0), 100.0));
        // It carries on from halfway, not from fully open.
        assert!(m.pos < 0.5 && m.pos > 0.3, "{}", m.pos);
        for _ in 0..120 {
            m.update(false, W, FRAME, false, None, Vec2::ZERO);
        }
        assert_eq!(m.pos, 0.0);
    }

    #[test]
    fn a_short_slow_drag_springs_back() {
        let mut m = open();
        assert!(!swipe(&mut m, Vec2::new(-60.0, 0.0), 100.0));
        assert!(m.pos > 0.8 && m.pos < 1.0, "{}", m.pos);
        for _ in 0..120 {
            m.update(true, W, FRAME, false, None, Vec2::ZERO);
        }
        assert_eq!(m.pos, 1.0);
    }

    #[test]
    fn a_short_flick_shuts_it() {
        let mut m = open();
        assert!(swipe(&mut m, Vec2::new(-60.0, 0.0), 1200.0));
    }

    #[test]
    fn taps_and_vertical_or_rightward_drags_dont_move_it() {
        for d in [
            Vec2::new(-5.0, 0.0),
            Vec2::new(-60.0, 120.0),
            Vec2::new(80.0, 0.0),
        ] {
            let mut m = open();
            assert!(!swipe(&mut m, d, 1200.0), "{d:?}");
            assert_eq!(m.pos, 1.0, "{d:?}");
        }
    }

    #[test]
    fn durations_read_as_a_stopwatch() {
        assert_eq!(duration(0.0), "0:00");
        assert_eq!(duration(59.6), "1:00");
        assert_eq!(duration(543.0), "9:03");
        assert_eq!(duration(3723.0), "1:02:03");
        assert_eq!(duration(f64::NAN), "0:00");
        assert_eq!(duration(-5.0), "0:00");
    }
}
