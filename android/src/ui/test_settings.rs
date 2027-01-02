//! Settings' "Beep test" section: the one place the test's settings are
//! set, for the phone's tests and the watch's alike
//! (`crate::store::TestSettings`, changed with `Input::SetTest`; the sync
//! engine sends the watch's part with `beeptest-set` and keeps it pending
//! until the watch's `state` says it has it).
//!
//! - **Mode** ([`MODE`]; the watch's too): at the top (Chris, 2 Jan). Presets in order of speed ("8, 9" is the
//!   standard test, then "8, 8.5", "8.5, 9", "8.5, 9.5"), the
//!   UK police 15 m test ([`POLICE_CHIP`]: it fixes Distance at 15 m,
//!   shown with why, until another Mode frees it; under it the switch
//!   [`PRINTED`], the College's printed times for levels 1 to 5 instead of
//!   its recording's, preset 5), or Custom with two
//!   steppers, **Starting speed** ([`START`]) and **Increase per level**
//!   ([`INC`]). Under them, what that gives in a line ("21 levels, 8.5 to
//!   18.5 km/h, 22 min"; for the police test, that 5.4 is the standard for
//!   officers too), with the **Levels** button, which opens every level in
//!   a pop-up (`ui/levels.rs`). With Custom, the pop-up edits the levels:
//!   the first edit makes the speeds a table of the user's own, and then
//!   the line says so ("Your own table: 21 levels, 8.5 to 18.5 km/h, 23
//!   min") and, as the two steppers would mean nothing, **Start again from
//!   a starting speed** takes their place (it asks first: the edited
//!   levels go, [`start_again`]).
//!   The last of them is **Intervals**, interval training ([`intervals`]):
//!   while it's chosen, how long the warm-up is, how many intervals, how
//!   long each hard part is and how long the recovery, with the heart rate
//!   each is for, and **Spoken prompts** (the phone's alone), in place of
//!   everything below.
//! - **Distance**: 20 m, 15 m, or Other, with a stepper ([`OTHER_COURSE`],
//!   1 m a step).
//! - **Alternating levels** ([`alternating`]): a switch, with any speeds,
//!   and while it's on how many levels back each step back goes and how much
//!   of that level it runs.
//! - **Treadmill** ([`treadmill`]: Fixed incline, or each level's own with
//!   braking, its effort, air resistance and body weight; Shuttle beeps)
//!   and **Auto stop** with its two switches.
//!
//! What changes how a test sounds, shows or is recorded but not the test
//! itself (Chris: "Sounds, ring levels ... don't effect the test
//! parameters") is on Technical settings ([`technical`]):
//!
//! - **Countdown** ([`countdown`]): the seconds from Start to the test, a
//!   box to type into or step (the watch's too).
//! - **Beep on the phone**, and under it **Say at each new level**
//!   (`ui/say.rs`): three switches, the phone's alone.
//! - **Test ring levels** ([`ring_row`]): how many levels the Test
//!   page's innermost ring shows, 1 to 21 (10 at first) in a box to type
//!   into or step, or with its switch on, **my best**, the highest level
//!   reached so far, with the number that gives ("(level 7)"). The phone's alone, like Beep on the
//!   phone: saved at once with `Input::SetRing`, never sent to the watch.
//! - **Police role levels on the rings** (`ui/roles.rs`), with any speeds
//!   (choosing the UK police test turns it on), and under it **Bell at
//!   each target and new PB** and **Say each target and new PB** (the
//!   roles', the runner's own, and passing the personal best).
//! - **Record GPS speed** (the watch's).
//!
//! A stepper's taps are gathered for [`HOLD_S`] after the last before
//! they're dispatched (or when the page is left), so ten taps send the
//! watch one `beeptest-set`, not ten. What isn't on the watch yet says so;
//! a course other than 20 or 15 m, or custom speeds, with a watch whose app
//! is too old for them (its `state` has no `live`) says that, with the
//! update button, and the engine doesn't send them; so does a preset the
//! watch's app hasn't got (the police test before 0.0.8, 8.5, 9.0, 9.5...
//! before 0.0.9: its `state`'s presets), and a table of the user's own
//! one that hasn't got them (before 0.0.10: its `state` has no `table`).

use super::chip::{self, Choice};
use super::time_picker::{Part, TimeEdit};
use super::{App, Dialog, card, dialog, toggle};
use super::{levels, status};
use crate::heart::Heart;
use crate::link;
use crate::platform;
use crate::store::{Pending, RingLevels, TestSettings, WatchState};
use crate::sync::Input;
use crate::tables::{self, Alt, Intervals, Prog};
use egui::{RichText, Sense, Vec2};
use std::cmp::Ordering;

/// The kind of test, at the top: the speeds it runs on, or intervals.
pub(crate) const MODE: &str = "Mode";
/// The last of its chips, and interval training's steppers and switch.
pub(crate) const INTERVALS: &str = "Intervals";
pub(crate) const SETS: &str = "How many";
pub(crate) const COACH: &str = "Spoken prompts";

/// The Other distance's stepper, metres.
pub const OTHER_COURSE: (u32, u32) = (5, 50);
/// Custom speeds' steppers: from, to and the step, km/h.
pub const START: (f64, f64, f64) = (4.0, 14.0, 0.5);
pub const INC: (f64, f64, f64) = (0.0, 2.0, 0.25);
/// How long after a stepper's last tap the change goes, s.
pub const HOLD_S: f64 = 0.7;
/// The police test's chip.
pub const POLICE_CHIP: &str = "UK police (15 m)";

/// The police test's switch: on, the College's printed times for levels 1
/// to 5 ([`Prog::POLICE_DOC`]); off, its recording's ([`Prog::POLICE`]).
pub const PRINTED: &str = "Printed times for levels 1 to 5, not the recording's";

/// The presets the Mode chips show, in [`tables::SHOWN`]'s order: the
/// police test once, its printed times being its switch.
fn chip_presets() -> impl Iterator<Item = u32> {
    tables::SHOWN
        .into_iter()
        .filter(|&i| i != tables::POLICE_DOC)
}
/// Other's course, and Custom's speeds, when none was chosen before.
const OTHER_FIRST: u32 = 25;
const CUSTOM_FIRST: (f64, f64) = (8.5, 0.25);
/// The action that takes the steppers' place with a table of the user's
/// own.
pub const START_AGAIN: &str = "Start again from a starting speed";

/// The section's own state: stepper taps not yet dispatched, and the last
/// other course and custom speeds, offered again by Other and Custom.
#[derive(Debug, Default)]
pub(crate) struct State {
    draft_m: Option<u32>,
    draft_p: Option<Prog>,
    /// The Treadmill setting with the Incline or Body weight stepped or
    /// typed, and Auto stop and Countdown stepped, not yet dispatched.
    draft_tm: Option<u32>,
    draft_miss: Option<u8>,
    draft_cd: Option<u32>,
    /// When the last stepper tap was (egui's time).
    at: f64,
    other_m: Option<u32>,
    custom: Option<Prog>,
}

impl State {
    /// Dispatches what the steppers gathered, if anything.
    pub fn flush(&mut self) {
        let (m, p) = (self.draft_m.take(), self.draft_p.take());
        if m.is_some() || p.is_some() {
            platform::dispatch(Input::SetTest {
                m,
                p,
                gps: None,
                beep: None,
            });
        }
        if let Some(tm) = self.draft_tm.take() {
            platform::dispatch(Input::SetTreadmill(tm));
        }
        if let Some(miss) = self.draft_miss.take() {
            platform::dispatch(Input::SetMiss(miss));
        }
        if let Some(cd) = self.draft_cd.take() {
            platform::dispatch(Input::SetCountdown(cd));
        }
    }

