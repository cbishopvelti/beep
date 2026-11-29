//! Settings' "Police role levels on the rings" (in the Beep test section,
//! under Levels on the test ring), with any speeds: a switch for whether
//! the Test page's rings name the level each police role needs, where it's
//! reached (`ui/ring_text.rs`, `crate::police`). Choosing the UK police
//! test turns it on (`crate::sync`); it can be turned on for any other
//! speeds too, where the standards are at the same level and shuttle of
//! that test's table, a guide only. The phone's alone, like Beep on the
//! phone: saved at once with `Input::SetRoles`, never sent to the watch.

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
/// The line under it, with any other speeds.
pub const UNDER_OTHER: &str = "The Test page's rings mark the levels the police roles need on \
     their 15 m test (5.4 for officers) at the same level and shuttle here: a guide, not the same \
     effort.";

/// The line under the switch for speeds `p`.
pub fn under(p: Prog) -> &'static str {
    if p.is_police() { UNDER } else { UNDER_OTHER }
}

/// The row, for speeds `p`, with the setting `on`: a change is saved at
/// once, and shown in `on` now so a quick second tap flips it back.
pub(super) fn row(ui: &mut egui::Ui, p: Prog, on: &mut bool) {
    if toggle::show(ui, on, ROW).changed() {
        platform::dispatch(Input::SetRoles(*on));
    }
    ui.add(egui::Label::new(RichText::new(under(p)).small().weak()).wrap());
}
