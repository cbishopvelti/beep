//! The buttons in the rings' opening ([`super::ring_text::OPEN`], the
//! bottom quarter of the circle; Chris, 29 Dec): each a piece of the disc,
//! side by side and, with more than two, in two rows, from a little inside
//! the innermost ring's hole out to the outer ring's edge, so that they're
//! large enough to hit while running.
//!
//! A tap counts only inside the piece itself, not in the rest of the
//! rectangle round it (where the rings' ends are). A button with
//! [`Button::hold`] does nothing when tapped: it's held down for
//! [`HOLD_S`], its colour filling it from the inside out meanwhile, and
//! letting go (or sliding off it) sooner starts it over.

use super::ring_text::OPEN;
use super::{ACCENT, GREEN, RED, medium};
use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::f32::consts::TAU;

/// How long a button that's held has to be, s.
pub const HOLD_S: f64 = 1.0;
/// The gap between two buttons, and from the rings' ends, points.
const GAP: f32 = 6.0;
/// The words' size, as a fraction of the rings', before the phone's text
/// size, and the least they're shrunk to so as to fit, points.
const WORDS: f32 = 0.052;
const WORDS_MIN: f32 = 9.0;
/// The room the words keep from the button's edges, points.
const PAD: f32 = 4.0;

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// The one to press: filled.
    Main,
    /// An outline.
    Plain,
    /// Filled, green.
    Finish,
    /// An outline, red, which the holding fills.
    Delete,
}

#[derive(Debug, Clone)]
pub(crate) struct Button {
    /// What it says, on one line or two.
    pub words: String,
    pub look: Look,
    pub enabled: bool,
    /// It's to be held, not tapped.
    pub hold: bool,
}

impl Button {
    pub fn new(words: impl Into<String>, look: Look) -> Button {
        Button {
            words: words.into(),
            look,
            enabled: true,
            hold: false,
        }
    }

    /// What it's called (TalkBack, and the tests): its words on one line.
    fn name(&self) -> String {
        self.words.replace('\n', " ")
    }
}

/// A button's piece of the disc around a centre: between two radii, and
/// between two angles, in turns either side of six o'clock (less than 0 on
/// the left).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Piece {
    pub r: (f32, f32),
    pub a: (f32, f32),
}

impl Piece {
    /// The point `r` from the centre at `a`, on the screen.
    fn at(r: f32, a: f32) -> Vec2 {
        let a = a * TAU;
        r * Vec2::new(a.sin(), a.cos())
    }

    /// The angle a gap of half [`GAP`] is, `r` from the centre.
    fn half_gap(r: f32) -> f32 {
        GAP / 2.0 / (r * TAU)
    }

    /// Where its sides are, `r` from the centre: its angles, less the gaps.
    fn sides(self, r: f32) -> (f32, f32) {
        let gap = Self::half_gap(r);
        (self.a.0 + gap, self.a.1 - gap)
    }

    /// Whether `p`, from the centre, is on it (`pad` in from its edges).
    pub fn has(self, p: Vec2, pad: f32) -> bool {
        let r = p.length();
        let a = p.x.atan2(p.y) / TAU;
        let (a0, a1) = self.sides(r.max(1.0));
        let pad_a = pad / (r.max(1.0) * TAU);
        (self.r.0 + pad..=self.r.1 - pad).contains(&r) && (a0 + pad_a..=a1 - pad_a).contains(&a)
    }

    /// Its two arcs, the outer and the inner, left to right, `n` steps each.
    fn arcs(self, n: usize) -> (Vec<Vec2>, Vec<Vec2>) {
        let arc = |r: f32| {
            let (a0, a1) = self.sides(r);
            (0..=n)
                .map(|i| Self::at(r, a0 + (a1 - a0) * i as f32 / n as f32))
                .collect()
        };
        (arc(self.r.1), arc(self.r.0))
    }

    /// The rectangle round it.
    pub fn bounds(self) -> Rect {
        let (outer, inner) = self.arcs(24);
        let mut rect = Rect::NOTHING;
        for p in outer.into_iter().chain(inner) {
            rect.extend_with(p.to_pos2());
        }
        rect
    }