    /// The speeds, or intervals, as stepped, or as `saved`.
    pub fn shown(&self, saved: &TestSettings) -> Prog {
        self.draft_p.unwrap_or(saved.p)
    }

    /// Dispatches `p`, with anything else gathered.
    pub fn set_p(&mut self, p: Prog) {
        self.draft_p = Some(p);
        self.flush();
    }

    /// Dispatches what the steppers gathered [`HOLD_S`] after their last
    /// tap, or has the page drawn again to; whether it did.
    fn let_go(&mut self, ui: &egui::Ui) -> bool {
        if !self.held() {
            return false;
        }
        if ui.input(|i| i.time) - self.at >= HOLD_S {
            self.flush();
            return true;
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
        false
    }

    fn held(&self) -> bool {
        self.draft_m.is_some()
            || self.draft_p.is_some()
            || self.draft_tm.is_some()
            || self.draft_miss.is_some()
            || self.draft_cd.is_some()
    }
}

/// `v` moved one `step` along (`dir` -1 or 1) to the next whole step, kept
/// within `lo..=hi`.
pub(crate) fn step(v: f64, dir: i32, (lo, hi, step): (f64, f64, f64)) -> f64 {
    let k = v / step;
    let k = if dir > 0 {
        (k + 1e-9).floor() + 1.0
    } else {
        (k - 1e-9).ceil() - 1.0
    };
    (k * step).clamp(lo, hi)
}

/// The Mode chips' words for the presets, in the order they're shown
/// ([`tables::SHOWN`], by speed): "8, 9", "8, 8.5", "8.5, 9", "8.5, 9.5",
/// [`POLICE_CHIP`]. Custom comes after them.
pub fn speeds_chips() -> Vec<String> {
    chip_presets()
        .map(|i| match Prog::Preset(i) {
            p if p.is_police() => POLICE_CHIP.to_string(),
            p => p.short(),
        })
        .collect()
}

/// What isn't on the watch yet, for the line that says so: "The distance
/// and speeds", or `None` when everything is.
pub(crate) fn pending_words(p: Pending) -> Option<String> {
    let names: Vec<&str> = [
        (p.m, "distance"),
        (p.p, "mode"),
        (p.gps, "GPS setting"),
        (p.miss, "Auto stop"),
        (p.tm, "Treadmill setting"),
        (p.late, "Auto stop's counting"),
        (p.cd, "countdown"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    let list = match names.as_slice() {
        [] => return None,
        [a] => (*a).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    };
    Some(format!("The {list}"))
}

/// The custom speeds Start again goes back to from table `t`: its level
/// 1's speed, and the step from level 1 to 2 (none with one level), each
/// kept to its stepper's range ([`START`], [`INC`]).
pub fn start_again(t: &tables::Table) -> Prog {
    let first = t.speed(1);
    let inc = if t.levels() > 1 {
        t.speed(2) - first
    } else {
        0.0
    };
    Prog::custom(first.clamp(START.0, START.1), inc.clamp(INC.0, INC.1)).unwrap_or(Prog::Custom {
        start: CUSTOM_FIRST.0,
        inc: CUSTOM_FIRST.1,
    })
}

/// "Start again from a starting speed?", while it's asked: Start again
/// makes the speeds custom ones again ([`start_again`]), the edited levels
/// gone.
pub(super) fn start_again_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::StartAgain(t)) = app.dialog else {
        return;
    };
    let back = start_again(&t);
    // (Alternating levels go on, on the new speeds.)
    let alt = app.view.settings.p.alt();
    let (mut yes, mut no) = (false, false);
    let modal = dialog::modal(ctx, "start_again").show(ctx, |ui| {
        dialog::begin(ui);
        dialog::title(ui, &format!("{START_AGAIN}?"));
        ui.add_space(4.0);
        let Prog::Custom { start, inc } = back else {
            return;
        };
        dialog::text(
            ui,
            &format!(
                "The levels you changed go, and the speeds start again from {} kmh at level 1, \
                 {} kmh more each level after: set them with Starting speed and Increase per \
                 level. There's no undo.",
                tables::speed_text(start),
                tables::speed_text(inc)
            ),
        );
        dialog::actions(ui, |ui| {
            yes = dialog::button(ui, "Start again", Some(super::RED));
            no = dialog::button(ui, "Cancel", None);
        });
    });
    if yes {
        platform::dispatch(Input::SetTest {
            m: None,
            p: Some(back.with_alt(alt)),
            gps: None,
            beep: None,
        });
        app.test_settings.custom = Some(back);
        app.dialog = None;
    } else if no || modal.should_close() {
        app.dialog = None;
    }
}

/// Auto stop: turn detection (the watch's, or the phone's on a test it runs
/// alone) stops a test after `miss` beeps
/// missed in a row (a stepper: Off, 1 to [`link::MAX_MISS`] late). The
/// choice made, if one was.
fn auto_stop(ui: &mut egui::Ui, set: &TestSettings, watch: &WatchState) -> Option<u8> {
    let miss = set.miss;
    let value = if miss == 0 {
        "Off".to_string()
    } else {
        format!("{miss} late")
    };
    let dir = stepper(
        ui,
        "Auto stop",
        &value,
        ("Stop sooner", miss > 0),
        ("Stop later", miss < link::MAX_MISS),
    );
    let chosen = (dir != 0)
        .then(|| (i32::from(miss) + dir).clamp(0, i32::from(link::MAX_MISS)) as u8)
        .filter(|&n| n != miss);
    let n = match miss {
        1 => "One late".to_string(),
        n => format!("{n} late"),
    };
    let stops = if set.mw {
        "The test isn't stopped: warnings only.".to_string()
    } else if set.mt {
        format!("{n} in the whole test stops it, scored to the last shuttle in time.")
    } else {
        format!("{n} in a row stops the test, scored to the last shuttle in time.")
    };
    let old = if watch.version.is_some() && watch.miss.is_none() {
        " The watch needs Beep Test 0.0.15 for it: update it there."
    } else if watch.version.is_some() && watch.mt.is_none() && (set.mt || set.mw) {
        " The watch needs Beep Test 0.0.17 for warnings only and counting in the whole test: \
         update it there."
    } else {
        ""
    };
    let words = if miss == 0 {
        "Off: a test runs until you stop it.".to_string()
    } else {
        format!(
            "The watch sees you turn at each end (with no watch, the phone does, in a pocket or \
             armband). Late to turn for a beep: two short buzzes. {stops}{old}"
        )
    };
    ui.add(egui::Label::new(RichText::new(words).small().weak()).wrap());
    chosen
}

/// Countdown: the seconds from Start to the test, `cd`, stepped or typed.
/// The choice made, if one was.
fn countdown(ui: &mut egui::Ui, cd: u32, watch: &WatchState) -> Option<u32> {
    use super::heart::{Change, Number};
    let range = (1, link::MAX_COUNTDOWN);
    let next = match super::heart::stepper(
        ui,
        "Countdown",
        Number::whole(COUNTDOWN, Some(cd), "s", range),
        ("Shorter countdown", cd > range.0),
        ("Longer countdown", cd < range.1),
    ) {
        Some(Change::By(d)) => cd.saturating_add_signed(d),
        Some(Change::To(n)) => n,
        None => cd,
    }
    .clamp(range.0, range.1);
    let old = if watch.version.is_none() || watch.cd.is_some() {
        String::new()
    } else if cd > link::OLD_MAX_COUNTDOWN {
        format!(
            " The watch needs Beep Test 0.0.29 for it: until it's updated, a test with the watch \
             counts down {} s at most.",
            link::OLD_MAX_COUNTDOWN
        )
    } else {
        " The watch needs Beep Test 0.0.29 to use it for tests started there: update it there."
            .to_string()
    };
    let words = format!("From Start to the first shuttle, with a tick each second.{old}");
    ui.add(egui::Label::new(RichText::new(words).small().weak()).wrap());
    (next != cd).then_some(next)
}

/// Countdown's box.
pub(crate) const COUNTDOWN: &str = "Countdown, seconds";

/// How many levels a line of [`order_words`] names.
const ORDER_SHOWN: usize = 11;

/// The order alternating levels are run in, for the line under their
/// switch: "Levels 1, 2, 1, 3, 1, 4, 2, 5, 3, 6, 4..."
pub fn order_words(m: u32, p: Prog) -> String {
    let stages = tables::stages(m, p);
    let levels: Vec<String> = stages
        .iter()
        .take(ORDER_SHOWN)
        .map(|s| s.level.to_string())
        .collect();
    let more = if stages.len() > ORDER_SHOWN {
        "..."
    } else {
        "."
    };
    format!("Levels {}{more}", levels.join(", "))
}

/// What a step back's length comes to, for the line under its slider, by
/// the level the first goes back to: "Back at level 1: 4 of its 7
/// shuttles.", "all of its 7 shuttles." or "14 shuttles, its 7 and 7 more." `None` for a test with no steps back (two levels or fewer).
pub fn step_back_words(m: u32, p: Prog) -> Option<String> {
    let s = tables::stages(m, p)
        .into_iter()
        .find(|s| s.back_from.is_some())?;
    let of = tables::shuttles(m, p)[s.level as usize - 1];
    let run = match s.shuttles.cmp(&of) {
        Ordering::Less => format!("{} of its {of} shuttles", s.shuttles),
        Ordering::Equal => format!("all of its {of} shuttles"),
        Ordering::Greater => format!(
            "{} shuttles, its {of} and {} more",
            s.shuttles,
            s.shuttles - of
        ),
    };
    Some(format!("Back at level {}: {run}.", s.level))
}

/// Settings' Alternating levels switch and, while it's on, the order that
/// gives, how many levels back each step back goes (a stepper) and how much
/// of that level it runs (a box and a slider, 5% a step). `p` is the speeds
/// on an `m` metre course, alternating or not, and `last` how they did when
/// they last did; `p` changed, and how the change goes, if it did.
fn alternating(ui: &mut egui::Ui, m: u32, p: Prog, last: Alt) -> Option<(Prog, Sent)> {
    use super::heart::{Change, Number};
    let mut on = p.alt().is_some();
    if toggle::show(ui, &mut on, ALTERNATING).changed() {
        return Some((p.with_alt(on.then_some(last)), Sent::Now));
    }
    let weak = |ui: &mut egui::Ui, words: String| {
        ui.add(egui::Label::new(RichText::new(words).small().weak()).wrap());
    };
    let Some(alt) = p.alt() else {
        weak(
            ui,
            "Steps back to an easier level after each new one.".into(),
        );
        return None;
    };
    weak(ui, order_words(m, p));
    let (mut back, mut pct) = (u32::from(alt.back), u32::from(alt.pct));
    ui.indent("alternating", |ui| {
        let (lo, hi) = (u32::from(Alt::BACK.0), u32::from(Alt::BACK.1));
        match super::heart::stepper(
            ui,
            "Levels back",
            Number::whole(LEVELS_BACK, Some(back), "", (lo, hi)),
            ("Fewer levels back", back > lo),
            ("More levels back", back < hi),
        ) {
            Some(Change::By(d)) => back = back.saturating_add_signed(d),
            Some(Change::To(n)) => back = n,
            None => {}
        }
        back = back.clamp(lo, hi);
        let (lo, hi) = (u32::from(Alt::PCT.0), u32::from(Alt::PCT.1));
        let number = Number::whole(BACK_LENGTH, Some(pct), "%", (lo, hi));
        if let Some(n) = super::heart::number_row(ui, "Step back length", number) {
            pct = n.clamp(lo, hi);
        }
        ui.spacing_mut().slider_width = ui.available_width();
        // (On its own number, a whole step: one typed between two stays
        // until the slider moves.)
        let mut slid = (pct + 2) / 5 * 5;
        slid = slid.max(5);
        let slider = egui::Slider::new(&mut slid, 5..=hi)
            .step_by(5.0)
            .show_value(false);
        let slider = ui.add(slider);
        slider.widget_info(|| egui::WidgetInfo::slider(true, f64::from(pct), BACK_SLIDER));
        if slider.changed() {
            pct = slid;
        }
        if let Some(words) = step_back_words(m, p) {
            weak(ui, words);
        }
    });
    let next = Alt::new(back as u8, pct as u8)?;
    (next != alt).then(|| (p.with_alt(Some(next)), Sent::Held))
}

/// The switch for alternating levels ([`tables::Alt`]).
pub(crate) const ALTERNATING: &str = "Alternating levels";
/// Its boxes and slider.
pub(crate) const LEVELS_BACK: &str = "Levels back, number";
pub(crate) const BACK_LENGTH: &str = "Step back length, %";
pub(crate) const BACK_SLIDER: &str = "Step back length slider";

/// Settings' Treadmill switch and what it does, and while it's on, under
/// it: the Incline stepper (each level's own, or a fixed one), and with
/// each level's own its two options, braking (twice the work) and air
/// resistance, with the body weight it goes by. `tm` is the setting
/// (`link::TM_*`, the fixed incline and the weight); whether it changed,
/// and if so whether by a switch (sent at once) or by the Incline's or
/// Body weight's stepper or box (gathered, as the other steppers' taps).
fn treadmill(ui: &mut egui::Ui, tm: &mut u32, watch: &WatchState) -> Option<Sent> {
    let bit = |tm: u32, b: u32| tm & b != 0;
    let mut on = bit(*tm, link::TM_ON);
    let mut changed = toggle::show(ui, &mut on, "Treadmill").changed();
    let mut stepped = false;
    ui.add(egui::Label::new(RichText::new(treadmill_words(on, watch)).small().weak()).wrap());
    let (mut brake, mut air) = (bit(*tm, link::TM_BRAKE), bit(*tm, link::TM_AIR));
    let mut brake_pct = link::tm_brake_share(*tm);
    let mut fixed = link::tm_fixed(*tm);
    let mut kg_set = None;
    let mut beeps = !bit(*tm, link::TM_QUIET);
    if on {
        ui.indent("treadmill", |ui| {
            // The last fixed incline, for when it's turned back on.
            let last = ui.id().with("last fixed");
            let mut is_fixed = fixed.is_some();
            if toggle::show(ui, &mut is_fixed, FIXED).changed() {
                fixed = if is_fixed {
                    Some(ui.data(|d| d.get_temp::<u32>(last)).unwrap_or(FIRST_FIXED))
                } else {
                    None
                };
                changed = true;
            }
            if let Some(f) = fixed {
                ui.data_mut(|d| d.insert_temp(last, f));
                let incline = super::heart::Number {
                    name: INCLINE,
                    focus: false,
                    value: Some(f),
                    unit: "%",
                    range: (0, link::MAX_FIXED),
                    tenths: true,
                    pad: false,
                    hint: "–",
                };
                let to = match super::heart::stepper(
                    ui,
                    "Incline",
                    incline,
                    ("Less incline", f > 0),
                    ("More incline", f < link::MAX_FIXED),
                ) {
                    Some(super::heart::Change::By(d)) => Some(f.saturating_add_signed(d)),
                    Some(super::heart::Change::To(n)) => Some(n),
                    None => None,
                };
                if let Some(n) = to.map(|n| n.min(link::MAX_FIXED))
                    && n != f
                {
                    fixed = Some(n);
                    stepped = true;
                }
            }
            if fixed.is_none() {
                changed |= toggle::show(ui, &mut brake, BRAKE).changed();
                if brake {
                    let typed = super::heart::number_row(
                        ui,
                        "Braking effort",
                        super::heart::Number::whole(BRAKE_SHARE, Some(brake_pct), "%", (0, 100)),
                    );
                    // 0 stays 0 (braking off, below); the rest in 5% steps.
                    let typed = typed.map(|p| match p {
                        0 => 0,
                        p => link::tm_brake_share(link::with_brake_pct(0, p)),
                    });
                    if let Some(p) = typed
                        && p != brake_pct
                    {
                        brake_pct = p;
                        stepped = true;
                    }
                    ui.spacing_mut().slider_width = ui.available_width();
                    let slider = egui::Slider::new(&mut brake_pct, 0..=100)
                        .step_by(5.0)
                        .show_value(false);
                    let slider = ui.add(slider);
                    slider.widget_info(|| {
                        egui::WidgetInfo::slider(true, f64::from(brake_pct), BRAKE_SLIDER)
                    });
                    if slider.changed() {
                        stepped = true;
                    }
                    // None of the braking: Count braking too goes off, and
                    // comes back on at all of it.
                    if brake_pct == 0 {
                        brake = false;
                        brake_pct = 100;
                        changed = true;
                    }
                }
                changed |= toggle::show(ui, &mut air, AIR).changed();
                if air {
                    let now = link::tm_kg(*tm);
                    let weight = super::heart::Number {
                        name: WEIGHT,
                        focus: false,
                        value: Some(now),
                        unit: "kg",
                        range: link::KG,
                        tenths: false,
                        pad: false,
                        hint: "–",
                    };
                    let to = match super::heart::stepper(
                        ui,
                        "Body weight",
                        weight,
                        ("Lighter", now > link::KG.0),
                        ("Heavier", now < link::KG.1),
                    ) {
                        Some(super::heart::Change::By(d)) => Some(now.saturating_add_signed(d)),
                        Some(super::heart::Change::To(kg)) => Some(kg),
                        None => None,
                    };
                    if let Some(kg) = to.map(|kg| kg.clamp(link::KG.0, link::KG.1))
                        && kg != now
                    {
                        kg_set = Some(kg);
                        stepped = true;
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new("Drag rises with speed, scaled to your weight.")
                                .small()
                                .weak(),
                        )
                        .wrap(),
                    );
                }
            } else {
                ui.add(
                    egui::Label::new(RichText::new("Same at every level.").small().weak()).wrap(),
                );
            }
            changed |= toggle::show(ui, &mut beeps, SHUTTLE_BEEPS).changed();
            ui.add(
                egui::Label::new(
                    RichText::new(if beeps {
                        "A beep or buzz each shuttle."
                    } else {
                        "Only each level's beeps and the targets' bells."
                    })
                    .small()
                    .weak(),
                )
                .wrap(),
            );
        });
    }
    let flag = |v: bool, b: u32| if v { b } else { 0 };
    let kept_kg = *tm % link::TM_QUIET - *tm % link::TM_KG;
    let mut next = link::with_fixed(
        kept_kg
            | flag(on, link::TM_ON)
            | flag(brake, link::TM_BRAKE)
            | flag(air, link::TM_AIR)
            | flag(!beeps, link::TM_QUIET),
        fixed,
    );
    if let Some(kg) = kg_set {
        next = link::with_kg(next, kg);
    }
    *tm = link::with_brake_pct(next, brake_pct);
    if changed {
        Some(Sent::Now)
    } else if stepped {
        Some(Sent::Held)
    } else {
        None
    }
}

