//! The Test page's buttons, in the corners of the square round the rings,
//! outside the outermost (Chris, 29 Dec): each a tile that fills its corner
//! and follows the ring, a little off it, so that it's large enough to hit
//! while running.
//!
//! A tap counts only on the tile itself, not in the rest of the rectangle
//! round it (where the rings are). A button with [`Button::hold`] does
//! nothing when tapped: it's held down for [`HOLD_S`], its colour going
//! across it from the left meanwhile, and letting go (or sliding off it)
//! sooner starts it over. The words on the left are aligned left.

use super::{ACCENT, GREEN, RED, medium};
use egui::{Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};

/// How long a button that's held has to be, s.
pub const HOLD_S: f64 = 1.0;
/// The gap between a button and the rings, points.
const GAP: f32 = 6.0;
/// How far the corners go above and below the rings, points.
const OVER: f32 = 8.0;
/// A tile's width and height as a fraction of the rings' size: at the most
/// with "Rounder test buttons" on, and always with it off.
const TILE: (f32, f32) = (0.32, 0.27);
/// How round its corners are, points: all of them alike with "Rounder test
/// buttons" on, and only the outer one with it off, the rest [`TIGHT`].
const ROUND: f32 = 18.0;
const TIGHT: f32 = 7.0;
/// The words' size, as a fraction of the rings', before the phone's text
/// size, and the least they're shrunk to so as to fit, points.
const WORDS: f32 = 0.05;
const WORDS_MIN: f32 = 9.0;
/// The room the words keep from the button's edges, points.
const PAD: f32 = 6.0;

/// Which corner a button is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    /// Whether it's on the left, its words aligned to that side.
    fn left(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::BottomLeft)
    }

    /// The way there from the middle.
    fn way(self) -> Vec2 {
        match self {
            Corner::TopLeft => Vec2::new(-1.0, -1.0),
            Corner::TopRight => Vec2::new(1.0, -1.0),
            Corner::BottomLeft => Vec2::new(-1.0, 1.0),
            Corner::BottomRight => Vec2::new(1.0, 1.0),
        }
    }
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// The one to press: filled.
    Main,
    /// An outline.
    Plain,
    /// Filled, green, its words in the page's colour.
    Finish,
    /// An outline, red, which the holding fills.
    Delete,
}

#[derive(Debug, Clone)]
pub(crate) struct Button {
    pub corner: Corner,
    /// What it says, on one line or two.
    pub words: String,
    pub look: Look,
    pub enabled: bool,
    /// It's to be held, not tapped.
    pub hold: bool,
}

impl Button {
    pub fn new(corner: Corner, words: impl Into<String>, look: Look) -> Button {
        Button {
            corner,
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

/// How far across a circle of radius `r` is at `x` from its middle.
fn across(r: f32, x: f32) -> f32 {
    (r * r - x * x).max(0.0).sqrt()
}

/// A button's tile, around the rings' centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tile {
    corner: Corner,
    /// How far across and down the corner is from the centre.
    half: Vec2,
    /// Its width and height at the most, where the ring doesn't cut it.
    size: Vec2,
    /// How far from the centre it keeps.
    r: f32,
    /// All its corners are as round as the outer one
    /// ([`crate::store::TestSettings::round`]).
    round: bool,
}

impl Tile {
    /// The one in `corner` of a space `half` across and down from the
    /// centre of rings `d` across.
    /// With `round` each of its arms goes along the ring for as long as
    /// there's room for a round end between the ring and the space's edge.
    pub fn new(corner: Corner, (half, d): (Vec2, f32), round: bool) -> Tile {
        let r = d / 2.0 + GAP;
        let arm = |along: f32, side: f32| {
            let end = across(r + ROUND, side - ROUND) - ROUND;
            (along - end).min(d * TILE.0)
        };
        Tile {
            corner,
            half,
            size: if round {
                Vec2::new(arm(half.x, half.y), arm(half.y, half.x))
            } else {
                Vec2::splat(d * TILE.1)
            },
            r,
            round,
        }
    }

    /// The rectangle round it.
    pub fn bounds(self) -> Rect {
        let way = self.corner.way();
        Rect::from_two_pos(
            (way * self.half).to_pos2(),
            (way * (self.half - self.size)).to_pos2(),
        )
    }

    /// Whether `p`, from the centre, is on it (`pad` in from its edges).
    pub fn has(self, p: Vec2, pad: f32) -> bool {
        self.bounds().shrink(pad).contains(p.to_pos2()) && p.length() >= self.r + pad
    }

    /// Its outline, from the centre.
    fn outline(self) -> Vec<Vec2> {
        if self.round {
            self.outline_round()
        } else {
            self.outline_tight()
        }
    }

    /// Its outline with only its outer corner so round.
    fn outline_tight(self) -> Vec<Vec2> {
        // As if in the bottom right, then turned to its own.
        let (out, inn) = (self.half, self.half - self.size);
        let across = |x: f32| across(self.r, x);
        // The ring's edge, from where the tile's top meets it to where its
        // side does (in from the corners there, which are rounded).
        let from = (across(inn.y).min(out.x), inn.y.max(across(out.x)));
        let to = (inn.x.max(across(out.y)), across(inn.x).min(out.y));
        let (a0, a1) = (from.1.atan2(from.0), to.1.atan2(to.0));
        let steps = 48;
        // (Not those the rounding of the two ends goes past.)
        let arc = (1..steps)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                self.r * Vec2::new(a.cos(), a.sin())
            })
            .filter(|p| {
                [from, to]
                    .iter()
                    .all(|&(x, y)| (*p - Vec2::new(x, y)).length() >= TIGHT)
            });
        let mut corners = vec![
            (Vec2::new(out.x, inn.y), TIGHT),
            (Vec2::new(from.0, from.1), TIGHT),
        ];
        corners.extend(arc.map(|p| (p, 0.0)));
        corners.extend([
            (Vec2::new(to.0, to.1), TIGHT),
            (Vec2::new(inn.x, out.y), TIGHT),
            (out, ROUND),
        ]);
        let n = corners.len();
        let mut points = Vec::new();
        for (i, &(p, round)) in corners.iter().enumerate() {
            if round == 0.0 {
                points.push(p);
                continue;
            }
            let near = |k: usize| {
                let to = corners[k % n].0 - p;
                p + to.normalized() * round.min(to.length() / 2.0)
            };
            let (before, after) = (near(i + n - 1), near(i + 1));
            points.extend((0..=8).map(|k| {
                let t = k as f32 / 8.0;
                let u = 1.0 - t;
                before * (u * u) + p * (2.0 * u * t) + after * (t * t)
            }));
        }
        let way = self.corner.way();
        points.into_iter().map(|p| p * way).collect()
    }