    /// A rectangle on it, as large as grows from its middle.
    fn inside(self) -> Rect {
        let middle = Self::at((self.r.0 + self.r.1) / 2.0, (self.a.0 + self.a.1) / 2.0);
        let mut rect = Rect::from_center_size(middle.to_pos2(), Vec2::splat(2.0));
        let fits = |r: Rect| {
            [
                r.left_top(),
                r.center_top(),
                r.right_top(),
                r.left_bottom(),
                r.center_bottom(),
                r.right_bottom(),
            ]
            .iter()
            .all(|p| self.has(p.to_vec2(), 0.0))
        };
        let mut grows = true;
        while grows {
            grows = false;
            for side in 0..4 {
                let mut wider = rect;
                match side {
                    0 => wider.min.x -= 1.0,
                    1 => wider.max.x += 1.0,
                    2 => wider.min.y -= 1.0,
                    _ => wider.max.y += 1.0,
                }
                if fits(wider) {
                    rect = wider;
                    grows = true;
                }
            }
        }
        rect
    }

    /// Where the middle of its words, `size` large, goes for them to be on
    /// it: straight under the middle of its arc, as near the middle of its
    /// depth as fits. `None` where they don't fit.
    pub fn place(self, size: Vec2) -> Option<Vec2> {
        let mid = (self.a.0 + self.a.1) / 2.0;
        let half = size / 2.0;
        let fits = |c: Vec2| {
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .iter()
                .all(|&(x, y)| self.has(c + Vec2::new(x * half.x, y * half.y), PAD))
        };
        let centre = (self.r.0 + self.r.1) / 2.0;
        let deep = (self.r.1 - self.r.0) / 2.0;
        // A step out, a step in, and so on; and each a little to the side,
        // as a piece on one side is wider out than its middle.
        (0..=(deep as usize) * 2).find_map(|i| {
            let step = i.div_ceil(2) as f32 * if i % 2 == 1 { 1.0 } else { -1.0 };
            [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0].iter().find_map(|&x| {
                let c = Self::at(centre + step, mid) + Vec2::new(x * mid.signum(), 0.0);
                (mid != 0.0 || x == 0.0).then_some(c).filter(|&c| fits(c))
            })
        })
    }
}

/// Where `n` buttons go in the opening of rings `d` across whose hole is
/// `room` from the centre: one has it all, two are side by side, and four
/// are the inner row's two and then the outer row's, each left to right.
pub(crate) fn pieces(n: usize, d: f32, room: f32) -> Vec<Piece> {
    let (r0, r1) = (inner_edge(room), d / 2.0 - 1.0);
    let side = OPEN / 2.0;
    let halves = |r| [(-side, 0.0), (0.0, side)].map(|a| Piece { r, a });
    match n {
        0 => Vec::new(),
        1 => vec![Piece {
            r: (r0, r1),
            a: (-side, side),
        }],
        2 => halves((r0, r1)).to_vec(),
        _ => {
            let mid = (r0 + r1) / 2.0;
            [halves((r0, mid - GAP / 2.0)), halves((mid + GAP / 2.0, r1))].concat()
        }
    }
}

/// How far from the centre the buttons begin, in rings whose hole is `room`
/// from it: what's written in the middle is above that.
pub(crate) fn inner_edge(room: f32) -> f32 {
    room * 0.62
}

/// How far below the centre the buttons begin (their highest corners).
pub(crate) fn top(room: f32) -> f32 {
    inner_edge(room) * (OPEN / 2.0 * TAU).cos()
}

