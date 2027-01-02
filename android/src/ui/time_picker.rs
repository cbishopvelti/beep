//! Picking one of interval training's times (Settings' Warm-up, Hard part
//! and Recovery, [`Dialog::Time`]): two wheels side by side, minutes and
//! seconds, that turn under a finger and roll on when flicked, and over each
//! a box with its number to type into instead. The seconds go by
//! [`SECONDS`] on the wheel; any can be typed, and then the wheel has it
//! too. Their wheel goes round and round, a minute more each time past 55
//! and one less past 00 (Chris, 2 Jan), as far as the time can go. A time out of its range ([`Part::range`]) is brought into it once
//! the wheels are still and no box is being typed into. Done sets it;
//! Cancel, the back key and a tap outside drop the change.

use super::heart::{Number, number_box};
use super::{App, Dialog, dialog};
use crate::tables::{Intervals, Prog};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Vec2};

/// Which of interval training's times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Warm,
    Work,
    Rest,
}

impl Part {
    /// What Settings calls it.
    pub fn label(self) -> &'static str {
        match self {
            Part::Warm => "Warm-up",
            Part::Work => "Hard part",
            Part::Rest => "Recovery",
        }
    }

    /// How long `iv`'s is, s.
    pub fn of(self, iv: Intervals) -> u16 {
        match self {
            Part::Warm => iv.warm,
            Part::Work => iv.work,
            Part::Rest => iv.rest,
        }
    }

    /// `iv` with this part `s` long; `None` out of range.
    pub fn set(self, iv: Intervals, s: u16) -> Option<Intervals> {
        let (work, rest, warm) = match self {
            Part::Warm => (iv.work, iv.rest, s),
            Part::Work => (s, iv.rest, iv.warm),
            Part::Rest => (iv.work, s, iv.warm),
        };
        Intervals::new(iv.sets, work, rest)?.with_warm(warm)
    }

    /// The shortest and longest it can be, s, with the rest of `iv` as it
    /// is: its own, and no longer than keeps the session within three hours
    /// (whether that's what stops it). (The warm-up may be none too.)
    fn range(self, iv: Intervals) -> (u16, u16, bool) {
        let (lo, hi) = match self {
            Part::Warm => Intervals::WARM,
            Part::Work => Intervals::WORK,
            Part::Rest => Intervals::REST,
        };
        let sets = u32::from(iv.sets.max(1));
        let left = match self {
            Part::Warm => Intervals::LONGEST.saturating_sub(sets * iv.each()),
            Part::Work | Part::Rest => {
                let other = iv.each() - u32::from(self.of(iv));
                (Intervals::LONGEST.saturating_sub(iv.warm.into()) / sets).saturating_sub(other)
            }
        };
        match u16::try_from(left) {
            Ok(left) if left < hi => (lo, left, true),
            _ => (lo, hi, false),
        }
    }

    /// The time nearest to `s` that it can be.
    fn nearest(self, iv: Intervals, s: u32) -> u16 {
        let (lo, hi, _) = self.range(iv);
        if self == Part::Warm && (s < u32::from(lo) / 2 || hi < lo) {
            return 0;
        }
        s.clamp(lo.into(), hi.max(lo).into()) as u16
    }

    /// What it can be, for the line under the wheels.
    fn words(self, iv: Intervals) -> String {
        let (lo, hi, cut) = self.range(iv);
        let time = |s: u16| super::duration(f64::from(s));
        let none = if self == Part::Warm {
            ", or 0:00 for none"
        } else {
            ""
        };
        let why = if cut {
            " The whole session is 3 hours at the longest."
        } else {
            ""
        };
        if hi < lo {
            return format!("There's no time left for one.{why}");
        }
        format!("{} to {}{none}.{why}", time(lo), time(hi))
    }
}

/// The time being picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TimeEdit {
    part: Part,
    /// As the wheels and the boxes have them.
    min: u32,
    sec: u32,
    /// Seconds typed (or set before) that the wheel doesn't go by.
    odd: Option<u32>,
    /// Give the minutes' box focus, as a tap would (the desktop's
    /// screenshots).
    pub typing: bool,
}

