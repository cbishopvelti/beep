//! Pull down from the top of Results or Watch to sync, as blink's pull to
//! refresh: a finger pressed while the page is scrolled to the top and
//! dragged mostly downward shows a ring that fills as it goes ("Pull down
//! to sync"); past [`PULL_TO_SYNC`] it says "Release to sync", and letting
//! go there dispatches `Input::SyncNow`, as the pages' Sync watch buttons do.
//! Then the ring turns ("Syncing...") for a moment at least and while the
//! sync asks the watch; what the sync does after that the page says itself,
//! by Sync watch.
//!
//! It doesn't start while the menu or a pop-up is open, or while the watch
//! app is being updated (when Sync watch is off), and a pull under way stops
//! counting if one of those comes up before it's let go.

use super::ACCENT;
use crate::platform;
use crate::sync::{Input, Progress};
use egui::{Color32, RichText, Stroke, Vec2};
use std::time::{Duration, Instant};

/// How far down a pull has to go before letting go syncs.
pub(crate) const PULL_TO_SYNC: f32 = 90.0;
/// How far down before the ring shows, so a tap or a scroll doesn't flash it.
const SHOWN_FROM: f32 = 24.0;
/// The turning ring stays at least this long, so it's seen.
const SPIN_AT_LEAST: Duration = Duration::from_millis(600);

/// What the top of the page shows for a pull.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Pull {
    /// Pulling down, from 0 to 1 (far enough to sync).
    Pulling(f32),
    /// Let go far enough: the sync is asking the watch.
    Syncing,
}

/// The gesture between frames.
#[derive(Debug)]
pub(crate) struct State {
    /// Whether the page was scrolled to the top last frame.
    at_top: bool,
    /// Whether the touch under way started there, when a pull could sync.
    from_top: bool,
    /// The pull has gone far enough: letting go syncs. Kept from the last
    /// frame of the drag, as egui forgets the press origin on release.
    ready: bool,
    /// When a pull last synced, while its ring still turns.
    synced: Option<Instant>,
}

impl Default for State {
    fn default() -> State {
        State {
            at_top: true,
            from_top: false,
            ready: false,
            synced: None,
        }
    }
}

impl State {
    /// The page's scroll offset this frame (for the next frame's press).
    pub fn scrolled(&mut self, offset_y: f32) {
        self.at_top = offset_y <= 1.0;
    }

    /// Feeds one frame's pointer: whether it was pressed and released, how
    /// far it has moved since the press, and whether a pull may sync now
    /// (`allowed`). How far it's pulled (0 to 1, once it shows), and true
    /// when it was let go far enough down to sync.
    fn feed(
        &mut self,
        pressed: bool,
        released: bool,
        moved: Option<Vec2>,
        allowed: bool,
    ) -> (Option<f32>, bool) {
        if pressed {
            self.from_top = allowed && self.at_top && self.synced.is_none();
            self.ready = false;
        }
        if !allowed {
            self.from_top = false;
        }
        let down = moved.filter(|d| self.from_top && d.y > 2.0 * d.x.abs());
        if let Some(d) = down {
            self.ready = d.y > PULL_TO_SYNC;
        }
        let mut sync = false;
        if released {
            sync = self.from_top && self.ready;
            self.from_top = false;
            self.ready = false;
        }
        let shown = down
            .filter(|d| d.y > SHOWN_FROM)
            .map(|d| (d.y / PULL_TO_SYNC).min(1.0));
        (shown, sync)
    }

    /// One frame of the gesture: dispatches Sync watch when a pull is let go
    /// far enough, and says what the top of the page shows.
    pub fn update(&mut self, ctx: &egui::Context, allowed: bool) -> Option<Pull> {
        let (pressed, released, moved) = ctx.input(|i| {
            let d = match (i.pointer.press_origin(), i.pointer.interact_pos()) {
                (Some(from), Some(to)) => Some(to - from),
                _ => None,
            };
            (i.pointer.any_pressed(), i.pointer.any_released(), d)
        });
        let (shown, sync) = self.feed(pressed, released, moved, allowed);
        if sync {
            platform::dispatch(Input::SyncNow);
            self.synced = Some(Instant::now());
        }
        if let Some(at) = self.synced {
            let asking = matches!(platform::progress(), Progress::Asking { .. });
            if at.elapsed() < SPIN_AT_LEAST || asking {
                ctx.request_repaint();
                return Some(Pull::Syncing);
            }
            self.synced = None;
        }
        shown.map(Pull::Pulling)
    }
}

