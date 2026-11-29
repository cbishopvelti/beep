//! The police roles' standards written on the Test page's rings
//! (`crate::police`), when the test shown is the UK police test and
//! Settings' "Role levels on the rings" is on ([`place`]).
//!
//! - **Where**: on the innermost ring (the whole test) every standard
//!   whose level the ring shows, inside that level's segment at the
//!   fraction of it the standard's shuttles are (where the fill is when the
//!   standard is reached); on the outer ring (the level being run) the
//!   standards of that level, at the end of the standard's shuttle (the gap
//!   between that shuttle's segment and the next: the text starts on the
//!   next).
//! - **How**: a tick across the band at each mark ([`TICK`]), and the
//!   label's text inside the band, centred on the ring's radius, a glyph at
//!   a time, each turned to the ring's tangent at its place, in the ring's
//!   width's [`FONT_OF_W`] (no text below [`FONT_MIN`]). A label runs
//!   clockwise from its mark; one whose middle is on the lower half (three
//!   to nine o'clock) is turned over, its glyphs from its far end back to
//!   the mark, tops to the centre, so that it reads left to right there
//!   too, as on a coin.
//! - **Cut**: a label ends at the next one's mark on its ring (or at
//!   twelve o'clock), less half the font's size: what doesn't fit is cut a
//!   character at a time, with nothing put after the cut (a "…" would
//!   take the room of two or three letters); with no room for a
//!   character, only its tick shows.
//! - **The gaps**: where a label's text (as drawn, after cutting) is over
//!   the gap between two segments, that gap isn't drawn ([`closed_gaps`];
//!   the Test page's segment painter meets the two segments under the
//!   text). The gap at a label's own mark stays.
//! - **Colour**: each glyph and tick dark or light, whichever reads better
//!   on what's under it ([`ink_on`]): the track, the plain fill, or the
//!   heart rate's colour there.
//!
//! All of it is pure layout (tested with the app's own fonts) but
//! [`paint`].

use crate::police;
use crate::tables::{self, Prog};
use egui::{Color32, FontId, Pos2, Vec2};
use std::f32::consts::{PI, TAU};

/// The tick at a label's mark: how thick, points.
pub const TICK: f32 = 1.5;
/// The labels' font, as a fraction of the ring's width: as large as fits
/// with a little air.
pub const FONT_OF_W: f32 = 0.7;
/// The smallest font written, points: on a ring too thin for it, only the
/// ticks show.
pub const FONT_MIN: f32 = 7.0;
/// The room left before the next label's mark, as a fraction of the font's
/// size.
const PAD: f32 = 0.5;
/// The room between a mark (its tick) and its text, as a fraction of the
/// font's size, besides half the tick.
const LEAD: f32 = 0.25;

/// The font for a ring `w` thick: `None` when it would be smaller than
/// [`FONT_MIN`].
pub fn font_size(w: f32) -> Option<f32> {
    Some(w * FONT_OF_W).filter(|&s| s >= FONT_MIN)
}

/// A ring's segments as the Test page draws them: `n` of them, with `gap`
/// (a fraction of a turn) between each two. Gap `k` (1 to `n`) is the one at
/// `k / n` of a turn, between segment `k - 1` and segment `k` (gap `n` is
/// at twelve o'clock).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segments {
    pub n: u32,
    pub gap: f32,
}

impl Segments {
    /// `n` segments on a ring of radius `r` with gaps `gap_px` points long
    /// (never more than 0.3 of a segment).
    pub fn new(n: u32, r: f32, gap_px: f32) -> Segments {
        Segments {
            n,
            gap: (gap_px / (r * TAU)).min(0.3 / n as f32),
        }
    }

    /// Segment `i`'s ends, from and to, in turns, its gaps all open.
    pub fn bounds(self, i: u32) -> (f32, f32) {
        let n = self.n as f32;
        (
            i as f32 / n + self.gap / 2.0,
            (i + 1) as f32 / n - self.gap / 2.0,
        )
    }

    /// Segment `i`'s ends with the gaps `closed` closed: each reaches to
    /// the middle of a closed gap beside it.
    pub fn ends(self, i: u32, closed: &[u32]) -> (f32, f32) {
        let (a0, a1) = self.bounds(i);
        let n = self.n as f32;
        (
            if closed.contains(&i) {
                i as f32 / n
            } else {
                a0
            },
            if closed.contains(&(i + 1)) {
                (i + 1) as f32 / n
            } else {
                a1
            },
        )
    }

