//! The Test page's buttons, in the corners of the square round the rings,
//! outside the outermost (Chris, 29 Dec): each a tile that fills its corner
//! and follows the ring, a little off it, so that it's large enough to hit
//! while running.
//!
//! A tap counts only on the tile itself, not in the rest of the rectangle
//! round it (where the rings are). A button with [`Button::hold`] does
//! nothing when tapped: it's held down for [`HOLD_S`], its colour going
//! across it from the left meanwhile, and letting go (or sliding off it)
//! sooner starts it over. The words follow the ring, on one line in the
//! middle of the tile (Chris, 29 Dec), all the buttons' as large. The one in
//! the corner that the menu's button is in goes round it (Chris, 30 Dec).

use super::test::RING_MAX;
use super::{ACCENT, GREEN, RED, medium};
use egui::epaint::TextShape;
use egui::{Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::sync::Arc;

/// How long a button that's held has to be, s.
pub const HOLD_S: f64 = 1.0;
/// The gap between a button and the rings, points.
const GAP: f32 = 6.0;
/// How far the corners go above and below the rings, points.
const OVER: f32 = 8.0;
/// A tile's width and height as a fraction of the rings' size: at the most
/// with "Rounder test buttons" on, and always with it off.
const TILE: (f32, f32) = (0.36, 0.27);
/// How round its corners are, points: all of them alike with "Rounder test
/// buttons" on, and only the outer one with it off, the rest [`TIGHT`].
/// By rings [`FULL`] across: less by smaller ones, so there's room for the
/// words.
const ROUND: f32 = 18.0;
const FULL: f32 = 340.0;
const TIGHT: f32 = 7.0;
/// The words' size, as a fraction of the rings', before the phone's text
/// size, and the least they're shrunk to so as to fit, points.
const WORDS: f32 = 0.043;
const WORDS_MIN: f32 = 7.0;
/// The room the words keep from the button's edge, points.
const PAD: f32 = 4.0;
/// How far the middle of the words is from the tile's edge along the ring, as
/// a fraction of the rings' size: the same on every button (Chris, 30 Dec).
const WORDS_AT: f32 = 0.055;
/// How far from the middle of the menu's button (the three lines, 22 across)
/// a tile goes round it, and how round its two corners there are, points.
const MENU_R: f32 = 20.0;
const MENU_ROUND: f32 = 10.0;
/// The height of a capital, of the words' size: they're centred by that.
const CAPITAL: f32 = 0.69;

/// Which corner a button is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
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
    /// What it says: drawn on it, and what it's called (TalkBack, and the
    /// tests).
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
    /// How round its outer corner is ([`ROUND`]).
    curve: f32,
    /// All its corners are as round as the outer one
    /// ([`crate::store::TestSettings::round`]).
    round: bool,
    /// How round the ends of its two arms along the ring are then, the one
    /// going across and the one going down: as its corner is, or rounder
    /// where an arm stops short of where it's that thin ([`TILE`]), so that
    /// each is a full round (Chris, 30 Dec).
    ends: Vec2,
    /// How far across and down from the centre the middle of the menu's
    /// button is, where that's in its corner: it goes round it.
    menu: Option<Vec2>,
}

impl Tile {
    /// The one in `corner` of a space `half` across and down from the
    /// centre of rings `d` across.
    /// With `round` each of its arms goes along the ring for as long as
    /// there's room for a round end between the ring and the space's edge.
    pub fn new(corner: Corner, (half, d): (Vec2, f32), round: bool) -> Tile {
        let r = d / 2.0 + GAP;
        let curve = ROUND * (d / FULL).min(1.0);
        let arm = |along: f32, side: f32| {
            let end = across(r + curve, side - curve) - curve;
            (along - end).min(d * TILE.0)
        };
        let size = if round {
            Vec2::new(arm(half.x, half.y), arm(half.y, half.x))
        } else {
            // (As much longer as its corner is farther from the rings than
            // the bottom ones, so it goes as far along the ring.)
            let farther = half.min_elem() - (d / 2.0 + OVER);
            Vec2::splat(d * TILE.1 + farther.max(0.0))
        };
        // The circle that touches the arm's end, the space's edge and the
        // ring: found by halving, the rounder the nearer to the ring.
        let end = |along: f32, side: f32, size: f32| {
            let (mut a, mut b) = (curve, (size / 2.0).max(curve));
            for _ in 0..20 {
                let e = (a + b) / 2.0;
                let at = Vec2::new(along - size + e, side - e);
                if at.length() > r + e {
                    a = e;
                } else {
                    b = e;
                }
            }
            a
        };
        Tile {
            corner,
            half,
            size,
            r,
            curve,
            round,
            ends: Vec2::new(end(half.x, half.y, size.x), end(half.y, half.x, size.y)),
            menu: None,
        }
    }