/// How a change goes to the engine: at once (a switch, a chip), or
/// gathered for [`HOLD_S`] after the last (a stepper's taps, a box's
/// keys), so the watch gets one `beeptest-set`, not one a tap.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sent {
    Now,
    Held,
}

/// The treadmill's switch for a beep (and the watch's buzz) each shuttle.
pub(crate) const SHUTTLE_BEEPS: &str = "Shuttle beeps";
/// The switch between each level's own incline and a fixed one.
pub(crate) const FIXED: &str = "Fixed incline";
/// The fixed incline's box (tenths of a percent, a step of 0.1%).
pub(crate) const INCLINE: &str = "Incline, %";
/// The fixed incline the switch starts at, tenths of a percent.
const FIRST_FIXED: u32 = 10;

/// The Treadmill options' switches.
pub(crate) const BRAKE: &str = "Count braking too (stopping takes work as well)";
/// The braking's share, under it while it's on.
pub(crate) const BRAKE_SHARE: &str = "Braking effort, %";
/// The slider under it.
pub(crate) const BRAKE_SLIDER: &str = "Braking effort slider";
pub(crate) const AIR: &str = "Count air resistance";
/// The body weight's box.
pub(crate) const WEIGHT: &str = "Body weight, kg";

/// What the Treadmill switch does, under it: with it on, what the test
/// shows and that Auto stop is off; and whether the watch has it.
fn treadmill_words(on: bool, watch: &WatchState) -> String {
    let old = if watch.version.is_some() && watch.tm.is_none() {
        " Needs Beep Test 0.0.16 on the watch."
    } else {
        ""
    };
    if on {
        format!("Each level's incline matches the turns' work. No Auto stop.{old}")
    } else {
        format!("Run on a treadmill, with an incline per level.{old}")
    }
}