    /// How far segment `i`'s fill reaches (`run` segments filled, and
    /// `into` of the next when `part`), in turns: its start ([`Self::ends`])
    /// or before when it has none.
    pub fn filled(self, i: u32, (run, into, part): (u32, f32, bool), closed: &[u32]) -> f32 {
        let (a0, a1) = self.bounds(i);
        let (e0, e1) = self.ends(i, closed);
        // (Filled whole across a closed gap at its end; with that gap open,
        // to where `into` takes it, as the rings always were.)
        let whole = i < run || (i == run && part && into >= 1.0 && e1 != a1);
        if whole {
            e1
        } else if i == run && part && into > 0.0 {
            a0 + (a1 - a0) * into
        } else {
            e0
        }
    }

    /// The segment `turn` is on (with the gaps `closed` closed), or `None`
    /// in a gap.
    pub fn at(self, turn: f32, closed: &[u32]) -> Option<u32> {
        let i = ((turn * self.n as f32).floor().max(0.0) as u32).min(self.n.saturating_sub(1));
        // Near an end, the segment either side.
        [i.checked_sub(1), Some(i), Some(i + 1)]
            .into_iter()
            .flatten()
            .filter(|&j| j < self.n)
            .find(|&j| {
                let (e0, e1) = self.ends(j, closed);
                (e0..=e1).contains(&turn)
            })
    }
}

/// A ring the labels go on: its radius, how thick it is and its segments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub r: f32,
    pub w: f32,
    pub seg: Segments,
}

/// A label's mark on a ring: where (a fraction of a turn clockwise from
/// twelve o'clock), whether that's at a gap (the outer ring's: the text
/// starts past it), and the label.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub at: f32,
    pub on_gap: bool,
    pub text: String,
}

/// The standards on the whole test's ring of `seg.n` levels (the police
/// test's): each whose level it shows, in its level's segment at the
/// fraction of it the standard's shuttles are.
pub fn inner_marks(seg: Segments) -> Vec<Mark> {
    let shuttles = tables::shuttles(tables::POLICE_COURSE, Prog::POLICE);
    police::labels()
        .into_iter()
        .filter(|l| l.level >= 1 && l.level <= seg.n)
        .filter_map(|l| {
            let of = *shuttles.get(l.level as usize - 1)?;
            let (a0, a1) = seg.bounds(l.level - 1);
            let into = (l.shuttle as f32 / of.max(1) as f32).clamp(0.0, 1.0);
            Some(Mark {
                at: a0 + (a1 - a0) * into,
                on_gap: false,
                text: l.text,
            })
        })
        .collect()
}

/// The standards of `level` on the level's ring of `seg.n` shuttles: each
/// at the end of its shuttle, the gap before the next segment (never past
/// twelve o'clock).
pub fn outer_marks(level: u32, seg: Segments) -> Vec<Mark> {
    police::level_labels(level)
        .into_iter()
        .map(|l| Mark {
            at: l.shuttle.min(seg.n) as f32 / seg.n.max(1) as f32,
            on_gap: true,
            text: l.text,
        })
        .collect()
}

/// The font the labels are measured and drawn in: its size, its line's
/// height, and the left edge of each character of a text as laid out, then
/// its whole width (one more than the characters).
pub struct Measure<'a> {
    pub size: Option<f32>,
    pub height: f32,
    pub edges: &'a dyn Fn(&str) -> Vec<f32>,
}

/// One glyph placed on a ring: its middle at `turn` on the ring's radius,
/// turned `angle` radians clockwise, `size` its advance and line height.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub ch: char,
    pub turn: f32,
    pub angle: f32,
    pub size: Vec2,
}

impl Glyph {
    /// Its middle, on a ring of radius `r` around `c`.
    pub fn centre(&self, c: Pos2, r: f32) -> Pos2 {
        c + r * dir(self.turn)
    }

    /// Its box's corners there.
    #[cfg(test)]
    pub fn corners(&self, c: Pos2, r: f32) -> [Pos2; 4] {
        let m = self.centre(c, r);
        let rot = egui::emath::Rot2::from_angle(self.angle);
        let h = self.size / 2.0;
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, y)| m + rot * Vec2::new(x * h.x, y * h.y))
    }
}

/// A label laid out on its ring.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Its mark, in turns.
    pub at: f32,
    /// What's written: the label, cut to fit; empty when nothing fits.
    pub text: String,
    /// Where the written text starts and ends, in turns (both the mark
    /// when nothing is written).
    pub from: f32,
    pub to: f32,
    /// Turned over (on the lower half).
    pub flipped: bool,
    pub glyphs: Vec<Glyph>,
}