    /// Its outline: round its corner and the ends of its arms, and along
    /// the ring.
    fn outline_round(self) -> Vec<Vec2> {
        use std::f32::consts::{FRAC_PI_2, PI};
        // As if in the bottom right, then turned to its own.
        let out = self.half - Vec2::splat(ROUND);
        let end = self.half - self.size + Vec2::splat(ROUND);
        // The middles of what rounds each arm's end, by the ring (one with
        // the one by the edge, but where the arm is cut short).
        let up = Vec2::new(across(self.r + ROUND, end.y).min(out.x), end.y);
        let down = Vec2::new(end.x, across(self.r + ROUND, end.x).min(out.y));
        let mut points = Vec::new();
        let mut arc = |c: Vec2, r: f32, from: f32, to: f32, steps: usize| {
            points.extend((0..=steps).map(|k| {
                let a = from + (to - from) * k as f32 / steps as f32;
                c + r * Vec2::new(a.cos(), a.sin())
            }));
        };
        arc(Vec2::new(out.x, end.y), ROUND, 0.0, -FRAC_PI_2, 12);
        arc(up, ROUND, -FRAC_PI_2, up.angle() - PI, 12);
        arc(Vec2::ZERO, self.r, up.angle(), down.angle(), 48);
        arc(down, ROUND, down.angle() - PI, -PI, 12);
        arc(Vec2::new(end.x, out.y), ROUND, -PI, -PI - FRAC_PI_2, 12);
        arc(out, ROUND, -PI - FRAC_PI_2, -2.0 * PI, 12);
        // (Where two meet they have the same point.)
        points.dedup_by(|a, b| (*a - *b).length() < 0.05);
        let way = self.corner.way();
        points.into_iter().map(|p| p * way).collect()
    }

    /// A point it can all be seen from, by its corner.
    fn heart(self) -> Vec2 {
        self.corner.way() * (self.half - Vec2::splat(ROUND / 2.0))
    }

    /// Where the middle of its words, `size` large, goes for them to be on
    /// it: half way from its corner to the ring. `None` where they don't
    /// fit.
    pub fn place(self, size: Vec2) -> Option<Vec2> {
        let way = self.corner.way();
        let half = size / 2.0;
        let fits = |c: Vec2| {
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .iter()
                .all(|&(x, y)| self.has(c + Vec2::new(x * half.x, y * half.y), PAD))
        };
        // (A hair in, as being on the edge isn't being in it.)
        let first = self.half - Vec2::splat(PAD + 0.01) - half;
        let at = |i: usize| way * (first - Vec2::splat(i as f32 / 2.0));
        let last = (0..100).take_while(|&i| fits(at(i))).last()?;
        Some(at(last / 2))
    }
}