/// Whether the watch's app is too old for `set` (a course other than 20 or
/// 15 m, or custom speeds, before the live link; the police test before
/// 0.0.8; a table before 0.0.10), so they stay on the phone.
pub(crate) fn too_old(watch: &WatchState, set: &TestSettings) -> bool {
    watch.version.is_some() && !watch.takes(set.m, set.p)
}

/// Technical settings' part of the test's settings, what changes how a test
/// sounds, shows and is recorded but not the test itself, each in a card
/// under its heading: **Sounds** (Beep on the phone, Say at each new
/// level), **Rings** (Test ring levels, Police role levels on the rings
/// with the bell and the voice at each target, Rounder test buttons), and **Recording** (Record
/// GPS speed on the watch, and whether that isn't on the watch yet).
/// The Sounds row about the notification a test shows while it runs.
pub(crate) const NOTICE: &str = "Notification while a test runs";

/// The "Beep test running" notification (`TestService`, which keeps a test
/// beeping with the screen off): Shown or Hidden, as Android has it (from
/// Android 13 it's hidden until the app may post notifications), and a
/// button: Allow (Android's question the first time, else the app's
/// notification settings) or, shown, Change (those settings).
fn notice_row(ui: &mut egui::Ui) {
    let shown = platform::notice_shown();
    ui.add_space(4.0);
    ui.add(egui::Label::new(NOTICE).wrap());
    chip::row(ui, |ui| {
        let (word, color) = if shown {
            ("Shown", status::green_text(ui))
        } else {
            ("Hidden", status::amber_text(ui))
        };
        ui.label(RichText::new(word).small().color(color));
        let label = if shown { "Change" } else { "Allow" };
        if chip::show(ui, label, chip::Kind::Button).clicked() {
            platform::allow_notice();
        }
    });
    ui.add(
        egui::Label::new(
            RichText::new(
                "A test keeps beeping with the screen off either way. The notification \
                 shows it's running, and opens the app.",
            )
            .small()
            .weak(),
        )
        .wrap(),
    );
}

