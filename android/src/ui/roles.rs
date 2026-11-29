//! Settings' "Role levels on the rings" (in the Beep test section, under
//! Levels on the test ring), shown only while Speeds is the UK police test:
//! a switch, on at first, for whether the Test page's rings name the level
//! each police role needs, where it's reached (`ui/ring_text.rs`,
//! `crate::police`), and under it, while that's on, "Bell at each role's
//! level", on at first, for a bell as the test completes each
//! (`crate::run::Cue::Role`), whether the phone beeps or not. The phone's
//! alone, like Beep on the phone: saved at once with `Input::SetRoles` and
//! `Input::SetBell`, never sent to the watch.

use super::toggle;
use crate::platform;
use crate::sync::Input;
use crate::tables::Prog;
use egui::RichText;

/// The switch's words.
pub const ROW: &str = "Role levels on the rings";
/// The line under it.
pub const UNDER: &str =
    "The Test page's rings name the level each police role needs, where it is reached.";
/// The bell's switch.
pub const BELL: &str = "Bell at each role's level";

/// The rows, for speeds `p` (nothing unless they're the police test), with
/// the settings `roles` and `bell`: a change is saved at once, and shown in
/// them now so a quick second tap flips it back. The bell's only while the
/// roles are on.
pub(super) fn row(ui: &mut egui::Ui, p: Prog, roles: &mut bool, bell: &mut bool) {
    if !p.is_police() {
        return;
    }
    if toggle::show(ui, roles, ROW).changed() {
        platform::dispatch(Input::SetRoles(*roles));
    }
    ui.add(egui::Label::new(RichText::new(UNDER).small().weak()).wrap());
    if *roles && toggle::show(ui, bell, BELL).changed() {
        platform::dispatch(Input::SetBell(*bell));
    }
}