impl TimeEdit {
    pub fn new(part: Part, iv: Intervals) -> TimeEdit {
        let mut e = TimeEdit {
            part,
            min: 0,
            sec: 0,
            odd: None,
            typing: false,
        };
        e.to(part.of(iv));
        e
    }

    fn to(&mut self, s: u16) {
        (self.min, self.sec) = (u32::from(s) / 60, u32::from(s) % 60);
        self.keep_odd();
    }

    fn keep_odd(&mut self) {
        if self.sec < 60 && !self.sec.is_multiple_of(SECONDS) {
            self.odd = Some(self.sec);
        }
    }

    fn seconds(&self) -> u32 {
        self.min * 60 + self.sec
    }

    /// How many rows the seconds' wheel, of `secs`, can go down and up,
    /// round after round, before the time is as short or as long as `iv`'s
    /// can be.
    fn room(&self, iv: Intervals, secs: &[u32]) -> (i32, i32) {
        let (lo, hi, _) = self.part.range(iv);
        let lo = if self.part == Part::Warm { 0 } else { lo };
        let round = secs.len() as i32;
        // (The first row at `s` or past it, counted from 0:00's.)
        let row = |s: u32| {
            let i = secs.iter().take_while(|&&n| n < s % 60).count();
            (s / 60) as i32 * round + i as i32
        };
        let last = row(u32::from(hi) + 1) - 1;
        let now = self.min as i32 * round + nearest(secs, self.sec) as i32;
        ((now - row(lo.into())).max(0), (last - now).max(0))
    }
}

/// The seconds' wheel goes by this.
const SECONDS: u32 = 5;
/// A wheel's rows: how tall, and how many show (fewer over the keyboard).
const ROW: f32 = 40.0;
const ROWS: usize = 5;
const ROWS_TYPING: usize = 3;
/// A wheel's width, and its box's, and the room for the colon.
const WIDE: f32 = 88.0;
const COLON: f32 = 28.0;
/// The boxes' height, and their captions'.
const BOX: f32 = 40.0;
const CAPTION: f32 = 18.0;
const GAP: f32 = 6.0;
/// How long a wheel let go takes to roll to a stop (its speed's time
/// constant), s.
const ROLL_S: f32 = 0.2;
/// A finger's speed as it lets go is over this long, s (one that stopped
/// before it has none), and no more than this, points a second.
const RECENT_S: f64 = 0.1;
const FASTEST: f32 = 5000.0;
/// A frame counts as this long at the most, s. A quick flick comes whole in
/// one or two of them where drawing is slow (or the phone was asleep), and
/// how long it took within them nothing says.
const FRAME_S: f32 = 0.05;
/// A finger that went less than this tapped, points.
const TAP: f32 = 6.0;
/// The boxes' names, and the wheels'.
const MINUTES: &str = "Minutes";
const SECONDS_BOX: &str = "Seconds";

/// Draws the pop-up, while [`Dialog::Time`] is open.
pub(super) fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(Dialog::Time(edit)) = app.dialog else {
        return;
    };
    let whole = app.test_settings.shown(&app.view.settings);
    let Some(iv) = whole.intervals() else {
        app.dialog = None;
        return;
    };
    let mut e = edit;
    let (mut done, mut cancel) = (false, false);
    let modal = dialog::modal(ctx, "time").show(ctx, |ui| {
        dialog::begin(ui);
        dialog::title(ui, e.part.label());
        ui.add_space(2.0);
        let still = picker(ui, &mut e, iv);
        ui.add_space(4.0);
        dialog::text(ui, &e.part.words(iv));
        dialog::actions(ui, |ui| {
            done = dialog::button(ui, "Done", Some(super::ACCENT));
            cancel = dialog::button(ui, "Cancel", None);
        });
        if still {
            e.to(e.part.nearest(iv, e.seconds()));
        }
    });
    if done {
        let next = e.part.set(iv, e.part.nearest(iv, e.seconds()));
        if let Some(next) = next.filter(|&n| n != iv) {
            app.test_settings.set_p(Prog::Intervals(next));
        }
        app.dialog = None;
    } else if cancel || modal.should_close() {
        app.dialog = None;
    } else if e != edit {
        app.dialog = Some(Dialog::Time(e));
    }
}