/// Technical settings' part of them (Start, Sounds, Rings, Recording).
pub(super) fn technical(app: &mut App, ui: &mut egui::Ui) {
    if app.test_settings.let_go(ui) {
        (app.view.settings, app.view.pending) = app.store.test_settings_pending();
    }
    let stored = app.view.settings.clone();
    let pending = app.view.pending;
    super::section(ui, "Start");
    let cd = app.test_settings.draft_cd.unwrap_or(stored.cd);
    let (set_cd, _) = card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        countdown(ui, cd, &app.view.watch)
    });
    if let Some(cd) = set_cd {
        app.test_settings.draft_cd = Some(cd);
        app.test_settings.at = ui.input(|i| i.time);
    }
    let mine = Pending {
        cd: pending.cd,
        ..Pending::default()
    };
    if let Some(what) = pending_words(mine) {
        not_on_watch(ui, &what);
    }
    ui.add_space(12.0);
    let (m, p) = (stored.m, stored.p);
    let mut beep = stored.beep;
    let mut beep_changed = false;
    super::section(ui, "Sounds");
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        beep_changed = toggle::show(ui, &mut beep, "Beep on the phone").changed();
        super::say::rows(ui, &mut app.view.settings.say);
        notice_row(ui);
    });
    ui.add_space(12.0);
    // My best's levels, as the ring shows them (no more than the test has);
    // none with no results yet.
    let best = super::test::my_best(app.view.results.iter().map(|r| &r.entry), m, p)
        .map(|b| b.min(tables::levels(p)));
    let mut ring = None;
    super::section(ui, "Rings");
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ring = ring_row(ui, stored.ring, best);
        let view = &mut app.view.settings;
        super::roles::row(ui, p, &mut view.roles, &mut view.bell, &mut view.say);
        // (Chris, 29 Dec: both shapes look good, so a setting.)
        if toggle::show(ui, &mut view.round, ROUND).changed() {
            platform::dispatch(Input::SetRound(view.round));
        }
        ui.add(
            egui::Label::new(
                RichText::new(
                    "The buttons round the rings have every corner as round as the outer one.",
                )
                .small()
                .weak(),
            )
            .wrap(),
        );
    });
    if beep_changed {
        platform::dispatch(Input::SetTest {
            m: None,
            p: None,
            gps: None,
            beep: Some(beep),
        });
    }
    if let Some(ring) = ring {
        platform::dispatch(Input::SetRing(ring));
        // Shown now, so a quick second tap steps on from it.
        app.view.settings.ring = ring;
    }
    ui.add_space(12.0);
    let mut gps = stored.gps;
    let mut gps_changed = false;
    super::section(ui, "Recording");
    card(ui, |ui| {
        gps_changed = toggle::show(ui, &mut gps, GPS).changed();
        ui.add(
            egui::Label::new(
                RichText::new("The watch logs your speed from GPS through the test.")
                    .small()
                    .weak(),
            )
            .wrap(),
        );
    });
    let mine = Pending {
        gps: pending.gps,
        ..Pending::default()
    };
    if let Some(what) = pending_words(mine) {
        not_on_watch(ui, &what);
    }
    if gps_changed {
        platform::dispatch(Input::SetTest {
            m: None,
            p: None,
            gps: Some(gps),
            beep: None,
        });
    }
}

/// The Test page's buttons' shape, on Technical settings.
pub(crate) const ROUND: &str = "Rounder test buttons";

/// GPS speed's switch, on Technical settings.
pub(crate) const GPS: &str = "Record GPS speed on the watch";

/// `iv` with one more or fewer; `None` when that's out of range, or the
/// session would be over three hours.
pub(crate) fn step_sets(iv: Intervals, dir: i32) -> Option<Intervals> {
    let sets = u8::try_from(i32::from(iv.sets) + dir).ok()?;
    Intervals::new(sets, iv.work, iv.rest)?.with_warm(iv.warm)
}

/// What an interval session `iv` is, under its steppers: "28 min planned.
/// Then it goes on to another each time, until you press Pause."
pub(crate) fn intervals_words(iv: Intervals) -> String {
    let mins = f64::from(iv.planned()) / 60.0;
    format!(
        "{} min planned. Then it goes on to another each time, until you press Pause.",
        mins.round()
    )
}

/// The heart rates it's for, or how to have them.
pub(crate) fn targets_words(iv: Intervals, heart: &Heart) -> String {
    use crate::heart::{HARD, RECOVERY};
    match (heart.hard(), heart.recovery(), heart.max) {
        (Some((lo, hi)), Some(rest), Some(max)) => format!(
            "Hard: {lo} to {hi} bpm, {} to {}% of your maximum ({max}). {}: about {rest} \
             bpm, {RECOVERY}%.",
            HARD.0,
            HARD.1,
            if iv.warm > 0 {
                "Warm-up and recovery"
            } else {
                "Recovery"
            }
        ),
        _ => "Set your maximum heart rate under Heart rate below for a target to aim for.".into(),
    }
}

/// What Interval training's part of the card was asked ([`intervals`]).
#[derive(Default)]
struct Asked {
    /// More or fewer of them.
    sets: Option<Intervals>,
    /// A time to pick.
    time: Option<Part>,
    /// Spoken prompts on or off.
    coached: bool,
}

/// Interval training's part of the card, while it's on: how many of `iv`
/// (a stepper), its times, each a button that opens the pop-up to pick it
/// (`ui/time_picker.rs`), and Spoken prompts (`coach`).
fn intervals(ui: &mut egui::Ui, iv: Intervals, heart: &Heart, coach: &mut bool) -> Asked {
    let weak = |ui: &mut egui::Ui, words: &str| {
        ui.add(egui::Label::new(RichText::new(words).small().weak()).wrap());
    };
    let mut asked = Asked::default();
    let mut time = |ui: &mut egui::Ui, part: Part| {
        let value = match part.of(iv) {
            0 => "Off".to_string(),
            s => super::duration(f64::from(s)),
        };
        if time_row(ui, part.label(), &value) {
            asked.time = Some(part);
        }
    };
    time(ui, Part::Warm);
    let (less, more) = (step_sets(iv, -1), step_sets(iv, 1));
    match stepper(
        ui,
        SETS,
        &iv.sets.to_string(),
        ("Fewer intervals", less.is_some()),
        ("More intervals", more.is_some()),
    ) {
        0 => {}
        dir => asked.sets = if dir < 0 { less } else { more },
    }
    time(ui, Part::Work);
    time(ui, Part::Rest);
    weak(ui, &intervals_words(iv));
    weak(ui, &targets_words(iv, heart));
    ui.add_space(2.0);
    asked.coached = toggle::show(ui, coach, COACH).changed();
    weak(
        ui,
        "Each part as it starts, and in a hard part, after its first 2 minutes, when to go \
         faster or ease off.",
    );
    asked
}