/// Shows `buttons` in the opening of rings `d` across around `c`: the one
/// tapped, or held long enough, while `ready` (they have shown for a
/// moment). `held` is when the press on the held one began.
pub(crate) fn show(
    ui: &mut egui::Ui,
    c: Pos2,
    (d, room): (f32, f32),
    buttons: &[Button],
    ready: bool,
    held: &mut Option<f64>,
) -> Option<usize> {
    let pieces = pieces(buttons.len(), d, room);
    let round = pieces
        .iter()
        .fold(Rect::NOTHING, |r, p| r.union(p.bounds()));
    // (A held button takes the drag too: a finger is never quite still, and
    // the page would scroll with it.)
    let sense = |hold| {
        if hold {
            Sense::click_and_drag()
        } else {
            Sense::click()
        }
    };
    // The pieces aren't rectangles, and those round them are over one
    // another, so a press is the piece's it's on, wherever in the opening;
    // each has its own (TalkBack's, and the keys') in a rectangle on it.
    let opening = ui.interact(
        round.translate(c.to_vec2()),
        ui.id().with("ring_buttons"),
        sense(buttons.iter().any(|b| b.hold)),
    );
    let each: Vec<egui::Response> = buttons
        .iter()
        .zip(&pieces)
        .enumerate()
        .map(|(i, (b, piece))| {
            let response = ui.interact(
                piece.inside().translate(c.to_vec2()),
                ui.id().with(("ring_button", b.look as u8, i)),
                if b.enabled {
                    sense(b.hold)
                } else {
                    Sense::hover()
                },
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, b.enabled, b.name())
            });
            response
        })
        .collect();
    let on = |p: Option<Pos2>| {
        let p = p? - c;
        pieces
            .iter()
            .position(|piece| piece.has(p, 0.0))
            .filter(|&i| buttons[i].enabled)
    };
    let all = || each.iter().chain([&opening]);
    let down = all()
        .find(|r| r.is_pointer_button_down_on())
        .and_then(|r| on(r.interact_pointer_pos()));
    // (A finger that has begun to hold one goes on until it lifts or slides
    // off: egui lets go of what it's on after 0.8 s, for a context menu.)
    let down = down.or_else(|| {
        held.and_then(|_| {
            ui.input(|i| {
                i.pointer
                    .interact_pos()
                    .filter(|_| i.pointer.primary_down())
            })
        })
        .and_then(|p| on(Some(p)))
        .filter(|&i| buttons[i].hold)
    });
    let over = down.or_else(|| all().find_map(|r| on(r.hover_pos())));
    let clicked = each.iter().position(|r| r.clicked()).or_else(|| {
        opening
            .clicked()
            .then(|| on(opening.interact_pointer_pos()))
            .flatten()
    });
    let mut pressed = clicked.filter(|&i| ready && !buttons[i].hold);
    let mut holding = false;
    for (i, (b, piece)) in buttons.iter().zip(&pieces).enumerate() {
        let mut share = 0.0;
        if b.hold && down == Some(i) && ready {
            holding = true;
            let now = ui.input(|i| i.time);
            let since = now - *held.get_or_insert(now);
            share = (since / HOLD_S).clamp(0.0, 1.0) as f32;
            if since >= HOLD_S {
                pressed = Some(i);
            }
            ui.ctx().request_repaint();
        }
        paint(ui, c, d, *piece, b, over == Some(i), share);
    }
    if !holding {
        *held = None;
    }
    pressed
}

/// Draws one: `over` under a finger (or the pointer), `share` of the
/// holding done.
pub(crate) fn paint(
    ui: &egui::Ui,
    c: Pos2,
    d: f32,
    piece: Piece,
    b: &Button,
    over: bool,
    share: f32,
) {
    let visuals = ui.visuals();
    let page = visuals.panel_fill;
    let color = match b.look {
        Look::Main | Look::Plain => ACCENT,
        Look::Finish => GREEN,
        Look::Delete => RED,
    };
    let filled = matches!(b.look, Look::Main | Look::Finish);
    let color = if b.enabled {
        color
    } else {
        page.lerp_to_gamma(visuals.text_color(), 0.3)
    };
    let fill = match (filled, over) {
        (true, false) => color,
        (true, true) => color.lerp_to_gamma(visuals.strong_text_color(), 0.15),
        (false, false) => page,
        (false, true) => page.lerp_to_gamma(color, 0.15),
    };
    let painter = ui.painter();
    piece_fill(painter, c, piece, fill);
    if share > 0.0 {
        let (r0, r1) = piece.r;
        piece_fill(
            painter,
            c,
            Piece {
                r: (r0, r0 + (r1 - r0) * share),
                ..piece
            },
            color,
        );
    }
    // The edge: the outline, and what softens the fill's.
    let (mut edge, inner) = piece.arcs(48);
    edge.extend(inner.into_iter().rev());
    painter.add(Shape::closed_line(
        edge.into_iter().map(|p| c + p).collect(),
        Stroke::new(1.5_f32, if filled { fill } else { color }),
    ));
    let ink = if !b.enabled && filled {
        page
    } else if filled || share > 0.5 {
        Color32::WHITE
    } else {
        // (Accents and reds dark or light enough to read on the page.)
        color.lerp_to_gamma(
            visuals.strong_text_color(),
            if b.enabled { 0.15 } else { 0.3 },
        )
    };
    if let Some((galley, at)) = words(d, piece, &b.words, ink, &mut |job| painter.layout_job(job)) {
        painter.galley(c + at - Vec2::new(0.0, galley.size().y / 2.0), galley, ink);
    }
}