/// A ring `length` of the way round (0 to 1), starting `start` of a turn
/// past twelve o'clock.
fn ring(ui: &mut egui::Ui, start: f32, length: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
    let r = rect.width() / 2.0 - 3.0;
    let steps: usize = 40;
    let points: Vec<egui::Pos2> = (0..=((steps as f32 * length) as usize))
        .map(|i| {
            let a = std::f32::consts::TAU * (start - 0.25 + i as f32 / steps as f32);
            rect.center() + r * Vec2::new(a.cos(), a.sin())
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(points, Stroke::new(3.0_f32, color)));
}

/// The indicator at the top of the page: a ring that fills as the finger
/// pulls (the accent once it's far enough), then turns while it syncs.
pub(crate) fn indicator(ui: &mut egui::Ui, pull: Pull) {
    ui.vertical_centered(|ui| match pull {
        Pull::Pulling(progress) => {
            let ready = progress >= 1.0;
            let color = if ready {
                ACCENT
            } else {
                ui.visuals().weak_text_color()
            };
            ring(ui, 0.0, progress, color);
            ui.label(
                RichText::new(if ready {
                    "Release to sync"
                } else {
                    "Pull down to sync"
                })
                .weak(),
            );
        }
        Pull::Syncing => {
            // The full ring from the pull, opened up and turning.
            let turn = (ui.input(|i| i.time) * 1.2).fract() as f32;
            ring(ui, turn, 0.75, ACCENT);
            ui.label(RichText::new("Syncing...").weak());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses, drags by `d` in ten frames, and lets go, with `allowed`
    /// each frame: whether it synced, and how far it showed last.
    fn pull(s: &mut State, d: Vec2, allowed: bool) -> (bool, Option<f32>) {
        s.feed(true, false, Some(Vec2::ZERO), allowed);
        let mut shown = None;
        for i in 1..=10 {
            shown = s.feed(false, false, Some(d * (i as f32 / 10.0)), allowed).0;
        }
        // On release egui no longer has the press origin.
        (s.feed(false, true, None, allowed).1, shown)
    }

    #[test]
    fn a_pull_far_enough_down_from_the_top_syncs() {
        let mut s = State::default();
        assert_eq!(
            pull(&mut s, Vec2::new(10.0, 120.0), true),
            (true, Some(1.0))
        );
    }

    #[test]
    fn a_short_one_shows_how_far_and_doesnt() {
        let mut s = State::default();
        let (synced, shown) = pull(&mut s, Vec2::new(0.0, 45.0), true);
        assert!(!synced);
        assert_eq!(shown, Some(0.5));
        // Too short to show at all.
        assert_eq!(pull(&mut s, Vec2::new(0.0, 20.0), true), (false, None));
    }

    #[test]
    fn sideways_or_upward_ones_and_ones_from_further_down_dont() {
        let mut s = State::default();
        assert_eq!(pull(&mut s, Vec2::new(80.0, 120.0), true), (false, None));
        assert_eq!(pull(&mut s, Vec2::new(0.0, -120.0), true), (false, None));
        s.scrolled(300.0);
        assert_eq!(pull(&mut s, Vec2::new(0.0, 120.0), true), (false, None));
        s.scrolled(0.0);
        assert!(pull(&mut s, Vec2::new(0.0, 120.0), true).0);
    }

    #[test]
    fn not_while_it_isnt_allowed_even_from_part_way() {
        let mut s = State::default();
        assert_eq!(pull(&mut s, Vec2::new(0.0, 120.0), false), (false, None));
        // The menu opens (or an update starts) during the pull.
        s.feed(true, false, Some(Vec2::ZERO), true);
        s.feed(false, false, Some(Vec2::new(0.0, 120.0)), true);
        s.feed(false, false, Some(Vec2::new(0.0, 130.0)), false);
        assert!(!s.feed(false, true, None, true).1);
    }
}