/// How the test set (`set`, and what of it is `pending`) stands with the
/// watch: its app too old for it, with the update, or not on it yet.
fn on_watch(ui: &mut egui::Ui, watch: &WatchState, set: &TestSettings, pending: Pending) {
    let (m, p, alt) = (set.m, set.p.base(), set.p.alt());
    if too_old(watch, set) {
        ui.add(
            egui::Label::new(
                RichText::new(if p.intervals().is_some() {
                    "Interval training needs Beep Test 0.0.37 on the watch: update it to run it \
                     there. Until then it's the phone's alone, with no heart rate."
                } else if alt.is_some() && watch.alt > 0 && watch.takes(m, p) {
                    "Step backs longer than a level need Beep Test 0.0.32 on the watch: \
                     update it to run them there. Until then they're the phone's alone."
                } else if alt.is_some() && watch.takes(m, p) {
                    "Alternating levels need Beep Test 0.0.27 on the watch: update it to \
                     run them there. Until then they're the phone's alone."
                } else if p == Prog::POLICE_DOC {
                    "The watch's Beep Test is too old for the police test's printed times: \
                     update it to run them there. Until then they're the phone's alone."
                } else if p.is_police() {
                    "The watch's Beep Test is too old for the UK police test: update it to \
                     run it there. Until then it's the phone's alone."
                } else if p.is_table() && watch.takes(m, Prog::STANDARD) {
                    "The watch's Beep Test is too old for a table of your own: update it to \
                     run it there. Until then it's the phone's alone."
                } else {
                    "The watch's Beep Test is too old for this distance or these speeds: \
                     update it to run them there. Until then they're the phone's alone."
                })
                .small()
                .color(status::amber_text(ui)),
            )
            .wrap(),
        );
        super::watch::update_offer(ui, watch, false);
    } else if let Some(what) = pending_words(Pending {
        // (Technical settings' own, said there.)
        gps: false,
        cd: false,
        ..pending
    }) {
        not_on_watch(ui, &what);
    }
    ui.add(
        egui::Label::new(
            RichText::new(
                "The phone's tests and the watch's run on these. A change made on the \
                 watch shows here too.",
            )
            .small()
            .weak(),
        )
        .wrap(),
    );
}

/// Draws the section (its heading is the page's).
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let now = ui.input(|i| i.time);
    if app.test_settings.let_go(ui) {
        // What it saved, now, rather than the last frame's.
        (app.view.settings, app.view.pending) = app.store.test_settings_pending();
    }
    let stored = app.view.settings.clone();
    let pending = app.view.pending;
    let st = &mut app.test_settings;
    let m = st.draft_m.unwrap_or(stored.m);
    let whole = st.shown(&stored);
    // The speeds on their own, and how they alternate levels.
    // (Interval training's: those it took the place of.)
    let p = whole.base();
    let alt = match whole.intervals() {
        Some(_) => stored.speeds.alt(),
        None => whole.alt(),
    };
    if !tables::COURSES.contains(&m) {
        st.other_m = Some(m);
    }
    if let Some(own) = [p, stored.speeds.base()].into_iter().find(|p| p.is_own()) {
        st.custom = Some(own);
    }
    let mut set_m = None;
    let mut set_p = None;
    let mut set_whole = None;
    let mut tm = st.draft_tm.unwrap_or(stored.tm);
    let mut tm_changed = None;
    // Auto stop as stepped, before it goes.
    let shown = TestSettings {
        miss: st.draft_miss.unwrap_or(stored.miss),
        tm,
        ..stored.clone()
    };
    let mut set_miss = None;
    let (mut mt, mut mw) = (stored.mt, stored.mw);
    let mut late_changed = false;
    let watch = app.view.watch.clone();
    let mut show_levels = false;
    let mut ask_start_again = None;
    let mut pick_time = None;
    let heart = app.view.heart;
    let mut say = stored.say;
    let mut say_changed = false;
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        // Mode: the presets in order of speed, Custom, then intervals.
        let presets: Vec<u32> = chip_presets().collect();
        let mut chips: Vec<Choice> = speeds_chips()
            .into_iter()
            .zip(&presets)
            .map(|(text, &i)| Choice {
                text,
                on: p == Prog::Preset(i) || (i == tables::POLICE && p.is_police()),
            })
            .collect();
        chips.push(Choice {
            text: "Custom".into(),
            on: p.is_own(),
        });
        chips.push(Choice {
            text: INTERVALS.into(),
            on: p.intervals().is_some(),
        });
        match chip::choices(ui, MODE, &chips) {
            // (The police chip keeps the timing chosen.)
            Some(i) if i < presets.len() && !(presets[i] == tables::POLICE && p.is_police()) => {
                set_p = Prog::preset(presets[i])
            }
            Some(i) if i < presets.len() => {}
            Some(i) if i > presets.len() => {
                set_whole = p
                    .intervals()
                    .is_none()
                    .then_some(Prog::Intervals(stored.iv));
            }
            Some(_) if !p.is_own() => {
                set_p = st
                    .custom
                    .or_else(|| Prog::custom(CUSTOM_FIRST.0, CUSTOM_FIRST.1));
            }
            _ => {}
        }
        if let Some(iv) = whole.intervals() {
            let asked = intervals(ui, iv, &heart, &mut say.coach);
            say_changed = asked.coached;
            pick_time = asked.time.map(|part| TimeEdit::new(part, iv));
            if let Some(next) = asked.sets {
                st.draft_p = Some(Prog::Intervals(next));
                st.at = now;
            }
            let set = TestSettings {
                m,
                p: whole,
                ..stored
            };
            return on_watch(ui, &watch, &set, pending);
        }
        if p.is_police() {
            let mut printed = p == Prog::POLICE_DOC;
            if toggle::show(ui, &mut printed, PRINTED).changed() {
                set_p = Some(if printed {
                    Prog::POLICE_DOC
                } else {
                    Prog::POLICE
                });
            }
        }
        if let Prog::Custom { start, inc } = p {
            let dir = stepper(
                ui,
                "Starting speed",
                &format!("{} kmh", tables::speed_text(start)),
                ("Slower start", start > START.0),
                ("Faster start", start < START.1),
            );
            if dir != 0 {
                let next = Prog::custom(step(start, dir, START), inc);
                st.draft_p = next.map(|p| p.with_alt(alt)).or(st.draft_p);
                st.at = now;
            }
            let dir = stepper(
                ui,
                "Increase per level",
                &format!("{} kmh", tables::speed_text(inc)),
                ("Smaller increase", inc > INC.0),
                ("Bigger increase", inc < INC.1),
            );
            if dir != 0 {
                let next = Prog::custom(start, step(inc, dir, INC));
                st.draft_p = next.map(|p| p.with_alt(alt)).or(st.draft_p);
                st.at = now;
            }
        }
        // A table of the user's own: the steppers would mean nothing.
        if let Prog::Table(t) = p {
            // Outlined as a chip, its words wrapping on a small phone with
            // large text.
            let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
            let button = egui::Button::new(RichText::new(START_AGAIN).color(super::ACCENT))
                .wrap_mode(egui::TextWrapMode::Wrap)
                .fill(egui::Color32::TRANSPARENT)
                .stroke(egui::Stroke::new(1.0_f32, stroke.color))
                .corner_radius(20)
                .min_size(Vec2::new(0.0, 40.0));
            let clicked = ui
                .scope(|ui| {
                    ui.spacing_mut().button_padding = Vec2::new(16.0, 8.0);
                    ui.add(button).clicked()
                })
                .inner;
            if clicked {
                ask_start_again = Some(t);
            }
        }
        // What that gives, in a line, and every level behind the button.
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let words = RichText::new(levels::summary(m, whole)).small().weak();
            show_levels = levels::line_with_button(ui, words);
            if p.is_police() {
                ui.add(
                    egui::Label::new(RichText::new(levels::police_standard(whole)).small().weak())
                        .wrap(),
                );
            }
        });
        ui.add_space(2.0);
        // Distance: fixed with the police test.
        let other = !tables::COURSES.contains(&m) && !p.is_police();
        let mut chips: Vec<Choice> = tables::COURSES
            .iter()
            .map(|&c| Choice {
                text: format!("{c} m"),
                on: m == c,
            })
            .collect();
        chips.push(Choice {
            text: "Other".into(),
            on: other,
        });
        if p.is_police() {
            fixed_distance(ui);
        } else {
            match chip::choices(ui, "Distance", &chips) {
                Some(i) if i < tables::COURSES.len() => set_m = Some(tables::COURSES[i]),
                Some(_) if !other => set_m = Some(st.other_m.unwrap_or(OTHER_FIRST)),
                _ => {}
            }
        }
        if other {
            let (lo, hi) = OTHER_COURSE;
            let dir = stepper(
                ui,
                "Other distance",
                &format!("{m} m"),
                ("Shorter", m > lo),
                ("Longer", m < hi),
            );
            // A course past the stepper's range (set before) only comes
            // back into it.
            let next = (i64::from(m) + i64::from(dir)).clamp(i64::from(lo), i64::from(hi)) as u32;
            if dir != 0 && next != m {
                st.draft_m = Some(next);
                st.at = now;
            }
        }
        ui.add_space(2.0);
        match alternating(ui, tables::course_for(m, p), whole, stored.alt) {
            Some((p, Sent::Now)) => set_whole = Some(p),
            Some((p, Sent::Held)) => {
                st.draft_p = Some(p);
                st.at = now;
            }
            None => {}
        }
        ui.add_space(2.0);
        tm_changed = treadmill(ui, &mut tm, &watch);
        // No turns on a treadmill: nothing for Auto stop to see.
        if !shown.treadmill() {
            set_miss = auto_stop(ui, &shown, &watch);
            if shown.miss > 0 {
                late_changed |=
                    toggle::show(ui, &mut mw, "Warn only: never stop the test").changed();
                // With warnings only too: it's what the late beeps shown
                // count.
                late_changed |=
                    toggle::show(ui, &mut mt, "Count late beeps in the whole test").changed();
            }
        }
        let set = TestSettings {
            m,
            p: whole,
            ..stored
        };
        on_watch(ui, &watch, &set, pending);
    });
    // (Other speeds go on alternating levels.)
    let mut set_p = set_p.map(|p: Prog| p.with_alt(alt)).or(set_whole);
    if set_m.is_some() || set_p.is_some() {
        // A chip replaces what the steppers gathered for its own setting;
        // the other's goes with it, now.
        set_m = set_m.or(st.draft_m.take());
        set_p = set_p.or(st.draft_p.take());
        st.draft_m = None;
        st.draft_p = None;
    }
    if set_m.is_some() || set_p.is_some() {
        platform::dispatch(Input::SetTest {
            m: set_m,
            p: set_p,
            gps: None,
            beep: None,
        });
    }
    if say_changed {
        platform::dispatch(Input::SetSay(say));
        // Shown now, so a quick second tap flips it back.
        app.view.settings.say = say;
    }
    match tm_changed {
        Some(Sent::Now) => {
            app.test_settings.draft_tm = None;
            platform::dispatch(Input::SetTreadmill(tm));
            // Shown now, as Auto stop is.
            app.view.settings.tm = tm;
        }
        Some(Sent::Held) => {
            app.test_settings.draft_tm = Some(tm);
            app.test_settings.at = now;
        }
        None => {}
    }
    if late_changed {
        platform::dispatch(Input::SetLate { mt, mw });
        // Shown now, as Auto stop is.
        (app.view.settings.mt, app.view.settings.mw) = (mt, mw);
    }
    if let Some(miss) = set_miss {
        // Gathered as the other steppers' taps, and shown meanwhile.
        app.test_settings.draft_miss = Some(miss);
        app.test_settings.at = now;
    }
    if show_levels {
        if p.is_own() {
            // What the steppers gathered goes first: the levels are of it.
            app.test_settings.flush();
            app.edit_levels(m, whole);
        } else {
            app.show_levels(m, whole);
        }
    }
    if let Some(t) = ask_start_again {
        app.dialog = Some(Dialog::StartAgain(t));
    }
    if let Some(edit) = pick_time {
        app.dialog = Some(Dialog::Time(edit));
    }
}

