//! Settings' "Beep test" section: the one place the test's settings are
//! set, for the phone's tests and the watch's alike
//! (`crate::store::TestSettings`, changed with `Input::SetTest`; the sync
//! engine sends the watch's part with `beeptest-set` and keeps it pending
//! until the watch's `state` says it has it).
//!
//! - **Distance**: 20 m, 15 m, or Other, with a stepper ([`OTHER_COURSE`],
//!   1 m a step).
//! - **Speeds**: the watch's presets ("8, 9" is the standard test), or
//!   Custom with two steppers, **Starting speed** ([`START`]) and
//!   **Increase per level** ([`INC`]). Under them, what that gives: the
//!   first levels' speeds and shuttles on the course, and how long the
//!   whole test is.
//! - **Record GPS speed** (the watch's) and **Beep on the phone**.
//!
//! A stepper's taps are gathered for [`HOLD_S`] after the last before
//! they're dispatched (or when the page is left), so ten taps send the
//! watch one `beeptest-set`, not ten. What isn't on the watch yet says so;
//! a course other than 20 or 15 m, or custom speeds, with a watch whose app
//! is too old for them (its `state` has no `live`) says that, with the
//! update button, and the engine doesn't send them.

use super::chip::{self, Choice};
use super::status;
use super::{App, card, toggle};
use crate::platform;
use crate::store::{Pending, TestSettings, WatchState};
use crate::sync::Input;
use crate::tables::{self, Prog};
use egui::{RichText, Sense, Vec2};

/// The Other distance's stepper, metres.
pub const OTHER_COURSE: (u32, u32) = (5, 50);
/// Custom speeds' steppers: from, to and the step, km/h.
pub const START: (f64, f64, f64) = (4.0, 14.0, 0.5);
pub const INC: (f64, f64, f64) = (0.0, 2.0, 0.25);
/// How long after a stepper's last tap the change goes, s.
pub const HOLD_S: f64 = 0.7;
/// Other's course, and Custom's speeds, when none was chosen before.
const OTHER_FIRST: u32 = 25;
const CUSTOM_FIRST: (f64, f64) = (8.5, 0.25);