    /// It, round the menu's button, whose middle is at `menu` from the
    /// centre, where that's in its corner.
    pub fn round_menu(self, menu: Option<Vec2>) -> Tile {
        let menu = menu
            .map(|m| m * self.corner.way())
            .filter(|m| m.x - MENU_R < self.half.x && m.y - MENU_R < self.half.y)
            // (On a page a little wider than the rings its corner can be
            // short of the button's middle.)
            .filter(|m| m.x > 0.0 && m.y > 0.0)
            .map(|m| m.min(self.half - Vec2::splat(MENU_ROUND / 2.0)));
        Tile { menu, ..self }
    }

    /// Whether `p`, from the centre, is where the menu's button is: past the
    /// edge of the tile round it.
    fn at_menu(self, p: Vec2) -> bool {
        let Some(m) = self.menu else {
            return false;
        };
        // From its middle, on to the corner.
        let q = p * self.corner.way() - m;
        q.x > -MENU_R && q.y > -MENU_R && (q.x > 0.0 || q.y > 0.0 || q.length() < MENU_R)
    }

    /// Its edge round the menu's button at `m`, in place of its corner, as if
    /// in the bottom right: from the side along the page's foot to the other.
    fn round_the_menu(self, m: Vec2) -> Vec<Vec2> {
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut points = Vec::new();
        let mut arc = |c: Vec2, r: f32, from: f32, to: f32| {
            points.extend((0..=12).map(|k| {
                let a = from + (to - from) * k as f32 / 12.0;
                c + r * Vec2::angled(a)
            }));
        };
        let (a, b) = (
            MENU_ROUND.min(self.half.y - m.y),
            MENU_ROUND.min(self.half.x - m.x),
        );
        let first = Vec2::new(m.x - MENU_R, self.half.y) - Vec2::splat(a);
        let last = Vec2::new(self.half.x, m.y - MENU_R) - Vec2::splat(b);
        arc(first, a, FRAC_PI_2, 0.0);
        arc(m, MENU_R, PI, PI + FRAC_PI_2);
        arc(last, b, FRAC_PI_2, 0.0);
        points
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
        self.bounds().shrink(pad).contains(p.to_pos2())
            && p.length() >= self.r + pad
            && !self.at_menu(p)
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
        ]);
        match self.menu {
            Some(m) => corners.extend(self.round_the_menu(m).into_iter().map(|p| (p, 0.0))),
            None => corners.push((out, self.curve)),
        }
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
        let out = self.half - Vec2::splat(self.curve);
        let inn = self.half - self.size;
        // The middles of what rounds each arm's end, from the space's edge
        // to the ring.
        let up = Vec2::new(self.half.x, inn.y) + self.ends.y * Vec2::new(-1.0, 1.0);
        let down = Vec2::new(inn.x, self.half.y) + self.ends.x * Vec2::new(1.0, -1.0);
        let mut points = Vec::new();
        let mut arc = |c: Vec2, r: f32, from: f32, to: f32, steps: usize| {
            points.extend((0..=steps).map(|k| {
                let a = from + (to - from) * k as f32 / steps as f32;
                c + r * Vec2::new(a.cos(), a.sin())
            }));
        };
        arc(up, self.ends.y, 0.0, up.angle() - PI, 24);
        arc(Vec2::ZERO, self.r, up.angle(), down.angle(), 48);
        arc(down, self.ends.x, down.angle() - PI, -PI - FRAC_PI_2, 24);
        match self.menu {
            Some(m) => points.extend(self.round_the_menu(m)),
            None => arc(out, self.curve, -PI - FRAC_PI_2, -2.0 * PI, 12),
        }
        // (Where two meet they have the same point.)
        points.dedup_by(|a, b| (*a - *b).length() < 0.05);
        let way = self.corner.way();
        points.into_iter().map(|p| p * way).collect()
    }

    /// A point it can all be seen from, by its corner.
    fn heart(self) -> Vec2 {
        self.corner.way() * (self.half - Vec2::splat(self.curve / 2.0))
    }

    /// The middle of its words, from the centre: how far, and the angle, half
    /// way between the ends of its arms.
    fn middle(self) -> (f32, f32) {
        let end = self.half - self.size;
        let from = end.y.atan2(across(self.r, end.y));
        let to = across(self.r, end.x).atan2(end.x);
        let r = self.r + WORDS_AT * 2.0 * (self.r - GAP);
        (
            r,
            (self.corner.way() * Vec2::angled((from + to) / 2.0)).angle(),
        )
    }
}