/// The direction of a point `turn` round from twelve o'clock, clockwise
/// (on the screen, y down).
fn dir(turn: f32) -> Vec2 {
    let a = TAU * turn - TAU / 4.0;
    Vec2::new(a.cos(), a.sin())
}

/// Lays out the labels at `marks` on `ring`, in order round it.
pub fn layout(ring: Ring, marks: &[Mark], font: &Measure<'_>) -> Vec<Placed> {
    let per_turn = ring.r * TAU;
    let size = font.size.unwrap_or(FONT_MIN);
    let pad = PAD * size / per_turn;
    let mut marks: Vec<&Mark> = marks.iter().collect();
    marks.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut out = Vec::new();
    for (i, m) in marks.iter().enumerate() {
        let end = marks.get(i + 1).map_or(1.0, |n| n.at) - pad;
        let lead =
            (TICK / 2.0 + LEAD * size) / per_turn + if m.on_gap { ring.seg.gap / 2.0 } else { 0.0 };
        let from = m.at + lead;
        let room = (end - from) * per_turn;
        let text = if font.size.is_some() {
            fit(&m.text, room, font.edges)
        } else {
            String::new()
        };
        let edges = if text.is_empty() {
            vec![0.0]
        } else {
            (font.edges)(&text)
        };
        let width = edges.last().copied().unwrap_or(0.0);
        let (from, to) = if text.is_empty() {
            (m.at, m.at)
        } else {
            (from, from + width / per_turn)
        };
        let middle = (m.at + to) / 2.0;
        let flipped = !text.is_empty() && middle > 0.25 && middle < 0.75;
        let glyphs = text
            .chars()
            .zip(edges.windows(2))
            .filter(|(ch, _)| !ch.is_whitespace())
            .map(|(ch, e)| {
                let along = (e[0] + e[1]) / 2.0 / per_turn;
                let turn = if flipped { to - along } else { from + along };
                Glyph {
                    ch,
                    turn,
                    angle: TAU * turn + if flipped { PI } else { 0.0 },
                    size: Vec2::new(e[1] - e[0], font.height),
                }
            })
            .collect();
        out.push(Placed {
            at: m.at,
            text,
            from,
            to,
            flipped,
            glyphs,
        });
    }
    out
}

/// `text` as it fits in `room` points: whole, or cut a character at a
/// time (and any space or comma it then ends with), with nothing put after
/// the cut, so that a narrow place keeps as many letters as it can; empty
/// when not even a character fits.
fn fit(text: &str, room: f32, edges: &dyn Fn(&str) -> Vec<f32>) -> String {
    let width = |t: &str| edges(t).last().copied().unwrap_or(0.0);
    if width(text) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    for n in (1..chars.len()).rev() {
        let kept: String = chars[..n].iter().collect();
        let kept = kept.trim_end_matches([' ', ',']);
        if kept.is_empty() {
            continue;
        }
        if width(kept) <= room {
            return kept.to_string();
        }
    }
    String::new()
}

/// The gaps of `seg` (by number, [`Segments`]) that written text in
/// `placed` is over, in order: not the gap at a label's own mark, nor the
/// one at twelve o'clock.
pub fn closed_gaps(seg: Segments, placed: &[Placed]) -> Vec<u32> {
    let n = seg.n as f32;
    (1..seg.n)
        .filter(|&k| {
            let at = k as f32 / n;
            let (g0, g1) = (at - seg.gap / 2.0, at + seg.gap / 2.0);
            placed
                .iter()
                .any(|p| !p.text.is_empty() && (p.at - at).abs() > 1e-6 && g0 < p.to && g1 > p.from)
        })
        .collect()
}

/// The labels on the Test page's rings: the outer one (the level being
/// run, `level`) and the innermost (the whole test, as many levels as its
/// segments). None unless `on` (the setting) and the test is the police
/// test.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Labels {
    pub outer: Vec<Placed>,
    pub inner: Vec<Placed>,
}

/// Lays out [`Labels`] for a test with speeds `p` at `level`, on the
/// rings `outer` and `inner`.
pub fn place(
    on: bool,
    p: Prog,
    level: u32,
    outer: Ring,
    inner: Ring,
    font: &Measure<'_>,
) -> Labels {
    if !on || !p.is_police() {
        return Labels::default();
    }
    Labels {
        outer: layout(outer, &outer_marks(level, outer.seg), font),
        inner: layout(inner, &inner_marks(inner.seg), font),
    }
}