/// The boxes and the wheels under them; whether both wheels are still and
/// neither box is being typed into.
fn picker(ui: &mut egui::Ui, e: &mut TimeEdit, iv: Intervals) -> bool {
    let rows = if dialog::bottom(ui.ctx()) > 150.0 {
        ROWS_TYPING
    } else {
        ROWS
    };
    let scale = super::text_scale();
    let (wide, caption) = (WIDE * scale.min(1.4), CAPTION * scale);
    let size = Vec2::new(
        ui.available_width(),
        caption + BOX + GAP + rows as f32 * ROW,
    );
    let (all, _) = ui.allocate_exact_size(size, Sense::hover());
    // (What's put in it by place leaves the pop-up's next line where it is.)
    let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(all));
    let left = all.center().x - COLON / 2.0 - wide;
    let mut still = true;
    let secs = seconds(e.odd);
    let round = e.room(iv, &secs);
    let minutes = (0..=u32::from(e.part.range(iv).1) / 60).collect();
    let columns: [(&'static str, u32, Vec<u32>, _); 2] = [
        (MINUTES, e.min, minutes, None),
        (SECONDS_BOX, e.sec, secs, Some(round)),
    ];
    for (i, (name, value, items, round)) in columns.into_iter().enumerate() {
        let x = left + i as f32 * (wide + COLON);
        let at = |y: f32, tall: f32| {
            Rect::from_min_size(Pos2::new(x, all.top() + y), Vec2::new(wide, tall))
        };
        let words = egui::Label::new(RichText::new(name.to_lowercase()).small().weak());
        let label = ui.put(at(0.0, caption), words.selectable(false)).id;
        let number = Number {
            pad: i == 1,
            focus: i == 0 && e.typing,
            ..Number::whole(name, Some(value), "", (0, 999))
        };
        let build = egui::UiBuilder::new().max_rect(at(caption, BOX));
        let typed = ui.scope_builder(build, |ui| number_box(ui, number, wide, label));
        let wheel_at = at(caption + BOX + GAP, rows as f32 * ROW);
        let (turned, rolling) = wheel(ui, wheel_at, name, &items, value, round);
        still &= !rolling;
        let to = if i == 0 { &mut e.min } else { &mut e.sec };
        if let Some((n, rounds)) = turned {
            *to = n;
            e.min = e.min.saturating_add_signed(rounds);
        } else if let Some(n) = typed.inner {
            *to = n;
            e.keep_odd();
        }
    }
    ui.painter().text(
        Pos2::new(
            left + wide + COLON / 2.0,
            all.top() + caption + BOX / 2.0 - 1.0,
        ),
        Align2::CENTER_CENTER,
        ":",
        dialog::medium(22.0),
        ui.visuals().strong_text_color(),
    );
    e.typing = false;
    still && ui.memory(|m| m.focused()).is_none()
}