/// How far across and down the corners are from the centre of rings `d`
/// across on a page `width` wide: at the page's edges, but on a tablet no
/// farther than beside the rings.
pub(crate) fn corners(width: f32, d: f32) -> Vec2 {
    Vec2::new((width / 2.0).min(0.6 * d), d / 2.0 + OVER)
}

/// How far the rings' centre is under the top of their space, whose corners
/// are `half` across and down from it, and how far over it the top corners
/// are. `menu`: the middle of the menu's button, from the middle of the
/// space's top. On a phone the rings are as far across from it as down, and
/// the top corners as far too, so that the button there goes round it the
/// same on both sides (Chris, 30 Dec).
pub(crate) fn above(half: Vec2, menu: Option<Vec2>) -> (f32, f32) {
    let same = menu
        // (On a tablet it's beside the buttons, and with an error over the
        // rings it's over that.)
        .filter(|m| half.x < 0.6 * RING_MAX && m.y > 0.0)
        .map(|m| m.y - m.x)
        .filter(|&up| up >= half.x);
    match same {
        Some(up) => (up, half.x),
        None => (half.y, half.y),
    }
}

/// How wide the tiles are at the most, in a space `half` across and down
/// from the centre of rings `d` across, its top corners `top` over it.
pub(crate) fn width((half, top, d): (Vec2, f32, f32), round: bool) -> f32 {
    let of = |y| {
        Tile::new(Corner::TopLeft, (Vec2::new(half.x, y), d), round)
            .size
            .x
    };
    of(half.y).max(of(top))
}

/// Shows `buttons` in the corners of the space `half` across and down from
/// `c`, the centre of rings `d` across, and `top` up: the one tapped, or held long
/// enough, while `ready` (they have shown for a moment). `held` is when the
/// press on the held one began. `round`: "Rounder test buttons" is on.
/// `menu`: the middle of the menu's button. Also where a tap was that fell in
/// a button's rectangle but not on its tile: on the rings, which are Start
/// when ready.
pub(crate) fn show(
    ui: &mut egui::Ui,
    c: Pos2,
    (half, top, d): (Vec2, f32, f32),
    (buttons, round): (&[Button], bool),
    menu: Option<Pos2>,
    ready: bool,
    held: &mut Option<f64>,
) -> (Option<usize>, Option<Pos2>) {
    let mut pressed = None;
    let mut missed = None;
    let mut holding = false;
    let tile_of = |b: &Button| {
        let y = if b.corner.way().y < 0.0 { top } else { half.y };
        Tile::new(b.corner, (Vec2::new(half.x, y), d), round).round_menu(menu.map(|m| m - c))
    };
    let tiles: Vec<(Tile, &str)> = buttons
        .iter()
        .map(|b| (tile_of(b), b.words.as_str()))
        .collect();
    let size = words_size(d, &tiles, &mut |text, font| {
        ui.painter().layout_no_wrap(text, font, Color32::WHITE)
    });
    for (i, b) in buttons.iter().enumerate() {
        let tile = tile_of(b);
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
            egui::WidgetInfo::labeled(egui::WidgetType::Button, b.enabled, &b.words)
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
            match response.interact_pointer_pos() {
                Some(p) if !on(p) => missed = Some(p),
                _ => pressed = Some(i),
            }
        }
        let over = down || response.hover_pos().is_some_and(on);
        paint(ui, c, tile, b, (over, share), size);
    }
    if !holding {
        *held = None;
    }
    (pressed, missed)
}