/// The relative luminance of `c` (WCAG's).
fn luminance(c: Color32) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// The labels' dark and light ink.
pub const DARK: Color32 = Color32::from_rgb(0x14, 0x16, 0x1a);
pub const LIGHT: Color32 = Color32::WHITE;

/// The contrast between two colours (WCAG's ratio, 1 to 21).
fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Dark or light ink, whichever has the more contrast on `under`.
pub fn ink_on(under: Color32) -> Color32 {
    ink_on_all(&[under])
}

/// Dark or light ink for a glyph over all of `under` (one straddling the
/// end of a fill, say): whichever reads better on the one it reads worst
/// on.
pub fn ink_on_all(under: &[Color32]) -> Color32 {
    let worst = |ink: Color32| {
        under
            .iter()
            .map(|&c| contrast(ink, c))
            .fold(f32::INFINITY, f32::min)
    };
    if worst(DARK) >= worst(LIGHT) {
        DARK
    } else {
        LIGHT
    }
}

/// The left edges of `text`'s characters as `font` lays it out, then its
/// width (see [`Measure`]).
pub fn edges(fonts: &mut egui::epaint::text::FontsView<'_>, text: &str, font: FontId) -> Vec<f32> {
    let galley = fonts.layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER);
    let mut out: Vec<f32> = Vec::new();
    for row in &galley.rows {
        for g in &row.glyphs {
            out.push(row.pos.x + g.pos.x);
        }
    }
    out.push(galley.size().x);
    out
}

