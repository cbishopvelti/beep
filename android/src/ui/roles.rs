//! Settings' "Police role levels on the rings" (in the Beep test section,
//! under Levels on the test ring), with any speeds: a switch for whether
//! the Test page's rings name the level each police role needs, where it's
//! reached (`ui/ring_text.rs`, `crate::police`), and under it, while that's
//! on, "Bell at each role's level", on at first, for a bell as the test
//! completes each (`crate::run::Cue::Role`), whether the phone beeps or
//! not. Choosing the UK police test turns the first on (`crate::sync`); it
//! can be turned on with any other speeds too, where the standards are at
//! the same level and shuttle of that test's table, a guide only. The
//! phone's alone, like Beep on the phone: saved at once with
//! `Input::SetRoles` and `Input::SetBell`, never sent to the watch.

use super::toggle;
use crate::platform;
use crate::sync::Input;
use crate::tables::Prog;
use egui::RichText;

/// The switch's words.
pub const ROW: &str = "Police role levels on the rings";
/// The line under it, with the police test.
pub const UNDER: &str =
    "The Test page's rings name the level each police role needs, where it is reached.";
/// The bell's switch.
pub const BELL: &str = "Bell at each role's level";
/// The line under it, with any other speeds.
pub const UNDER_OTHER: &str = "The Test page's rings mark the levels the police roles need on \
     their 15 m test (5.4 for officers) at the same level and shuttle here: a guide, not the same \
     effort.";

/// The line under the switch for speeds `p`.
pub fn under(p: Prog) -> &'static str {
    if p.is_police() { UNDER } else { UNDER_OTHER }
}

/// The rows, for speeds `p`, with the settings `roles` and `bell`: a change is saved at once, and shown in
/// them now so a quick second tap flips it back. The bell's only while the
/// roles are on.
pub(super) fn row(ui: &mut egui::Ui, p: Prog, roles: &mut bool, bell: &mut bool) {
    if toggle::show(ui, roles, ROW).changed() {
        platform::dispatch(Input::SetRoles(*roles));
    }
    ui.add(egui::Label::new(RichText::new(under(p)).small().weak()).wrap());
    if *roles && toggle::show(ui, bell, BELL).changed() {
        platform::dispatch(Input::SetBell(*bell));
    }
}