/// How far across and down the corners are from the centre of rings `d`
/// across on a page `width` wide: at the page's edges, but on a tablet no
/// farther than beside the rings.
pub(crate) fn corners(width: f32, d: f32) -> Vec2 {
    Vec2::new((width / 2.0).min(0.6 * d), d / 2.0 + OVER)
}

/// How wide the tiles are, in a space `half` across and down from the
/// centre of rings `d` across.
pub(crate) fn width(space: (Vec2, f32), round: bool) -> f32 {
    Tile::new(Corner::TopLeft, space, round).size.x
}

/// Shows `buttons` in the corners of the space `half` across and down from
/// `c`, the centre of rings `d` across: the one tapped, or held long
/// enough, while `ready` (they have shown for a moment). `held` is when the
/// press on the held one began. `round`: "Rounder test buttons" is on.
pub(crate) fn show(
    ui: &mut egui::Ui,
    c: Pos2,
    (half, d): (Vec2, f32),
    (buttons, round): (&[Button], bool),
    ready: bool,
    held: &mut Option<f64>,
) -> Option<usize> {
    let mut pressed = None;
    let mut holding = false;
    for (i, b) in buttons.iter().enumerate() {
        let tile = Tile::new(b.corner, (half, d), round);
        // (A held button takes the drag too: a finger is never quite still,
        // and the page would scroll with it.)
        let sense = match (b.enabled, b.hold) {
            (false, _) => Sense::hover(),
            (true, false) => Sense::click(),
            (true, true) => Sense::click_and_drag(),
        };
        let response = ui.interact(
            tile.bounds().translate(c.to_vec2()),
            ui.id().with(("ring_button", b.corner as u8, b.look as u8)),
            sense,
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, b.enabled, b.name())
        });
        let on = |p: Pos2| tile.has(p - c, 0.0);
        let mut down =
            response.is_pointer_button_down_on() && response.interact_pointer_pos().is_some_and(on);
        // (A finger that has begun to hold one goes on until it lifts or
        // slides off: egui lets go of what it's on after 0.8 s, for a
        // context menu.)
        if b.hold && held.is_some() {
            down |=
                ui.input(|i| i.pointer.primary_down() && i.pointer.interact_pos().is_some_and(on));
        }
        let mut share = 0.0;
        if b.hold {
            if down && ready {
                holding = true;
                let now = ui.input(|i| i.time);
                let since = now - *held.get_or_insert(now);
                share = (since / HOLD_S).clamp(0.0, 1.0) as f32;
                if since >= HOLD_S {
                    pressed = Some(i);
                }
                ui.ctx().request_repaint();
            }
        } else if response.clicked() && ready {
            // (No pointer: pressed by TalkBack or a key.)
            if response.interact_pointer_pos().is_none_or(on) {
                pressed = Some(i);
            }
        }
        let over = down || response.hover_pos().is_some_and(on);
        paint(ui, c, d, tile, b, over, share);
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
    tile: Tile,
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
    let outline: Vec<Pos2> = tile.outline().into_iter().map(|p| c + p).collect();
    fill_from(painter, c + tile.heart(), &outline, fill);
    // How far the holding has come across it.
    let held = (share > 0.0).then(|| {
        let mut part = tile.bounds().translate(c.to_vec2());
        part.max.x = part.min.x + part.width() * share;
        painter.with_clip_rect(part.intersect(painter.clip_rect()))
    });
    if let Some(held) = &held {
        fill_from(held, c + tile.heart(), &outline, color);
    }
    // The edge: the outline, and what softens the fill's.
    painter.add(Shape::closed_line(
        outline,
        Stroke::new(1.5_f32, if filled { fill } else { color }),
    ));
    let ink = if filled && (!b.enabled || b.look == Look::Finish) {
        // (Finish's is the page's: Chris, 29 Dec.)
        page
    } else if filled {
        Color32::WHITE
    } else {
        // (Accents and reds dark or light enough to read on the page.)
        color.lerp_to_gamma(
            visuals.strong_text_color(),
            if b.enabled { 0.15 } else { 0.3 },
        )
    };
    if let Some((galley, at)) = words(d, tile, &b.words, ink, &mut |job| painter.layout_job(job)) {
        let size = galley.size();
        let side = if tile.corner.left() {
            size.x / 2.0
        } else {
            0.0
        };
        let at = c + at - Vec2::new(side, size.y / 2.0);
        painter.galley(at, galley.clone(), ink);
        if let Some(held) = &held {
            // (White where the red has reached them.)
            held.galley_with_override_text_color(at, galley, Color32::WHITE);
        }
    }
}