/// Paints `placed` on a ring of radius `r`, `w` thick, around `c`: each
/// mark's tick, then each glyph, in the ink that reads on `under`'s colour
/// at its place (a turn): for a glyph, at its middle and both its sides
/// ([`ink_on_all`]).
pub fn paint(
    painter: &egui::Painter,
    c: Pos2,
    (r, w): (f32, f32),
    placed: &[Placed],
    size: Option<f32>,
    under: &dyn Fn(f32) -> Color32,
) {
    for p in placed {
        let d = dir(p.at);
        painter.line_segment(
            [c + (r - w / 2.0) * d, c + (r + w / 2.0) * d],
            egui::Stroke::new(TICK, ink_on(under(p.at))),
        );
    }
    let Some(size) = size else {
        return;
    };
    let font = FontId::proportional(size);
    for g in placed.iter().flat_map(|p| &p.glyphs) {
        let half = g.size.x / 2.0 / (r * TAU);
        let ink = ink_on_all(&[under(g.turn - half), under(g.turn), under(g.turn + half)]);
        let galley = painter.layout_no_wrap(g.ch.to_string(), font.clone(), ink);
        let rot = egui::emath::Rot2::from_angle(g.angle);
        let pos = g.centre(c, r) - rot * (galley.size() / 2.0);
        painter.add(egui::epaint::TextShape::new(pos, galley, ink).with_angle(g.angle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::test::geometry;

    /// The app's fonts, measuring at `size` (as `rings` does).
    fn with_font<R>(size: Option<f32>, f: impl FnOnce(&Measure<'_>) -> R) -> R {
        let ctx = egui::Context::default();
        crate::ui::apply_theme(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let px = size.unwrap_or(FONT_MIN);
        let font = FontId::proportional(px);
        let height = ctx.fonts_mut(|f| f.row_height(&font));
        let measure = |t: &str| ctx.fonts_mut(|f| edges(f, t, font.clone()));
        f(&Measure {
            size,
            height,
            edges: &measure,
        })
    }

    /// The Test page's rings `d` across: the outer one at `shuttles`, the
    /// innermost at `levels`.
    fn rings(d: f32, shuttles: u32, levels: u32) -> (Ring, Ring) {
        let g = geometry(d);
        (
            Ring {
                r: g.r_level,
                w: g.w,
                seg: Segments::new(shuttles, g.r_level, 2.0),
            },
            Ring {
                r: g.r_test,
                w: g.w,
                seg: Segments::new(levels, g.r_test, 2.0),
            },
        )
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn the_standards_go_where_they_are_reached() {
        // The whole test's ring at 10 levels: the ten standards, each in
        // its level's segment where its shuttles fill it to.
        let seg = Segments::new(10, 120.0, 2.0);
        let marks = inner_marks(seg);
        let want = [
            (5, 4, 9),
            (5, 7, 9),
            (5, 8, 9),
            (6, 3, 9),
            (6, 4, 9),
            (6, 8, 9),
            (7, 2, 10),
            (7, 6, 10),
            (9, 4, 10),
            (10, 5, 11),
        ];
        assert_eq!(marks.len(), 10);
        for (m, (l, s, of)) in marks.iter().zip(want) {
            let (a0, a1) = seg.bounds(l - 1);
            let at = a0 + (a1 - a0) * s as f32 / of as f32;
            assert!(close(m.at, at), "{}: {} not {at}", m.text, m.at);
            assert!(m.at > a0 && m.at < a1 && !m.on_gap);
        }
        assert_eq!(marks[0].text, "Officer, Marine unit, CBRN, Method of entry");
        assert_eq!(marks[1].text, "Dog handler, Mounted");
        assert_eq!(marks[9].text, "DI AFO");
        // Fewer levels shown than a standard needs: none for it.
        let eight = inner_marks(Segments::new(8, 120.0, 2.0));
        assert_eq!(eight.len(), 8);
        assert_eq!(eight.last().unwrap().text, "AFO");
        assert!(inner_marks(Segments::new(5, 120.0, 2.0)).len() == 3);
        assert!(inner_marks(Segments::new(4, 120.0, 2.0)).is_empty());
        // The level's ring at level 5 (9 shuttles): 5.4 at the gap after
        // the 4th, 5.7 and 5.8 at those after the 7th and 8th.
        let seg = Segments::new(9, 150.0, 2.0);
        let marks = outer_marks(5, seg);
        let at: Vec<f32> = marks.iter().map(|m| m.at).collect();
        assert_eq!(at, [4.0 / 9.0, 7.0 / 9.0, 8.0 / 9.0]);
        assert!(marks.iter().all(|m| m.on_gap));
        // The gap after the 4th: between segment 3 and segment 4.
        assert!(close(seg.bounds(3).1 + seg.gap / 2.0, at[0]));
        assert!(close(seg.bounds(4).0 - seg.gap / 2.0, at[0]));
        // Levels with none.
        assert!(outer_marks(1, Segments::new(7, 150.0, 2.0)).is_empty());
        assert!(outer_marks(8, Segments::new(10, 150.0, 2.0)).is_empty());
        // A standard on a level's last shuttle (none is) would be at twelve
        // o'clock's end, never past it.
        let m = outer_marks(5, Segments::new(4, 150.0, 2.0));
        assert!(m.iter().all(|m| m.at <= 1.0), "{m:?}");
    }

    #[test]
    fn a_label_is_cut_by_the_next_one() {
        with_font(font_size(15.0), |font| {
            let (outer, inner) = rings(340.0, 9, 10);
            let placed = layout(outer, &outer_marks(5, outer.seg), font);
            // 5.4's runs to 5.7's, a third of a turn: whole.
            assert_eq!(
                placed[0].text,
                "Officer, Marine unit, CBRN, Method of entry"
            );
            // 5.7's is cut by 5.8's, a shuttle on: its first letters, with
            // nothing put after them.
            let cut = &placed[1].text;
            assert!(cut.len() < "Dog handler, Mounted".len(), "{cut:?}");
            assert!("Dog handler, Mounted".starts_with(cut.as_str()));
            assert!(cut.chars().count() > 5, "{cut:?}");
            assert_eq!(placed[2].text, "Cyclist");
            // Each written text ends before the next mark, with room.
            for pair in placed.windows(2) {
                assert!(pair[0].to < pair[1].at, "{pair:?}");
            }
            assert!(placed.last().unwrap().to < 1.0);
            // The text starts past the gap at its mark, on the next
            // segment.
            assert!(placed[0].from > placed[0].at + outer.seg.gap / 2.0);
            // On the whole test's ring, 5.4's, a third of a level from
            // 5.7's, keeps its first letters; 5.7's, a shuttle from 5.8's,
            // and 6.3's, a shuttle from 6.4's, have no room for even one:
            // their ticks alone. 5.8's is cut.
            let placed = layout(inner, &inner_marks(inner.seg), font);
            let cut = &placed[0].text;
            assert!(cut.starts_with("Of") && cut.len() < 7, "{cut:?}");
            for p in [&placed[1], &placed[3]] {
                assert_eq!(p.text, "", "{p:?}");
                assert!(p.glyphs.is_empty());
                assert_eq!((p.from, p.to), (p.at, p.at));
            }
            let cut = &placed[2].text;
            assert!(cut.starts_with("Cy") && "Cyclist".starts_with(cut.as_str()));
            assert!(placed[2].to < placed[3].at);
            // The cut ones are the first letters of their roles.
            for (p, whole) in placed.iter().zip(crate::police::labels()) {
                assert!(whole.text.starts_with(p.text.as_str()), "{p:?}");
            }
            // The last runs to twelve o'clock: "DI AFO", whole.
            assert_eq!(placed[9].text, "DI AFO");
            assert!(placed[9].to < 1.0);
        });
        // A cut never ends with a comma or a space, and has nothing after it.
        let edges = |t: &str| (0..=t.chars().count()).map(|i| i as f32 * 5.0).collect();
        assert_eq!(
            fit("Dog handler, Mounted", 100.0, &edges),
            "Dog handler, Mounted"
        );
        assert_eq!(fit("Dog handler, Mounted", 65.0, &edges), "Dog handler");
        assert_eq!(fit("Dog handler, Mounted", 60.0, &edges), "Dog handler");
        assert_eq!(fit("Dog handler, Mounted", 55.0, &edges), "Dog handler");
        assert_eq!(fit("Dog handler, Mounted", 54.0, &edges), "Dog handle");
        assert_eq!(fit("Dog handler, Mounted", 5.0, &edges), "D");
        assert_eq!(fit("Dog handler, Mounted", 4.0, &edges), "");
    }

    #[test]
    fn labels_on_the_lower_half_are_turned_over() {
        let edges = |t: &str| (0..=t.chars().count()).map(|i| i as f32 * 6.0).collect();
        let font = Measure {
            size: Some(10.0),
            height: 12.0,
            edges: &edges,
        };
        let ring = Ring {
            r: 150.0,
            w: 15.0,
            seg: Segments::new(1, 150.0, 2.0),
        };
        let mark = |at: f32| Mark {
            at,
            on_gap: false,
            text: "ABC".into(),
        };
        // Near the top: clockwise, tops out; the first letter at the mark.
        let top = &layout(ring, &[mark(0.9)], &font)[0];
        assert!(!top.flipped);
        let turns: Vec<f32> = top.glyphs.iter().map(|g| g.turn).collect();
        assert!(turns.windows(2).all(|w| w[0] < w[1]), "{turns:?}");
        assert!(top.glyphs.iter().all(|g| close(g.angle, TAU * g.turn)));
        // On the lower half: the same span, the first letter at its far
        // end, turned over.
        let low = &layout(ring, &[mark(0.45)], &font)[0];
        assert!(low.flipped);
        let turns: Vec<f32> = low.glyphs.iter().map(|g| g.turn).collect();
        assert!(turns.windows(2).all(|w| w[0] > w[1]), "{turns:?}");
        assert!(low.glyphs.iter().all(|g| close(g.angle, TAU * g.turn + PI)));
        let width = (low.to - low.from) * ring.r * TAU;
        assert!((width - 18.0).abs() < 1e-2, "{width}");
        // At the bottom, turned over is upright and reads left to right.
        let bottom = &layout(ring, &[mark(0.49)], &font)[0];
        let c = Pos2::ZERO;
        let x: Vec<f32> = bottom
            .glyphs
            .iter()
            .map(|g| g.centre(c, ring.r).x)
            .collect();
        assert!(x.windows(2).all(|w| w[0] < w[1]), "{x:?}");
        assert!(
            bottom
                .glyphs
                .iter()
                .all(|g| (g.angle.rem_euclid(TAU)).min(TAU - g.angle.rem_euclid(TAU)) < 0.1)
        );
        // By its middle: from 0.24, a label that reaches past 0.25 by more
        // than it's before it turns over; one ending before 0.75 too.
        assert!(!layout(ring, &[mark(0.2)], &font)[0].flipped);
        assert!(layout(ring, &[mark(0.7)], &font)[0].flipped);
        assert!(!layout(ring, &[mark(0.76)], &font)[0].flipped);
    }

    #[test]
    fn the_gaps_close_under_the_text_only() {
        with_font(font_size(15.0), |font| {
            let (outer, inner) = rings(340.0, 9, 10);
            for ring in [outer, inner] {
                let marks = if ring == outer {
                    outer_marks(5, ring.seg)
                } else {
                    inner_marks(ring.seg)
                };
                let placed = layout(ring, &marks, font);
                let closed = closed_gaps(ring.seg, &placed);
                assert!(!closed.is_empty());
                for k in 1..=ring.seg.n {
                    let at = k as f32 / ring.seg.n as f32;
                    let under = placed.iter().any(|p| {
                        !p.text.is_empty()
                            && at + ring.seg.gap / 2.0 > p.from
                            && at - ring.seg.gap / 2.0 < p.to
                    });
                    let mark = placed.iter().any(|p| close(p.at, at));
                    assert_eq!(closed.contains(&k), under && !mark, "gap {k}");
                }
                // Never the gap at a mark.
                assert!(placed.iter().all(|p| {
                    !closed
                        .iter()
                        .any(|&k| close(k as f32 / ring.seg.n as f32, p.at))
                }));
            }
            // The level's ring at level 5: 5.4's text is over the gap
            // after shuttle 5 (it ends before the 6th's), never the one at
            // its mark, after the 4th; 5.7's and 5.8's are over none.
            let placed = layout(outer, &outer_marks(5, outer.seg), font);
            assert!(placed[0].from < 5.0 / 9.0 && placed[0].to > 5.0 / 9.0);
            assert!(placed[0].to < 6.0 / 9.0);
            assert_eq!(closed_gaps(outer.seg, &placed), [5]);
            // The whole test's ring at 10 levels: the gap between levels 5
            // and 6, under 5.8's cut text, and the one between 6 and 7,
            // under 6.8's; 5.4's few letters and 5.7's tick close none.
            let placed = layout(inner, &inner_marks(inner.seg), font);
            assert!(
                placed[2].from < 0.5 && placed[2].to > 0.5,
                "{:?}",
                placed[2]
            );
            assert_eq!(closed_gaps(inner.seg, &placed), [5, 6]);
            assert!(closed_gaps(inner.seg, &placed[..2]).is_empty());
        });
        // The segments meet at a closed gap, each reaching half of it.
        let seg = Segments::new(4, 100.0, 2.0);
        assert_eq!(seg.ends(1, &[]), seg.bounds(1));
        let (e0, e1) = seg.ends(1, &[1, 2]);
        assert!(close(e0, 0.25) && close(e1, 0.5));
        assert!(close(seg.ends(2, &[2]).0, 0.5));
        assert_eq!(seg.at(0.25, &[]), None);
        assert_eq!(seg.at(0.25, &[1]), Some(0));
        assert_eq!(seg.at(0.3, &[]), Some(1));
        // A fill reaches across a closed gap once its segment is run.
        assert!(close(seg.filled(1, (2, 0.0, true), &[2]), 0.5));
        assert!(close(seg.filled(2, (2, 0.0, true), &[2]), 0.5), "none yet");
        let (a0, a1) = seg.bounds(2);
        assert!(close(seg.filled(2, (2, 0.5, true), &[2]), (a0 + a1) / 2.0));
    }

    #[test]
    fn nothing_for_another_test_or_with_the_setting_off() {
        with_font(font_size(15.0), |font| {
            let (outer, inner) = rings(340.0, 9, 10);
            assert_eq!(
                place(false, Prog::POLICE, 5, outer, inner, font),
                Labels::default()
            );
            for p in [
                Prog::STANDARD,
                Prog::Preset(1),
                Prog::custom(8.5, 0.25).unwrap(),
            ] {
                assert_eq!(place(true, p, 5, outer, inner, font), Labels::default());
            }
            let on = place(true, Prog::POLICE, 5, outer, inner, font);
            assert_eq!((on.outer.len(), on.inner.len()), (3, 10));
            // Level 1 (ready): none on the level's ring.
            let (outer, _) = rings(340.0, 7, 10);
            assert!(
                place(true, Prog::POLICE, 1, outer, inner, font)
                    .outer
                    .is_empty()
            );
        });
    }

    /// The rings of every other test, or with the setting off, are drawn
    /// as they always were: no labels, so no gap closed, and the segments'
    /// ends and fills are the Test page's old painter's, to the bit.
    #[test]
    fn without_labels_the_segments_are_as_they_were() {
        with_font(font_size(15.0), |font| {
            let (outer, inner) = rings(340.0, 9, 10);
            for (on, p) in [(true, Prog::STANDARD), (false, Prog::POLICE)] {
                let none = place(on, p, 5, outer, inner, font);
                assert!(closed_gaps(outer.seg, &none.outer).is_empty());
                assert!(closed_gaps(inner.seg, &none.inner).is_empty());
            }
        });
        for n in [1u32, 2, 7, 9, 11, 13, 21] {
            for r in [52.5f32, 104.5, 125.5, 161.5] {
                // What the painter did before the labels.
                let gap = (2.0 / (r * TAU)).min(0.3 / n as f32);
                let seg = Segments::new(n, r, 2.0);
                assert_eq!(seg.gap.to_bits(), gap.to_bits());
                for i in 0..n {
                    let a0 = i as f32 / n as f32 + gap / 2.0;
                    let a1 = (i + 1) as f32 / n as f32 - gap / 2.0;
                    assert_eq!(seg.bounds(i), (a0, a1));
                    assert_eq!(seg.ends(i, &[]), (a0, a1));
                    for run in 0..=n {
                        for into in [0.0f32, 0.001, 0.37, 0.999, 1.0] {
                            for part in [false, true] {
                                let old = if i < run {
                                    a1
                                } else if i == run && part {
                                    a0 + (a1 - a0) * into
                                } else {
                                    a0
                                };
                                let new = seg.filled(i, (run, into, part), &[]);
                                assert_eq!(new.to_bits(), old.to_bits(), "{n} {i} {run} {into}");
                            }
                        }
                    }
                }
            }
        }
    }

    /// Every glyph's box inside its ring's band, at the sizes the rings
    /// can be; too thin a ring for the font: ticks, no text.
    #[test]
    fn the_glyphs_keep_inside_the_band() {
        for d in [120.0, 288.0, 340.0] {
            let w = geometry(d).w;
            with_font(font_size(w), |font| {
                for (shuttles, level) in [(9, 5), (9, 6), (10, 7), (10, 9), (11, 10)] {
                    let (outer, inner) = rings(d, shuttles, 13);
                    let labels = place(true, Prog::POLICE, level, outer, inner, font);
                    for (ring, placed) in [(outer, &labels.outer), (inner, &labels.inner)] {
                        assert!(!placed.is_empty());
                        for g in placed.iter().flat_map(|p| &p.glyphs) {
                            for p in g.corners(Pos2::ZERO, ring.r) {
                                let from_c = p.to_vec2().length();
                                assert!(
                                    from_c >= ring.r - ring.w / 2.0
                                        && from_c <= ring.r + ring.w / 2.0,
                                    "{d}: {:?} at {from_c} of {} ± {}",
                                    g.ch,
                                    ring.r,
                                    ring.w / 2.0
                                );
                            }
                        }
                        // A label's glyphs don't overlap one another.
                        for p in placed {
                            for pair in p.glyphs.windows(2) {
                                let apart = (pair[1].turn - pair[0].turn).abs() * ring.r * TAU;
                                assert!(apart + 0.01 >= (pair[0].size.x + pair[1].size.x) / 2.0);
                            }
                        }
                    }
                    if font.size.is_none() {
                        assert!(labels.inner.iter().all(|p| p.text.is_empty()), "{d}");
                    }
                }
                if d >= 288.0 {
                    assert!(font.size.is_some_and(|s| (s - 0.7 * w).abs() < 1e-4), "{d}");
                    assert!(font.height < w, "{d}: {} in {w}", font.height);
                } else {
                    assert_eq!(font.size, None, "{d}: {w} is too thin to write in");
                }
            });
        }
    }

    #[test]
    fn the_ink_reads_on_what_is_under_it() {
        assert_eq!(ink_on(Color32::WHITE), DARK);
        assert_eq!(ink_on(Color32::from_gray(0xe0)), DARK);
        assert_eq!(ink_on(Color32::BLACK), LIGHT);
        assert_eq!(ink_on(Color32::from_gray(0x30)), LIGHT);
        assert_eq!(ink_on(crate::ui::AMBER), DARK);
        // Over two colours, the one that reads on both: light over the
        // dark theme's track and the fill (dark is lost on the track).
        let dark_track = Color32::from_gray(0x2a);
        assert_eq!(ink_on(crate::ui::ACCENT), DARK);
        assert_eq!(ink_on_all(&[dark_track, crate::ui::ACCENT]), LIGHT);
        assert_eq!(
            ink_on_all(&[Color32::from_gray(0xe2), crate::ui::ACCENT]),
            DARK
        );
        // Whichever has the more contrast, on any colour.
        for c in [
            crate::ui::ACCENT,
            crate::ui::GREEN,
            crate::ui::RED,
            Color32::from_gray(0x77),
        ] {
            let l = luminance(c);
            let ratio = |k: Color32| (l.max(luminance(k)) + 0.05) / (l.min(luminance(k)) + 0.05);
            assert!(ratio(ink_on(c)) >= ratio(DARK).min(ratio(LIGHT)), "{c:?}");
            assert!(
                ratio(ink_on(c)) >= ratio(DARK).max(ratio(LIGHT)) - 1e-6,
                "{c:?}"
            );
        }
    }
}