/// The seconds' wheel's numbers: by [`SECONDS`], and `odd` among them.
fn seconds(odd: Option<u32>) -> Vec<u32> {
    let mut all: Vec<u32> = (0..60).step_by(SECONDS as usize).chain(odd).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// Where in `items` the one nearest to `value` is.
fn nearest(items: &[u32], value: u32) -> usize {
    (0..items.len())
        .min_by_key(|&i| items[i].abs_diff(value))
        .unwrap_or(0)
}

/// How a wheel stands: the row in its middle (between two as it turns),
/// the one it's rolling to, and when it was last drawn.
#[derive(Clone, Debug)]
struct Turn {
    /// (Counted on past the last, or back past 0, on one that goes round.)
    at: f32,
    to: i32,
    /// How many rows a round is.
    of: i32,
    /// Whether a finger's on it, and how far it went, points.
    held: bool,
    moved: f32,
    /// When (by `clock`) and where it was, lately ([`RECENT_S`]), the last
    /// of it last.
    trail: Vec<(f64, f32)>,
    /// The time, s, with no frame longer than [`FRAME_S`].
    clock: f64,
    pass: u64,
}

/// A wheel named `name` in `rect`, showing `value` of `items` (or the
/// nearest): dragged, flicked, or a row of it tapped. With `round` it goes
/// round and round, that many rows down and up at the most. What it was
/// turned to this frame, and how many times past its last (or, negative,
/// its first) on the way, and whether it's still being turned or rolling.
fn wheel(
    ui: &mut egui::Ui,
    rect: Rect,
    name: &str,
    items: &[u32],
    value: u32,
    round: Option<(i32, i32)>,
) -> (Option<(u32, i32)>, bool) {
    let of = items.len() as i32;
    let now = nearest(items, value) as i32;
    let id = ui.make_persistent_id(("wheel", name));
    let pass = ui.ctx().cumulative_pass_nr();
    let fresh = Turn {
        at: now as f32,
        to: now,
        of,
        held: false,
        moved: 0.0,
        trail: Vec::new(),
        clock: 0.0,
        pass,
    };
    // (One from the last time the pop-up was open starts again.)
    let kept = ui.data(|d| d.get_temp::<Turn>(id));
    let kept = kept.filter(|t| pass - t.pass <= 2 && t.of == of);
    let mut turn = kept.unwrap_or(fresh);
    turn.pass = pass;
    let dt = ui.input(|i| i.unstable_dt).min(FRAME_S);
    turn.clock += f64::from(dt);
    // (So that nothing under it is dragged or scrolled. The finger is followed
    // below, event by event: egui has no drag at all when one is put down and
    // lifted within a frame, or has left the wheel by the end of it.)
    let response = ui.interact(rect, id, Sense::drag());
    let middle = rect.center().y;
    let item = |to: i32| items[to.rem_euclid(of) as usize];
    let was = turn.to;
    let (first, last) = match round {
        Some((down, up)) => (was - down, was + up),
        None => (0, of - 1),
    };
    let row = |at: f32| (at.round() as i32).clamp(first, last);
    let mut turned = false;
    let (mut pressed, mut lifted) = (false, None);
    for (finger, pos) in ui.input(|i| fingers(&i.events)) {
        match finger {
            Finger::Down => {
                let on = rect.intersect(ui.clip_rect()).contains(pos)
                    && ui.ctx().layer_id_at(pos) == Some(ui.layer_id());
                if on {
                    (pressed, lifted) = (true, None);
                    turn.held = true;
                    turn.moved = 0.0;
                    turn.trail = vec![(turn.clock, pos.y)];
                }
            }
            Finger::Moved | Finger::Up if turn.held => {
                let by = turn.trail.last().map_or(0.0, |&(_, before)| pos.y - before);
                turn.moved += by.abs();
                turn.at = (turn.at - by / ROW).clamp(first as f32 - 0.4, last as f32 + 0.4);
                turn.trail.push((turn.clock, pos.y));
                if finger == Finger::Up {
                    turn.held = false;
                    lifted = Some(pos);
                }
            }
            Finger::Moved | Finger::Up => {}
        }
    }
    if turn.held && !ui.input(|i| i.pointer.any_down()) {
        // (Taken by the phone: no finger left, and none lifted.)
        turn.held = false;
        turn.to = row(turn.at);
    }
    // (The last of them stays, old as it may be: where the finger is.)
    let (clock, newest) = (turn.clock, turn.trail.last().copied());
    turn.trail
        .retain(|&r| clock - r.0 <= RECENT_S || Some(r) == newest);
    if pressed {
        // Typing is over.
        ui.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }
    if turn.held {
        turned = true;
        turn.to = row(turn.at);
    } else if let Some(at) = lifted {
        turned = true;
        turn.to = if turn.moved < TAP {
            row(turn.at + (at.y - middle) / ROW)
        } else {
            row(turn.at - speed(&turn.trail, dt) * ROLL_S / ROW)
        };
    } else {
        // Typed, or brought into range: the shorter way there.
        let by = (now - turn.to).rem_euclid(of);
        turn.to += match round {
            Some(_) if by > of / 2 => by - of,
            Some(_) => by,
            None => now - turn.to,
        };
    }
    let mut rolling = turn.held;
    if rolling {
        // (Frames go on under a finger held still, which is how long it was.)
        ui.ctx().request_repaint();
    } else {
        let left = turn.to as f32 - turn.at;
        if left.abs() < 0.01 {
            turn.at = turn.to as f32;
        } else {
            let dt = ui.input(|i| i.stable_dt).min(0.1);
            turn.at += left * (1.0 - (-dt / ROLL_S).exp());
            rolling = true;
            ui.ctx().request_repaint();
        }
    }
    ui.data_mut(|d| d.insert_temp(id, turn.clone()));
    let said = format!("{name} wheel");
    response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(item(turn.to)), &said));

    let visuals = ui.visuals();
    let strong = visuals.strong_text_color();
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let band = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), ROW));
    painter.rect_filled(band, 12.0, super::ACCENT.gamma_multiply(0.15));
    let reach = rect.height() / ROW / 2.0;
    let from = (turn.at - reach - 1.0).floor() as i32;
    let to = (turn.at + reach + 1.0).ceil() as i32;
    for i in from.max(first)..=to.min(last) {
        let off = i as f32 - turn.at;
        let n = item(i);
        let near = (1.0 - off.abs()).max(0.0);
        let text = if name == MINUTES {
            n.to_string()
        } else {
            format!("{n:02}")
        };
        painter.text(
            Pos2::new(rect.center().x, middle + off * ROW),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional((18.0 + 5.0 * near) * super::text_scale().min(1.4)),
            faded(strong, off.abs() / (reach + 0.5)),
        );
    }
    let rounds = turn.to.div_euclid(of) - was.div_euclid(of);
    (turned.then(|| (item(turn.to), rounds)), rolling)
}