/// Test ring levels: a My best switch (`best` levels), and with it
/// off a number, 1 to 21, to step or type, and a word on what it is. The
/// new setting, when it changed.
fn ring_row(ui: &mut egui::Ui, ring: RingLevels, best: Option<u32>) -> Option<RingLevels> {
    // The last number, for when My best is turned back off.
    let last = ui.id().with("last ring levels");
    let mut mine = ring == RingLevels::Best;
    let mut next = ring;
    let best = match best {
        Some(b) => format!("level {b}"),
        // The ring shows the first ten until there's one.
        None => "no results yet".to_string(),
    };
    if toggle::show(ui, &mut mine, format!("{MY_BEST} ({best})")).changed() {
        next = if mine {
            RingLevels::Best
        } else {
            RingLevels::Levels(
                ui.data(|d| d.get_temp::<u32>(last))
                    .unwrap_or(RingLevels::DEFAULT),
            )
        };
    }
    if let RingLevels::Levels(n) = next {
        ui.data_mut(|d| d.insert_temp(last, n));
        let levels = super::heart::Number::whole(RING_BOX, Some(n), "", (1, RingLevels::MAX));
        match super::heart::stepper(
            ui,
            RING,
            levels,
            ("Fewer levels", n > 1),
            ("More levels", n < RingLevels::MAX),
        ) {
            Some(super::heart::Change::By(d)) => {
                next = RingLevels::Levels(n.saturating_add_signed(d).clamp(1, RingLevels::MAX));
            }
            Some(super::heart::Change::To(t)) => {
                next = RingLevels::Levels(t.clamp(1, RingLevels::MAX));
            }
            None => {}
        }
    }
    ui.add(egui::Label::new(RichText::new("Grows as you pass it.").small().weak()).wrap());
    (next != ring).then_some(next)
}

/// Test ring levels's row, its box, and its My best switch.
pub(crate) const RING: &str = "Test ring levels";
pub(crate) const RING_BOX: &str = "Levels shown";
pub(crate) const MY_BEST: &str = "Test ring to my best";

/// Distance while the police test is chosen: 15 m, not a choice, and why.
fn fixed_distance(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.set_min_height(44.0);
        ui.label("Distance");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            chip::tinted(
                ui,
                &format!("{} m", tables::POLICE_COURSE),
                chip::Kind::Label,
                super::ACCENT,
            );
        });
    });
    ui.add(
        egui::Label::new(
            RichText::new(
                "The UK police test is always run on 15 m. Choose another Mode to change it.",
            )
            .small()
            .weak(),
        )
        .wrap(),
    );
}

/// Says, in amber, that the settings `what` names are still to go to the
/// watch.
fn not_on_watch(ui: &mut egui::Ui, what: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(format!(
                "{what}: not on the watch yet. They go to it when it's connected."
            ))
            .small()
            .color(status::amber_text(ui)),
        )
        .wrap(),
    );
}

/// A stepper's row: `label` on the left, then "−", the value and "+" (each
/// button named for TalkBack and the tests, and on only while it can go
/// that way). Under the label when they don't fit beside it. -1, 0 or 1.
fn stepper(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    (less, can_less): (&str, bool),
    (more, can_more): (&str, bool),
) -> i32 {
    const TALL: f32 = 40.0;
    let (value_w, controls) = (value_width(ui, value), controls_width(ui, value));
    let beside = super::body_width(ui, label) + ui.spacing().item_spacing.x + controls
        <= ui.available_width();
    let mut dir = 0;
    let mut add = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if round_button(ui, "−", less, can_less, TALL) {
            dir = -1;
        }
        ui.allocate_ui_with_layout(
            Vec2::new(value_w, TALL),
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| ui.label(RichText::new(value).strong()),
        );
        if round_button(ui, "+", more, can_more, TALL) {
            dir = 1;
        }
    };
    if beside {
        ui.horizontal(|ui| {
            ui.set_min_height(TALL);
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Right to left: drawn from the "+" back.
                ui.allocate_ui_with_layout(
                    Vec2::new(controls, TALL),
                    egui::Layout::left_to_right(egui::Align::Center),
                    &mut add,
                );
            });
        });
    } else {
        ui.label(label);
        ui.horizontal(|ui| {
            ui.set_min_height(TALL);
            add(ui);
        });
    }
    dir
}