/// The words laid out to fit on `tile` by rings `d` across, and where the
/// middle of them goes, from the centre: smaller if they must be, and none
/// when even [`WORDS_MIN`] is too large.
pub(crate) fn words(
    d: f32,
    tile: Tile,
    text: &str,
    ink: Color32,
    layout: &mut dyn FnMut(egui::text::LayoutJob) -> std::sync::Arc<egui::Galley>,
) -> Option<(std::sync::Arc<egui::Galley>, Vec2)> {
    // (`medium` has the phone's text size in it.)
    let mut size = medium(d * WORDS).size;
    loop {
        let font = egui::FontId::new(size, medium(1.0).family);
        let mut job = egui::text::LayoutJob::simple(text.into(), font, ink, f32::INFINITY);
        job.halign = if tile.corner.left() {
            egui::Align::LEFT
        } else {
            egui::Align::Center
        };
        let galley = layout(job);
        if let Some(at) = tile.place(galley.size()) {
            return Some((galley, at));
        }
        size -= 0.5;
        if size < WORDS_MIN {
            return None;
        }
    }
}

/// Fills `outline`, all of it in sight of `from` (it isn't convex).
fn fill_from(painter: &egui::Painter, from: Pos2, outline: &[Pos2], fill: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(from, fill);
    for &p in outline {
        mesh.colored_vertex(p, fill);
    }
    let n = outline.len() as u32;
    for k in 0..n {
        mesh.add_triangle(0, k + 1, (k + 1) % n + 1);
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test::ring_size;

    const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    /// The space round the rings on a page `width` wide.
    fn space(width: f32) -> (Vec2, f32) {
        let d = ring_size(width);
        (corners(width, d), d)
    }

    /// On every phone, at every text size: each button's words fit it, no
    /// smaller than can be read at arm's length, and each is at least a
    /// fingertip.
    #[test]
    fn the_buttons_are_large_and_their_words_fit() {
        for scale in [1.0, 1.3] {
            let ctx = egui::Context::default();
            crate::ui::apply_theme(&ctx);
            crate::ui::set_text_sizes(&ctx, scale);
            let _ = ctx.run(egui::RawInput::default(), |_| {});
            for width in [288.0, 328.0, 379.0] {
                let (half, d) = space(width);
                for text in [
                    "Pause",
                    "Cancel",
                    "New\ntest",
                    "See the\nresult",
                    "Delete\nhold",
                    "Finish",
                    "Resume\nat 12.10",
                    "Rejoin\nat 13.10",
                ] {
                    for (corner, round) in ALL.iter().flat_map(|&c| [(c, true), (c, false)]) {
                        let tile = Tile::new(corner, (half, d), round);
                        let case = format!("{text:?} at {scale} on {width}, {round}");
                        let (galley, at) = words(d, tile, text, Color32::WHITE, &mut |job| {
                            ctx.fonts_mut(|f| f.layout_job(job))
                        })
                        .unwrap_or_else(|| panic!("{case} doesn't fit"));
                        let size = galley.job.sections[0].format.font_id.size;
                        assert!(size >= if d < 300.0 { 9.5 } else { 11.0 }, "{case}: {size}");
                        assert!(tile.has(at, 0.0), "{case}");
                    }
                }
                // A fingertip across, corner to ring.
                let deep = half.length() - d / 2.0 - GAP;
                assert!(deep >= 60.0, "{width}: {deep}");
                for round in [true, false] {
                    let tile = Tile::new(Corner::BottomRight, (half, d), round).bounds();
                    assert!(tile.width() >= 48.0 && tile.height() >= 48.0, "{tile:?}");
                }
            }
        }
        crate::ui::set_text_sizes(&egui::Context::default(), 1.0);
    }

    /// The buttons keep outside the rings and on the page, none over
    /// another, and are drawn where they take a tap.
    #[test]
    fn the_buttons_keep_outside_the_rings() {
        // (And on a tablet, where there's more room beside them.)
        let widths = [288.0, 328.0, 379.0, 700.0];
        for (width, round) in widths.iter().flat_map(|&w| [(w, true), (w, false)]) {
            let (half, d) = space(width);
            let mut boxes: Vec<Rect> = Vec::new();
            for corner in ALL {
                let tile = Tile::new(corner, (half, d), round);
                assert!(boxes.iter().all(|b| !b.intersects(tile.bounds())));
                boxes.push(tile.bounds());
                let heart = tile.heart();
                assert!(tile.has(heart, 0.0));
                for p in tile.outline() {
                    assert!(p.length() >= d / 2.0 + GAP - 0.5, "{width}: {p:?}");
                    assert!(tile.bounds().expand(0.01).contains(p.to_pos2()), "{p:?}");
                    // In sight of where it's filled from.
                    for k in 1..20 {
                        let q = heart + (p - heart) * (k as f32 / 20.0);
                        assert!(q.length() >= d / 2.0 + GAP - 0.5, "{width}: {q:?}");
                    }
                }
            }
        }
    }
}