/// Draws one: `over` under a finger (or the pointer), `share` of the
/// holding done, its words `size` large ([`words_size`]).
pub(crate) fn paint(
    ui: &egui::Ui,
    c: Pos2,
    tile: Tile,
    b: &Button,
    (over, share): (bool, f32),
    size: Option<f32>,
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
    let fill_in = |painter: &egui::Painter, fill: Color32| {
        if tile.menu.is_some() {
            fill_along(painter, c, &outline, fill);
        } else {
            fill_from(painter, c + tile.heart(), &outline, fill);
        }
    };
    fill_in(painter, fill);
    // How far the holding has come across it.
    let held = (share > 0.0).then(|| {
        let mut part = tile.bounds().translate(c.to_vec2());
        part.max.x = part.min.x + part.width() * share;
        painter.with_clip_rect(part.intersect(painter.clip_rect()))
    });
    if let Some(held) = &held {
        fill_in(held, color);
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
    let write = |painter: &egui::Painter, size: f32, ink: Color32| {
        for l in letters(tile, &b.words, size, &mut |text, font| {
            painter.layout_no_wrap(text, font, ink)
        }) {
            let at = c + l.at;
            let letter = painter.layout_no_wrap(l.chr.to_string(), words_font(size), ink);
            painter.add(TextShape::new(at, letter, ink).with_angle(l.angle));
        }
    };
    if let Some(size) = size {
        write(painter, size, ink);
        if let Some(held) = &held {
            // (White where the red has reached them.)
            write(held, size, Color32::WHITE);
        }
    }
}

/// A letter of a button's words: turned by `angle` about `at`, its top left
/// corner, from the rings' centre.
pub(crate) struct Letter {
    chr: char,
    at: Vec2,
    angle: f32,
    /// Its corners, from the top of a capital to the line it's on.
    corners: [Vec2; 4],
}

/// The words' font, `size` large.
fn words_font(size: f32) -> FontId {
    FontId::new(size, medium(1.0).family)
}

/// Lays text out on one line.
type Layout<'a> = dyn FnMut(String, FontId) -> Arc<egui::Galley> + 'a;

/// `text` at `size` along the ring on `tile`, upright: its bottom to the
/// ring in the top corners, its top in the bottom ones.
pub(crate) fn letters(tile: Tile, text: &str, size: f32, layout: &mut Layout<'_>) -> Vec<Letter> {
    use std::f32::consts::FRAC_PI_2;
    let font = words_font(size);
    let (r, middle) = tile.middle();
    let turn = if tile.corner.way().y > 0.0 { -1.0 } else { 1.0 };
    let line = layout(text.into(), font);
    let glyphs = line.rows.first().map_or(&[][..], |row| &row.glyphs);
    let width = glyphs.last().map_or(0.0, |g| g.pos.x + g.advance_width);
    let place = |g: &egui::epaint::text::Glyph| {
        let along = g.pos.x + (g.advance_width - width) / 2.0;
        let a = middle + turn * along / r;
        let rot = egui::emath::Rot2::from_angle(a + turn * FRAC_PI_2);
        // The middle of a capital there, on the ring's circle.
        let heart = Vec2::new(g.advance_width / 2.0, g.pos.y - CAPITAL * size / 2.0);
        let half = Vec2::new(g.advance_width, CAPITAL * size) / 2.0;
        let on = r * Vec2::angled(a);
        Letter {
            chr: g.chr,
            at: on - rot * heart,
            angle: rot.angle(),
            corners: [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y)| on + rot * (half * Vec2::new(x, y))),
        }
    };
    glyphs
        .iter()
        .filter(|g| !g.chr.is_whitespace())
        .map(place)
        .collect()
}

/// How large the words of `buttons` are by rings `d` across: as large as
/// all of them fit at, none when even [`WORDS_MIN`] is too large.
pub(crate) fn words_size(d: f32, buttons: &[(Tile, &str)], layout: &mut Layout<'_>) -> Option<f32> {
    // (`medium` has the phone's text size in it.)
    let mut size = medium(d * WORDS).size;
    for &(tile, text) in buttons {
        let outline = tile.outline();
        while !letters(tile, text, size, layout)
            .iter()
            .flat_map(|l| l.corners)
            .all(|p| inside(&outline, p, PAD))
        {
            size -= 0.25;
            if size < WORDS_MIN {
                return None;
            }
        }
    }
    Some(size)
}