/// A time's row: `label` on the left and `value` on a button as wide as a
/// [`stepper`]'s controls, in line with them (under the label when they
/// don't fit beside it). Whether it was tapped.
fn time_row(ui: &mut egui::Ui, label: &str, value: &str) -> bool {
    const TALL: f32 = 40.0;
    let wide = controls_width(ui, value);
    let beside =
        super::body_width(ui, label) + ui.spacing().item_spacing.x + wide <= ui.available_width();
    let button = |ui: &mut egui::Ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(wide, TALL), Sense::click());
        response.widget_info(|| {
            let name = format!("{label}, {value}");
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name)
        });
        let pressed = response.hovered() || response.is_pointer_button_down_on();
        ui.painter().rect(
            rect.shrink(0.5),
            TALL / 2.0,
            super::ACCENT.gamma_multiply(if pressed { 0.15 } else { 0.0 }),
            egui::Stroke::new(1.5_f32, super::ACCENT),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            value,
            egui::TextStyle::Body.resolve(ui.style()),
            ui.visuals().strong_text_color(),
        );
        response.clicked()
    };
    if beside {
        ui.horizontal(|ui| {
            ui.set_min_height(TALL);
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), button)
                .inner
        })
        .inner
    } else {
        ui.label(label);
        button(ui)
    }
}

/// How wide a [`stepper`]'s "−", `value` and "+" are.
fn controls_width(ui: &egui::Ui, value: &str) -> f32 {
    2.0 * 40.0 + value_width(ui, value) + 2.0 * 6.0
}

/// The value's room: its longest ("100 m", "14.0 km/h"), so the buttons
/// don't move as it changes.
fn value_width(ui: &egui::Ui, value: &str) -> f32 {
    let width = |t: &str| super::body_width(ui, t);
    width("00.00 kmh").max(width(value)) + 8.0
}

/// A round outlined button `size` across with `text` ("−", "+") in it,
/// named `name`.
pub(super) fn round_button(
    ui: &mut egui::Ui,
    text: &str,
    name: &str,
    enabled: bool,
    size: f32,
) -> bool {
    const SIZE: f32 = 40.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
    let visuals = ui.visuals();
    let color = if enabled {
        super::ACCENT
    } else {
        visuals.weak_text_color().gamma_multiply(0.5)
    };
    let painter = ui.painter();
    if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
        painter.circle_filled(
            rect.center(),
            size / 2.0,
            super::ACCENT.gamma_multiply(0.15),
        );
    }
    painter.circle_stroke(
        rect.center(),
        size / 2.0 - 1.0,
        egui::Stroke::new(1.5_f32 * size / SIZE, color),
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(24.0 * size / SIZE),
        color,
    );
    enabled && response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_step_within_three_hours() {
        let of = |sets, work, rest| Intervals::new(sets, work, rest);
        let iv = of(4, 240, 180).unwrap();
        assert_eq!(step_sets(iv, 1), of(5, 240, 180));
        // The warm-up stays.
        let warm = |iv: Intervals| iv.with_warm(600);
        assert_eq!(
            step_sets(warm(iv).unwrap(), -1),
            of(3, 240, 180).and_then(warm)
        );
        assert_eq!(step_sets(of(1, 30, 30).unwrap(), -1), None);
        assert_eq!(step_sets(of(20, 30, 30).unwrap(), 1), None);
        assert_eq!(step_sets(of(6, 1200, 600).unwrap(), 1), None);
    }

    #[test]
    fn the_steppers_go_a_whole_step_and_stay_in_range() {
        assert_eq!(step(8.5, 1, START), 9.0);
        assert_eq!(step(8.5, -1, START), 8.0);
        // Off the grid (set on the watch, or by a preset): to the next step.
        assert_eq!(step(8.25, 1, START), 8.5);
        assert_eq!(step(8.25, -1, START), 8.0);
        assert_eq!(step(14.0, 1, START), 14.0);
        assert_eq!(step(4.0, -1, START), 4.0);
        assert_eq!(step(0.0, 1, INC), 0.25);
        assert_eq!(step(0.25, -1, INC), 0.0);
        assert_eq!(step(2.0, 1, INC), 2.0);
        // A value from outside the range comes back into it.
        assert_eq!(step(25.0, -1, START), 14.0);
    }

    #[test]
    fn the_speeds_chips_are_in_order_of_speed() {
        assert_eq!(
            speeds_chips(),
            ["8, 9", "8, 8.5", "8.5, 9", "8.5, 9.5", POLICE_CHIP]
        );
    }

    #[test]
    fn what_isnt_on_the_watch_yet_is_named() {
        let none = Pending::default();
        assert_eq!(pending_words(none), None);
        let m = Pending { m: true, ..none };
        assert_eq!(pending_words(m).unwrap(), "The distance");
        let all = Pending {
            late: false,
            cd: false,
            m: true,
            p: true,
            gps: true,
            miss: true,
            tm: false,
        };
        assert_eq!(
            pending_words(all).unwrap(),
            "The distance, mode, GPS setting and Auto stop"
        );
        let tm = Pending { tm: true, ..none };
        assert_eq!(pending_words(tm).unwrap(), "The Treadmill setting");
        let miss = Pending { miss: true, ..none };
        assert_eq!(pending_words(miss).unwrap(), "The Auto stop");
    }

    #[test]
    fn only_an_old_watch_app_is_too_old() {
        let old = WatchState {
            version: Some("0.0.6".into()),
            live: false,
            ..WatchState::default()
        };
        let other = TestSettings {
            m: 18,
            ..TestSettings::default()
        };
        assert!(too_old(&old, &other));
        assert!(!too_old(&old, &TestSettings::default()));
        let custom = TestSettings {
            p: Prog::custom(9.0, 0.5).unwrap(),
            ..TestSettings::default()
        };
        assert!(too_old(&old, &custom));
        let new = WatchState {
            live: true,
            ..old.clone()
        };
        assert!(!too_old(&new, &other));
        // A watch never heard from: not known to be too old.
        assert!(!too_old(&WatchState::default(), &other));
        // The police test: 0.0.8's (police), not 0.0.7's.
        let police = TestSettings {
            m: 15,
            p: Prog::POLICE,
            ..TestSettings::default()
        };
        assert!(too_old(&old, &police));
        assert!(
            too_old(&new, &police),
            "0.0.7 has the live link, not the police test"
        );
        let newer = WatchState {
            presets: 4,
            ..new.clone()
        };
        assert!(!too_old(&newer, &police));
        assert!(!too_old(&newer, &other));
        // 8.5, 9.0, 9.5...: 0.0.9's (presets 5), not the police build's.
        let p4 = TestSettings {
            p: Prog::Preset(4),
            ..TestSettings::default()
        };
        assert!(too_old(&old, &p4) && too_old(&new, &p4) && too_old(&newer, &p4));
        let newest = WatchState {
            presets: 5,
            ..newer.clone()
        };
        assert!(!too_old(&newest, &p4) && !too_old(&newest, &police));
    }
}
