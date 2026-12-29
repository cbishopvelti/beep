//! Settings' "Say at each new level" (in the Beep test section, under Beep
//! on the phone), shown for every test: a title and three switches, each
//! on at first, for what the phone says as each level of a test begins, level 1 at its start
//! (`crate::run::NewLevel::words`): **The level**, **Its speed**, and
//! **Heart rate over the last level** (the mean of what the watch sent
//! over it). Whether the phone beeps or not: the watch may be doing the
//! buzzing. The phone's alone, like Beep on the phone: saved at once with
//! `Input::SetSay`, never sent to the watch.

use super::toggle;
use crate::platform;
use crate::store::Say;
use crate::sync::Input;

/// The group's title.
pub const TITLE: &str = "Say at each new level";
/// The switches' words.
pub const LEVEL: &str = "The level";
pub const SPEED: &str = "Its speed";
pub const BPM: &str = "Heart rate over the last level";

/// The group, with the settings `say`: a change is saved at once, and
/// shown in `say` now so a quick second tap flips it back.
pub(super) fn rows(ui: &mut egui::Ui, say: &mut Say) {
    ui.add(egui::Label::new(TITLE).wrap());
    let changed = ui
        .indent(TITLE, |ui| {
            let level = toggle::show(ui, &mut say.level, LEVEL).changed();
            let speed = toggle::show(ui, &mut say.speed, SPEED).changed();
            let bpm = toggle::show(ui, &mut say.bpm, BPM).changed();
            level || speed || bpm
        })
        .inner;
    if changed {
        platform::dispatch(Input::SetSay(*say));
    }
}