/// What a finger (or the mouse) did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Finger {
    Down,
    Moved,
    Up,
}

/// What `events` have of a finger, in order, and where. It's lifted where its
/// own event says: egui has that at the last place it moved to, which a quick
/// flick on a slow phone may be well past, or never have said.
fn fingers(events: &[egui::Event]) -> Vec<(Finger, Pos2)> {
    let mut all = Vec::new();
    let mut end = None;
    for e in events {
        let ended = end.take();
        match *e {
            // (The button's event comes right after, for the finger that's
            // the pointer.)
            egui::Event::Touch {
                phase: egui::TouchPhase::End,
                pos,
                ..
            } => end = Some(pos),
            egui::Event::PointerMoved(pos) => all.push((Finger::Moved, pos)),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } => all.push(if pressed {
                (Finger::Down, pos)
            } else {
                (Finger::Up, ended.unwrap_or(pos))
            }),
            _ => {}
        }
    }
    all
}

/// How fast a finger went along `trail`, points a second: one that came and
/// went within a frame, in that frame's `dt`.
fn speed(trail: &[(f64, f32)], dt: f32) -> f32 {
    let (Some(first), Some(last)) = (trail.first(), trail.last()) else {
        return 0.0;
    };
    let t = ((last.0 - first.0) as f32).max(dt).max(0.005);
    ((last.1 - first.1) / t).clamp(-FASTEST, FASTEST)
}

