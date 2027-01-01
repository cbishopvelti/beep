//! Editing a result's score (from Edit by the score on its page,
//! [`Dialog::EditScore`]): the level and shuttle the runner says they
//! really reached, each with a big − and + as the level editor's
//! (`ui/levels.rs`), bounded by that result's own test (0.0 at the lowest,
//! its last level's last shuttle at the highest; a change of level brings
//! the shuttle into the new level's, [`tables::clamp_score`]), what the
//! score gives ("7.3: 1080 m") and the recorded score when it isn't that,
//! and Cancel and Done. Done dispatches [`Input::Edit`]: the store keeps
//! the recorded score for good and the edited one beside it, and the sync
//! takes it to a watch that keeps edits. Cancel, the back key and a tap
//! outside drop the change.

use super::{App, Dialog, dialog, levels};
use crate::platform;
use crate::store::{self, TestResult};
use crate::sync::Input;
use crate::tables::{self, Score};
use egui::RichText;

/// The widest the pop-up's insides get (as the level editor's).
const WIDEST: f32 = 380.0;
/// Room inside, either side.
const PAD: i8 = 20;

/// The score `s` and the metres it gives on `r`'s test: "7.3: 1080 m".
pub(crate) fn gives_text(r: &TestResult, s: Score) -> String {
    format!(
        "{}: {} m",
        s.text(),
        store::edited_distance(r.entry.m, s, r.entry.p)
    )
}

/// What's said under it: the recorded score, when `s` isn't it.
pub(crate) fn recorded_text(r: &TestResult, s: Score) -> Option<String> {
    (s != r.recorded()).then(|| format!("Recorded: {}", r.recorded_entry().score_text()))
}

/// `s` a level up (`dir` 1) or down (-1), its shuttle brought into the new
/// level's, on `r`'s test.
pub(crate) fn step_level(r: &TestResult, s: Score, dir: i32) -> Score {
    let (m, p) = (r.entry.m, r.entry.p);
    let top = tables::top_score(m, p);
    let level = s.level.saturating_add_signed(dir).min(top.level);
    tables::clamp_score(m, Score { level, ..s }, p)
}

/// `s` a shuttle up or down (none at level 0): past a level's last it's
/// the next level's 0 (its last shuttle is that, `7.0` for `6.10`), and
/// down from a level's 0 the level before's last but one.
pub(crate) fn step_shuttle(r: &TestResult, s: Score, dir: i32) -> Score {
    if s.level == 0 {
        return s;
    }
    let (m, p) = (r.entry.m, r.entry.p);
    let (lo, hi) = tables::shuttle_range(m, s.level, p);
    let top = tables::top_score(m, p);
    if dir > 0 && s.shuttle >= hi && s.level < top.level {
        return Score {
            level: s.level + 1,
            shuttle: 0,
        };
    }
    if dir < 0 && s.shuttle <= lo && s.level > 1 {
        let level = s.level - 1;
        let (_, hi) = tables::shuttle_range(m, level, p);
        return Score { level, shuttle: hi };
    }
    let shuttle = s.shuttle.saturating_add_signed(dir);
    tables::clamp_score(m, Score { shuttle, ..s }, p)
}

/// The shuttles in `s`'s level on `r`'s test (0 at level 0).
fn in_level(r: &TestResult, s: Score) -> u32 {
    let tab = tables::shuttles(r.entry.m, r.entry.p);
    (s.level as usize)
        .checked_sub(1)
        .and_then(|i| tab.get(i).copied())
        .unwrap_or(0)
}