/// Whether `p` is inside `outline`, `pad` or more from it.
fn inside(outline: &[Vec2], p: Vec2, pad: f32) -> bool {
    let mut within = false;
    for (i, &a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) {
            within = !within;
        }
        let side = b - a;
        let t = ((p - a).dot(side) / side.length_sq().max(1e-6)).clamp(0.0, 1.0);
        if (p - a - t * side).length() < pad {
            return false;
        }
    }
    within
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

/// Fills `outline`, which bends round the rings' centre `c` (none of it is in
/// sight of all the rest): in slices, each from its edge by the rings to the
/// one away from them.
fn fill_along(painter: &egui::Painter, c: Pos2, outline: &[Pos2], fill: Color32) {
    let mut mesh = egui::Mesh::default();
    for (near, far) in slices(c, outline) {
        let n = mesh.vertices.len() as u32;
        mesh.colored_vertex(near, fill);
        mesh.colored_vertex(far, fill);
        if n >= 2 {
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The nearest and farthest of `outline` from `c`, at angles across it.
fn slices(c: Pos2, outline: &[Pos2]) -> Vec<(Pos2, Pos2)> {
    const N: usize = 96;
    // Angles from the middle of its box, which it's all within a quarter
    // turn or so of.
    let ahead = (Rect::from_points(outline).center() - c).normalized();
    let at: Vec<Vec2> = (outline.iter())
        .map(|&p| Vec2::new((p - c).dot(ahead), (p - c).dot(ahead.rot90())))
        .collect();
    let (from, to) = at.iter().fold((f32::MAX, f32::MIN), |(a, b), p| {
        (a.min(p.angle()), b.max(p.angle()))
    });
    (0..=N)
        .filter_map(|k| {
            // (Not quite at its ends, where it may only be touched.)
            let t = (k as f32 / N as f32).clamp(1e-3, 1.0 - 1e-3);
            let way = Vec2::angled(from + (to - from) * t);
            let (mut near, mut far) = (f32::MAX, f32::MIN);
            for (i, &a) in at.iter().enumerate() {
                let b = at[(i + 1) % at.len()];
                let (sa, sb) = (way.rot90().dot(a), way.rot90().dot(b));
                if (sa > 0.0) != (sb > 0.0) {
                    let r = way.dot(a + (b - a) * (sa / (sa - sb)));
                    near = near.min(r);
                    far = far.max(r);
                }
            }
            let way = ahead * way.x + ahead.rot90() * way.y;
            (near <= far).then(|| (c + way * near, c + way * far))
        })
        .collect()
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
                    "New test",
                    "See the result",
                    "Delete hold",
                    "Finish",
                    "Resume at 12.10",
                    "Rejoin at 13.10",
                ] {
                    for (corner, round) in ALL.iter().flat_map(|&c| [(c, true), (c, false)]) {
                        let tile = Tile::new(corner, (half, d), round);
                        let case = format!("{text:?} at {scale} on {width}, {round}");
                        let size = words_size(d, &[(tile, text)], &mut |text, font| {
                            ctx.fonts_mut(|f| f.layout_no_wrap(text, font, Color32::WHITE))
                        })
                        .unwrap_or_else(|| panic!("{case} doesn't fit"));
                        assert!(size >= if d < 300.0 { 9.5 } else { 11.0 }, "{case}: {size}");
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

    /// Paused, Delete goes round the menu's button: clear of it and of the
    /// rings, all of it filled, and its words fit it.
    #[test]
    fn delete_goes_round_the_menus_button() {
        let area = |points: &[Pos2]| {
            let n = points.len();
            let twice: f32 = (0..n)
                .map(|i| (points[i], points[(i + 1) % n]))
                .map(|(a, b)| a.x * b.y - b.x * a.y)
                .sum();
            twice.abs() / 2.0
        };
        for (scale, round) in [(1.0, true), (1.0, false), (1.3, true), (1.3, false)] {
            let ctx = egui::Context::default();
            crate::ui::apply_theme(&ctx);
            crate::ui::set_text_sizes(&ctx, scale);
            let _ = ctx.run(egui::RawInput::default(), |_| {});
            for width in [288.0, 328.0, 379.0, 408.0, 430.0, 460.0, 480.0, 700.0] {
                let case = format!("{width}, {scale}, {round}");
                let (half, d) = space(width);
                // Where it is on the page: its lines as far from the top as
                // from the left; then from the rings' centre.
                let at = Vec2::new(26.0 - 16.0 - width / 2.0, 23.0 - 4.0);
                let (up, top) = above(half, Some(at));
                assert!(up - d / 2.0 <= 44.0, "{case}: the rings {up} down");
                let menu = at - Vec2::new(0.0, up);
                let corner = Vec2::new(half.x, top);
                let plain = Tile::new(Corner::TopLeft, (corner, d), round);
                let tile = plain.round_menu(Some(menu));
                assert_eq!(tile.menu.is_some(), width < 468.0, "{case}");
                // Each arm's end is one round, from the edge to the ring.
                if round {
                    for (end, at) in [
                        (tile.ends.x, Vec2::new(half.x - tile.size.x, top)),
                        (tile.ends.y, Vec2::new(top - tile.size.y, half.x)),
                    ] {
                        let c = at + end * Vec2::new(1.0, -1.0);
                        let off = c.length() - tile.r - end;
                        assert!(off.abs() < 0.1, "{case}: {off} off the ring");
                    }
                }
                // The same on both sides, on a phone.
                if width <= 408.0 {
                    let outline = tile.outline();
                    for p in &outline {
                        let q = Vec2::new(p.y, p.x);
                        let near = outline.iter().map(|o| (*o - q).length());
                        let near = near.fold(f32::MAX, f32::min);
                        assert!(near < 3.0, "{case}: {p:?} has none across from it");
                    }
                }
                let outline = tile.outline();
                for p in &outline {
                    assert!(p.length() >= d / 2.0 + GAP - 0.5, "{case}: {p:?}");
                    assert!(tile.bounds().expand(0.01).contains(p.to_pos2()), "{p:?}");
                    // (The three lines are 22 by 17.)
                    let off = (*p - menu).abs() - Vec2::new(11.0, 8.5);
                    assert!(off.max_elem() >= 4.0, "{case}: {p:?} by {menu:?}");
                }
                assert!(!tile.has(menu, 0.0), "{case}");
                let (r, a) = tile.middle();
                assert!(tile.has(r * Vec2::angled(a), 4.0), "{case}");
                let size = words_size(d, &[(tile, "Delete hold")], &mut |text, font| {
                    ctx.fonts_mut(|f| f.layout_no_wrap(text, font, Color32::WHITE))
                })
                .unwrap_or_else(|| panic!("{case} doesn't fit"));
                assert!(size >= if d < 300.0 { 8.0 } else { 11.0 }, "{case}: {size}");
                // The other corners are as they were.
                let other = Tile::new(Corner::TopRight, (corner, d), round);
                assert_eq!(other.round_menu(Some(menu)), other);
                // Its words are as far from the ring as all the others'.
                let bottom = Tile::new(Corner::BottomLeft, (half, d), round);
                assert_eq!(tile.middle().0, other.middle().0);
                assert_eq!(tile.middle().0, bottom.middle().0);
                let points: Vec<Pos2> = outline.iter().map(|p| p.to_pos2()).collect();
                if tile.menu.is_some() {
                    assert!(
                        area(&points)
                            < area(
                                &plain
                                    .outline()
                                    .iter()
                                    .map(|p| p.to_pos2())
                                    .collect::<Vec<_>>()
                            )
                    );
                    let slices = slices(Pos2::ZERO, &points);
                    let filled: f32 = slices
                        .windows(2)
                        .map(|w| area(&[w[0].0, w[0].1, w[1].1, w[1].0]))
                        .sum();
                    let all = area(&points);
                    assert!(
                        (filled / all - 1.0).abs() < 0.02,
                        "{case}: {filled} of {all}"
                    );
                }
            }
        }
        crate::ui::set_text_sizes(&egui::Context::default(), 1.0);
    }
}