/// The words laid out to fit on `piece` in rings `d` across, and where the
/// middle of them goes, from the centre: smaller if they must be, and none
/// when even [`WORDS_MIN`] is too large.
pub(crate) fn words(
    d: f32,
    piece: Piece,
    text: &str,
    ink: Color32,
    layout: &mut dyn FnMut(egui::text::LayoutJob) -> std::sync::Arc<egui::Galley>,
) -> Option<(std::sync::Arc<egui::Galley>, Vec2)> {
    // (`medium` has the phone's text size in it.)
    let mut size = medium(d * WORDS).size;
    loop {
        let font = egui::FontId::new(size, medium(1.0).family);
        let mut job = egui::text::LayoutJob::simple(text.into(), font, ink, f32::INFINITY);
        job.halign = egui::Align::Center;
        let galley = layout(job);
        if let Some(at) = piece.place(galley.size()) {
            return Some((galley, at));
        }
        size -= 0.5;
        if size < WORDS_MIN {
            return None;
        }
    }
}

/// Fills `piece`, a strip from its inner arc to its outer (it isn't convex).
fn piece_fill(painter: &egui::Painter, c: Pos2, piece: Piece, fill: Color32) {
    let (outer, inner) = piece.arcs(48);
    let mut mesh = egui::Mesh::default();
    for (i, (o, n)) in outer.into_iter().zip(inner).enumerate() {
        mesh.colored_vertex(c + o, fill);
        mesh.colored_vertex(c + n, fill);
        if i > 0 {
            let k = 2 * i as u32;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k - 1, k, k + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test::{geometry, ring_size};

    /// On every phone, at every text size: each set of buttons' words fit
    /// theirs, no smaller than can be read at arm's length, and each is at
    /// least a fingertip.
    #[test]
    fn the_buttons_are_large_and_their_words_fit() {
        for scale in [1.0, 1.3] {
            let ctx = egui::Context::default();
            crate::ui::apply_theme(&ctx);
            crate::ui::set_text_sizes(&ctx, scale);
            let _ = ctx.run(egui::RawInput::default(), |_| {});
            for width in [288.0, 328.0, 379.0] {
                let d = ring_size(width);
                let room = geometry(d).room;
                for set in [
                    &["Pause"][..],
                    &["Cancel"],
                    &["Start"],
                    &["New test", "See the\nresult"],
                    &[
                        "Delete\nhold",
                        "Finish",
                        "Resume\nat 12.10",
                        "Rejoin\nat 13.10",
                    ],
                ] {
                    for (text, piece) in set.iter().zip(pieces(set.len(), d, room)) {
                        let case = format!("{text:?} at {scale} on {d}");
                        let (galley, at) = words(d, piece, text, Color32::WHITE, &mut |job| {
                            ctx.fonts_mut(|f| f.layout_job(job))
                        })
                        .unwrap_or_else(|| panic!("{case} doesn't fit"));
                        let size = galley.job.sections[0].format.font_id.size;
                        assert!(size >= if d < 300.0 { 9.5 } else { 11.0 }, "{case}: {size}");
                        assert!(piece.has(at, 0.0), "{case}");
                        let deep = piece.r.1 - piece.r.0;
                        let long = (piece.a.1 - piece.a.0) * TAU * (piece.r.0 + piece.r.1) / 2.0;
                        assert!(deep >= 36.0 && long >= 48.0, "{case}: {deep} x {long}");
                    }
                }
            }
        }
        crate::ui::set_text_sizes(&egui::Context::default(), 1.0);
    }

    /// The buttons keep to the opening, none over another.
    #[test]
    fn the_buttons_keep_to_the_opening() {
        let d = 340.0;
        let room = geometry(d).room;
        for n in [1, 2, 4] {
            let pieces = pieces(n, d, room);
            assert_eq!(pieces.len(), n);
            // Each one's rectangle is on it, and large enough to find.
            for piece in &pieces {
                let rect = piece.inside();
                assert!(rect.width() >= 40.0 && rect.height() >= 28.0, "{rect:?}");
                for p in [
                    rect.left_top(),
                    rect.right_top(),
                    rect.left_bottom(),
                    rect.right_bottom(),
                ] {
                    assert!(piece.has(p.to_vec2(), 0.0), "{rect:?} of {piece:?}");
                }
            }
            for x in -170..170 {
                for y in -170..170 {
                    let p = Vec2::new(x as f32, y as f32);
                    let on = pieces.iter().filter(|b| b.has(p, 0.0)).count();
                    assert!(on <= 1, "{p:?}");
                    if on == 1 {
                        assert!(p.y >= p.x.abs() && p.y > top(room) - 1.0, "{p:?}");
                    }
                }
            }
        }
    }
}