/// Draws the pop-up, while [`Dialog::EditScore`] is open.
pub(super) fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::EditScore { f, score }) = app.dialog.clone() else {
        return;
    };
    let Some(r) = app.view.result(&f).cloned() else {
        app.dialog = None;
        return;
    };
    let screen = ctx.content_rect();
    let inner = (screen.width() - 40.0).min(WIDEST) - 2.0 * f32::from(PAD) - 8.0;
    let frame = dialog::frame(ctx).inner_margin(egui::Margin {
        left: PAD + 4,
        right: PAD + 4,
        top: 20,
        bottom: 12,
    });
    let (mut done, mut cancel) = (false, false);
    let mut s = score;
    let top = tables::top_score(r.entry.m, r.entry.p);
    let modal = dialog::modal(ctx, "score_edit")
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(inner);
            ui.spacing_mut().item_spacing.y = 6.0;
            dialog::title(ui, "Your score");
            dialog::text(ui, "The level and shuttle you really reached.");
            ui.add_space(4.0);
            let dir = levels::big_stepper(
                ui,
                "Level",
                &s.level.to_string(),
                ("Level down", s.level > 0),
                ("Level up", s.level < top.level),
            );
            if dir != 0 {
                s = step_level(&r, s, dir);
            }
            let n = in_level(&r, s);
            let (lo, _) = tables::shuttle_range(r.entry.m, s.level, r.entry.p);
            let dir = levels::big_stepper(
                ui,
                &if s.level == 0 {
                    "Shuttle".to_string()
                } else {
                    format!("Shuttle, of {n} in level {}", s.level)
                },
                &s.shuttle.to_string(),
                (
                    "Shuttle down",
                    s.level > 1 || s.level == 1 && s.shuttle > lo,
                ),
                ("Shuttle up", s.level > 0 && s != top),
            );
            if dir != 0 {
                s = step_shuttle(&r, s, dir);
            }
            ui.add_space(6.0);
            ui.add(
                egui::Label::new(
                    RichText::new(gives_text(&r, s))
                        .font(dialog::medium(18.0))
                        .color(ui.visuals().strong_text_color()),
                )
                .wrap()
                .selectable(false),
            );
            if let Some(words) = recorded_text(&r, s) {
                dialog::text(ui, &words);
            }
            dialog::actions(ui, |ui| {
                done = dialog::button(ui, "Done", Some(super::ACCENT));
                cancel = dialog::button(ui, "Cancel", None);
            });
        });
    if done {
        if s != r.score() {
            platform::dispatch(Input::Edit {
                f: f.clone(),
                score: Some(s),
            });
        }
        app.dialog = None;
    } else if cancel || modal.should_close() {
        app.dialog = None;
    } else if s != score {
        app.dialog = Some(Dialog::EditScore { f, score: s });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Edited, Entry, LogState};
    use crate::tables::Prog;

    fn at(level: u32, shuttle: u32) -> Score {
        Score { level, shuttle }
    }

    fn result(m: u32, p: Prog, s: Score) -> TestResult {
        TestResult {
            entry: Entry {
                f: "beeptest.1795000000.csv".into(),
                t: 1_795_000_000_000,
                m,
                p,
                l: s.level,
                s: s.shuttle,
                d: store::edited_distance(m, s, p),
                dur: 400,
                max: 180,
                avg: 150,
                late: None,
                tm: 0,
            },
            log: LogState::Complete,
            edited: None,
            note: String::new(),
        }
    }

    #[test]
    fn the_steppers_stay_within_the_results_own_test() {
        let r = result(20, Prog::STANDARD, at(8, 1));
        assert_eq!(step_level(&r, at(8, 1), -1), at(7, 1));
        // Level 8 has 11 shuttles, level 7 has 10: the shuttle comes down,
        // to 7.9, 7.10 being 8.0.
        assert_eq!(step_level(&r, at(8, 10), -1), at(7, 9));
        assert_eq!(step_level(&r, at(8, 0), -1), at(7, 0));
        assert_eq!(step_level(&r, at(1, 3), -1), at(0, 0));
        assert_eq!(step_level(&r, at(2, 0), -1), at(1, 1));
        assert_eq!(step_level(&r, at(0, 0), 1), at(1, 1));
        assert_eq!(step_level(&r, at(0, 0), -1), at(0, 0));
        assert_eq!(step_level(&r, at(21, 16), 1), at(21, 16));
        assert_eq!(step_level(&r, at(20, 15), 1), at(21, 15));
        assert_eq!(step_shuttle(&r, at(7, 3), 1), at(7, 4));
        assert_eq!(step_shuttle(&r, at(7, 1), -1), at(7, 0));
        assert_eq!(step_shuttle(&r, at(7, 9), 1), at(8, 0), "level 7 has 10");
        assert_eq!(step_shuttle(&r, at(8, 0), -1), at(7, 9));
        assert_eq!(step_shuttle(&r, at(1, 1), -1), at(1, 1));
        assert_eq!(step_shuttle(&r, at(1, 6), 1), at(2, 0), "level 1 has 7");
        assert_eq!(step_shuttle(&r, at(21, 16), 1), at(21, 16));
        assert_eq!(step_shuttle(&r, at(21, 15), 1), at(21, 16));
        assert_eq!(step_shuttle(&r, at(0, 0), 1), at(0, 0));
        // The police test: 17 levels, its last 14 shuttles.
        let r = result(15, Prog::POLICE, at(9, 2));
        assert_eq!(step_level(&r, at(17, 14), 1), at(17, 14));
        assert_eq!(step_shuttle(&r, at(17, 14), 1), at(17, 14));
        assert_eq!(step_level(&r, at(16, 12), 1), at(17, 12));
        // A custom table: level 2 is one shuttle, so only 2.0 (2.1 is 3.0).
        let t = Prog::parse_text("t12x2;14.4x1;18x2").unwrap();
        let r = result(10, t, at(2, 0));
        assert_eq!(step_level(&r, at(1, 1), 1), at(2, 0));
        assert_eq!(step_shuttle(&r, at(2, 0), 1), at(3, 0));
        assert_eq!(step_shuttle(&r, at(3, 0), -1), at(2, 0));
        assert_eq!(step_level(&r, at(3, 2), 1), at(3, 2));
        assert_eq!(in_level(&r, at(3, 1)), 2);
    }

    #[test]
    fn the_pop_up_says_what_the_score_gives_and_the_recorded_one() {
        let mut r = result(20, Prog::STANDARD, at(8, 1));
        assert_eq!(gives_text(&r, at(7, 3)), "7.3: 1080 m");
        assert_eq!(gives_text(&r, at(0, 0)), "0.0: 0 m");
        assert_eq!(
            recorded_text(&r, at(7, 3)).as_deref(),
            Some("Recorded: 8.1")
        );
        assert_eq!(recorded_text(&r, at(8, 1)), None);
        // Already edited: the recorded score is the one it recorded.
        (r.entry.l, r.entry.s, r.entry.d) = (7, 3, 1080);
        r.edited = Some(Edited {
            score: at(8, 1),
            d: 1240,
            pending: false,
        });
        assert_eq!(
            recorded_text(&r, at(7, 3)).as_deref(),
            Some("Recorded: 8.1")
        );
        assert_eq!(recorded_text(&r, at(8, 1)), None);
        let police = result(15, Prog::POLICE, at(9, 2));
        assert_eq!(gives_text(&police, at(13, 12)), "13.12: 1875 m");
    }
}