/// `color` going away, all of it at `share` 1.
fn faded(color: Color32, share: f32) -> Color32 {
    color.gamma_multiply((1.0 - share * 0.85).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iv(sets: u8, work: u16, rest: u16, warm: u16) -> Intervals {
        let iv = Intervals::new(sets, work, rest).unwrap();
        iv.with_warm(warm).unwrap()
    }

    #[test]
    fn a_time_is_brought_into_its_parts_range() {
        let first = iv(4, 240, 180, 600);
        let near = |part: Part, s| part.nearest(first, s);
        assert_eq!(near(Part::Work, 0), 30);
        assert_eq!(near(Part::Work, 247), 247);
        assert_eq!(near(Part::Work, 99_999), 1200);
        assert_eq!(near(Part::Rest, 630), 600);
        // No warm-up, or a minute at least.
        assert_eq!(near(Part::Warm, 0), 0);
        assert_eq!(near(Part::Warm, 29), 0);
        assert_eq!(near(Part::Warm, 30), 60);
        assert_eq!(near(Part::Warm, 1830), 1800);
        assert_eq!(Part::Warm.words(first), "1:00 to 30:00, or 0:00 for none.");
        assert_eq!(Part::Rest.words(first), "0:30 to 10:00.");
    }

    /// Whatever it's brought to can be set, with any of the rest.
    #[test]
    fn a_session_stays_within_three_hours() {
        let long = iv(10, 600, 300, 600);
        assert_eq!(Part::Work.nearest(long, 1200), 720);
        assert_eq!(Part::Rest.nearest(long, 600), 420);
        assert_eq!(
            Part::Work.words(long),
            "0:30 to 12:00. The whole session is 3 hours at the longest."
        );
        assert_eq!(Part::Warm.nearest(iv(6, 1200, 600, 0), 600), 0);
        for sets in [1, 7, 20] {
            for (work, rest) in [(30, 30), (240, 180), (300, 230), (1200, 600)] {
                for warm in [0, 60, 600, 1800] {
                    let Some(iv) = Intervals::new(sets, work, rest).and_then(|i| i.with_warm(warm))
                    else {
                        continue;
                    };
                    for part in [Part::Warm, Part::Work, Part::Rest] {
                        assert_eq!(part.nearest(iv, part.of(iv).into()), part.of(iv));
                        for s in [0, 31, 59, 61, 700, 5000] {
                            assert!(part.set(iv, part.nearest(iv, s)).is_some(), "{iv:?} {s}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_flick_has_a_speed_within_a_frame_or_over_several() {
        let speed = |trail: &[_]| speed(trail, 0.02);
        assert_eq!(speed(&[(1.0, 300.0), (1.05, 200.0)]), -2000.0);
        assert_eq!(speed(&[(1.0, 300.0), (1.05, 250.0), (1.1, 200.0)]), -1000.0);
        assert_eq!(speed(&[(1.0, 300.0), (1.0, 280.0)]), -1000.0);
        assert_eq!(speed(&[(1.0, 0.0), (1.0, 900.0)]), FASTEST);
        assert_eq!(speed(&[(1.0, 300.0)]), 0.0);
        assert_eq!(speed(&[]), 0.0);
    }

    /// Down to the shortest and up to the longest, and no further.
    #[test]
    fn the_seconds_go_round_as_far_as_the_time_can() {
        let all = seconds(None);
        let room = |part, iv| TimeEdit::new(part, iv).room(iv, &all);
        let iv4 = iv(4, 240, 180, 600);
        assert_eq!(room(Part::Work, iv4), (4 * 12 - 6, 16 * 12));
        assert_eq!(room(Part::Warm, iv4), (10 * 12, 20 * 12));
        assert_eq!(room(Part::Work, iv(4, 30, 180, 0)), (0, 20 * 12 - 6));
        assert_eq!(room(Part::Work, iv(4, 1200, 180, 0)), (20 * 12 - 6, 0));
        let e = TimeEdit::new(Part::Rest, iv(4, 240, 187, 0));
        let all = seconds(e.odd);
        assert_eq!(
            e.room(iv(4, 240, 187, 0), &all),
            (3 * 13 + 2 - 7, 7 * 13 - 2)
        );
    }

    #[test]
    fn the_seconds_wheel_has_what_was_typed() {
        assert_eq!(seconds(None).len(), 12);
        assert_eq!(seconds(Some(7))[..4], [0, 5, 7, 10]);
        assert_eq!(seconds(Some(10)).len(), 12);
        let e = TimeEdit::new(Part::Work, iv(4, 247, 180, 0));
        assert_eq!((e.min, e.sec, e.odd), (4, 7, Some(7)));
    }
}