/// The section's own state: stepper taps not yet dispatched, and the last
/// other course and custom speeds, offered again by Other and Custom.
#[derive(Debug, Default)]
pub(crate) struct State {
    draft_m: Option<u32>,
    draft_p: Option<Prog>,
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
    }

    fn held(&self) -> bool {
        self.draft_m.is_some() || self.draft_p.is_some()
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

/// The first levels of `p` on an `m` m course: "Level 1: 8.5 km/h, 8
/// shuttles", the next two, and the whole test's length.
pub(crate) fn preview(m: u32, p: Prog) -> Vec<String> {
    let tab = tables::shuttles(m, p);
    let mut lines: Vec<String> = (1..=3)
        .map(|l| {
            format!(
                "Level {l}: {} km/h, {} shuttles",
                tables::speed_text(tables::speed(l, p)),
                tab[l as usize - 1]
            )
        })
        .collect();
    let last = tables::LEVELS;
    lines.push(format!(
        "... Level {last}: {} km/h. All {last} levels: {} min.",
        tables::speed_text(tables::speed(last, p)),
        (tables::test_length(m, p) / 60.0).round()
    ));
    lines
}

/// What isn't on the watch yet, for the line that says so: "The distance
/// and speeds", or `None` when everything is.
pub(crate) fn pending_words(p: Pending) -> Option<String> {
    let names: Vec<&str> = [(p.m, "distance"), (p.p, "speeds"), (p.gps, "GPS setting")]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
    let list = match names.as_slice() {
        [] => return None,
        [a] => (*a).to_string(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        _ => unreachable!(),
    };
    Some(format!("The {list}"))
}

/// Whether the watch's app is too old for `set` (a course other than 20 or
/// 15 m, or custom speeds), so they stay on the phone.
pub(crate) fn too_old(watch: &WatchState, set: &TestSettings) -> bool {
    watch.version.is_some() && !watch.live && !tables::is_classic(set.m, set.p)
}

/// Draws the section (its heading is the page's).
pub(super) fn show(app: &mut App, ui: &mut egui::Ui) {
    let now = ui.input(|i| i.time);
    if app.test_settings.held() {
        if now - app.test_settings.at >= HOLD_S {
            app.test_settings.flush();
            // What it saved, now, rather than the last frame's.
            (app.view.settings, app.view.pending) = app.store.test_settings_pending();
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
    let stored = app.view.settings;
    let pending = app.view.pending;
    let st = &mut app.test_settings;
    let m = st.draft_m.unwrap_or(stored.m);
    let p = st.draft_p.unwrap_or(stored.p);
    if !tables::COURSES.contains(&m) {
        st.other_m = Some(m);
    }
    if p.is_custom() {
        st.custom = Some(p);
    }
    let mut set_m = None;
    let mut set_p = None;
    let mut gps = stored.gps;
    let mut beep = stored.beep;
    let (mut gps_changed, mut beep_changed) = (false, false);
    let watch = app.view.watch.clone();
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        // Distance.
        let other = !tables::COURSES.contains(&m);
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
        match chip::choices(ui, "Distance", &chips) {
            Some(i) if i < tables::COURSES.len() => set_m = Some(tables::COURSES[i]),
            Some(_) if !other => set_m = Some(st.other_m.unwrap_or(OTHER_FIRST)),
            _ => {}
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
        // Speeds.
        let mut chips: Vec<Choice> = (0..tables::PROGRESSIONS.len() as u32)
            .map(Prog::Preset)
            .map(|choice| Choice {
                text: choice.short(),
                on: p == choice,
            })
            .collect();
        chips.push(Choice {
            text: "Custom".into(),
            on: p.is_custom(),
        });
        match chip::choices(ui, "Speeds", &chips) {
            Some(i) if i < tables::PROGRESSIONS.len() => set_p = Prog::preset(i as u32),
            Some(_) if !p.is_custom() => {
                set_p = st
                    .custom
                    .or_else(|| Prog::custom(CUSTOM_FIRST.0, CUSTOM_FIRST.1));
            }
            _ => {}
        }
        if let Prog::Custom { start, inc } = p {
            let dir = stepper(
                ui,
                "Starting speed",
                &format!("{} km/h", tables::speed_text(start)),
                ("Slower start", start > START.0),
                ("Faster start", start < START.1),
            );
            if dir != 0 {
                st.draft_p = Prog::custom(step(start, dir, START), inc).or(st.draft_p);
                st.at = now;
            }
            let dir = stepper(
                ui,
                "Increase per level",
                &format!("{} km/h", tables::speed_text(inc)),
                ("Smaller increase", inc > INC.0),
                ("Bigger increase", inc < INC.1),
            );
            if dir != 0 {
                st.draft_p = Prog::custom(start, step(inc, dir, INC)).or(st.draft_p);
                st.at = now;
            }
        }
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for line in preview(m, p) {
                ui.label(RichText::new(line).small().weak());
            }
        });
        ui.add_space(2.0);
        gps_changed = toggle::show(ui, &mut gps, "Record GPS speed on the watch").changed();
        beep_changed = toggle::show(ui, &mut beep, "Beep on the phone").changed();
        // How it stands with the watch.
        let set = TestSettings { m, p, ..stored };
        if too_old(&watch, &set) {
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "The watch's Beep Test is too old for this distance or these speeds: \
                         update it to run them there. Until then they're the phone's alone.",
                    )
                    .small()
                    .color(status::amber_text(ui)),
                )
                .wrap(),
            );
            super::watch::update_offer(ui, &watch, false);
        } else if let Some(what) = pending_words(pending) {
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
    });
    if set_m.is_some() || set_p.is_some() {
        // A chip replaces what the steppers gathered for its own setting;
        // the other's goes with it, now.
        set_m = set_m.or(st.draft_m.take());
        set_p = set_p.or(st.draft_p.take());
        st.draft_m = None;
        st.draft_p = None;
    }
    let gps = gps_changed.then_some(gps);
    let beep = beep_changed.then_some(beep);
    if set_m.is_some() || set_p.is_some() || gps.is_some() || beep.is_some() {
        platform::dispatch(Input::SetTest {
            m: set_m,
            p: set_p,
            gps,
            beep,
        });
    }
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
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = |t: &str| {
        ui.painter()
            .layout_no_wrap(t.to_owned(), font.clone(), egui::Color32::PLACEHOLDER)
            .size()
            .x
    };
    // The value's room: its longest ("100 m", "14.0 km/h"), so the
    // buttons don't move as it changes.
    let value_w = width("00.00 km/h").max(width(value)) + 8.0;
    let controls = TALL + value_w + TALL + 2.0 * 6.0;
    let beside = width(label) + ui.spacing().item_spacing.x + controls <= ui.available_width();
    let mut dir = 0;
    let mut add = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if round_button(ui, "−", less, can_less) {
            dir = -1;
        }
        ui.allocate_ui_with_layout(
            Vec2::new(value_w, TALL),
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| ui.label(RichText::new(value).strong()),
        );
        if round_button(ui, "+", more, can_more) {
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

/// A round outlined button with `text` ("−", "+") in it, named `name`.
fn round_button(ui: &mut egui::Ui, text: &str, name: &str, enabled: bool) -> bool {
    const SIZE: f32 = 40.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(SIZE), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, name));
    let visuals = ui.visuals();
    let color = if enabled {
        super::ACCENT
    } else {
        visuals.weak_text_color().gamma_multiply(0.5)
    };
    let painter = ui.painter();
    if enabled && response.hovered() {
        painter.circle_filled(
            rect.center(),
            SIZE / 2.0,
            super::ACCENT.gamma_multiply(0.15),
        );
    }
    painter.circle_stroke(
        rect.center(),
        SIZE / 2.0 - 1.0,
        egui::Stroke::new(1.5_f32, color),
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(24.0),
        color,
    );
    enabled && response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_preview_says_the_first_levels_and_the_length() {
        let p = Prog::custom(8.5, 0.25).unwrap();
        let lines = preview(20, p);
        assert_eq!(lines[0], "Level 1: 8.5 km/h, 8 shuttles");
        assert_eq!(lines[1], "Level 2: 8.75 km/h, 8 shuttles");
        assert!(lines[3].starts_with("... Level 21: 13.5 km/h. All 21 levels: "));
        // The standard test on 20 m: the published table.
        assert_eq!(
            preview(20, Prog::STANDARD)[0],
            "Level 1: 8.0 km/h, 7 shuttles"
        );
    }

    #[test]
    fn what_isnt_on_the_watch_yet_is_named() {
        let none = Pending::default();
        assert_eq!(pending_words(none), None);
        let m = Pending { m: true, ..none };
        assert_eq!(pending_words(m).unwrap(), "The distance");
        let all = Pending {
            m: true,
            p: true,
            gps: true,
        };
        assert_eq!(
            pending_words(all).unwrap(),
            "The distance, speeds and GPS setting"
        );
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
    }
}
