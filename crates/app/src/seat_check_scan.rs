//! The length of a contact on a stock that an operation cut (#8587, #9489): its
//! edges are in no list, so they are looked for on a lattice, and each end is then
//! read exactly. What this finds is there: no gap of air wider than half a film is
//! counted. What it does not find can be there: the caller says that the length is
//! not known when it finds nothing.
//! Provenance: our own design over the exact point reads of `stock_sim`; bisection
//! is textbook.

use crate::held_stock::{Range, TOL};

/// The steps of the lattice, mm: the second one is read only when the first one finds
/// a small contact, or none.
const STEPS: [f64; 2] = [0.25, 0.03125];
/// The step along a contact that was found, mm.
const CELL: f64 = TOL / 2.0;
/// So far inside each end of the width it is read too, mm: the end itself is no place to read.
const RIM: f64 = 1e-6;

/// Is there anything in `range`? An end that is no number, or an upper end that is not
/// over the lower one, leaves nothing to read.
pub(super) fn has_length(range: Range) -> bool {
    range.0.is_finite() && range.1.is_finite() && range.1 > range.0
}

/// The places of a lattice of `step` in `range`, with one just inside each end. An empty
/// range has none.
fn places(range: Range, step: f64) -> Vec<f64> {
    if !has_length(range) {
        return Vec::new();
    }
    let n = ((range.1 - range.0) / step).ceil().max(1.0) as usize;
    let mut out: Vec<f64> = (1..n).map(|k| range.0 + step * k as f64).collect();
    out.extend([range.0 + 0.5 * TOL, range.1 - 0.5 * TOL].map(|v| v.clamp(range.0, range.1)));
    out.sort_by(f64::total_cmp);
    out
}

/// The pieces of the contact in `range`, until they are `enough` together.
/// `stands(u, v)`: is there a contact at the place `u` along and `v` over the width?
pub(super) fn pieces(range: Range, over: Range, enough: f64, stands: impl Fn(f64, f64) -> bool) -> Vec<Range> {
    let mut out: Vec<Range> = Vec::new();
    // Over the width: the eighths first, and the lattice when they find nothing.
    for (step, wide) in [(STEPS[0], (over.1 - over.0) / 8.0), (STEPS[0], STEPS[0]), (STEPS[1], STEPS[0])] {
        let mut vs = places(over, wide.max(CELL));
        // The whole depth too: a corner is widest where the film ends, over 0.04 mm there.
        if has_length(over) {
            vs.extend([over.0 + RIM, over.1 - RIM].map(|v| v.clamp(over.0, over.1)));
        }
        let on = |u: f64| vs.iter().any(|&v| stands(u, v));
        out.clear();
        for u in places(range, step) {
            if out.iter().any(|r| r.0 <= u && u <= r.1) || !on(u) {
                continue;
            }
            // The places go up, so the piece before this one ends below it. The way back
            // stops there: a step over a hair of air does not count that piece again.
            let before = out.last().map_or(range.0, |r| r.1);
            out.push((end(&on, u, before, enough), end(&on, u, range.1, enough)));
            if sum(&out) > enough {
                return out;
            }
        }
    }
    out
}

/// The end of the contact that stands at `from`, on the way to `to`. Past `enough` it
/// is looked for no further.
fn end(on: &impl Fn(f64) -> bool, from: f64, to: f64, enough: f64) -> f64 {
    let side = if to < from { -1.0 } else { 1.0 };
    let (mut yes, mut no) = (from, None);
    while (to - yes) * side > 0.0 && (yes - from) * side <= enough {
        let next = yes + side * CELL.min((to - yes) * side);
        if !on(next) {
            no = Some(next);
            break;
        }
        yes = next;
    }
    let Some(mut no) = no else { return yes };
    for _ in 0..30 {
        let mid = 0.5 * (yes + no);
        if on(mid) { yes = mid } else { no = mid }
    }
    yes
}

/// The length of `pieces` together.
pub(super) fn sum(pieces: &[Range]) -> f64 {
    pieces.iter().map(|r| r.1 - r.0).sum()
}

/// The depth where the stock begins at one place, between `lo`, where it does not stand,
/// and `hi`; `None` when it does not stand at `hi`.
fn begins(deep: &impl Fn(f64) -> bool, lo: f64, hi: f64) -> Option<f64> {
    if !deep(hi) {
        return None;
    }
    if deep(lo) {
        return Some(lo);
    }
    let (mut no, mut yes) = (lo, hi);
    for _ in 0..12 {
        let mid = 0.5 * (no + yes);
        if deep(mid) { yes = mid } else { no = mid }
    }
    Some(yes)
}

/// The step along a surface that is followed, mm.
const STEP: f64 = 0.01;

/// So far behind its outermost point a surface is followed, mm.
const DEEPEST: f64 = 2.0;

/// Does the surface go back in a step between two places, and not by a slope? `at`: the
/// place between them, the depth before and the depth after. A slope is about half way
/// there; a step is at one of the two depths.
fn is_step(deep: &impl Fn(f64, f64) -> bool, (u, from, to): (f64, f64, f64)) -> bool {
    let by = to - from;
    by > 0.5 * TOL && begins(&|d| deep(u, d), from - TOL, to + TOL).is_none_or(|mid| mid - from < 0.2 * by || to - mid < 0.2 * by)
}

/// The surface at the contact `piece`, `film` deep: each place, in order, with its depth
/// behind the face of the steel. `deep(u, d)`: is there stock at `u`, `d` mm behind it?
/// It is followed from its outermost point to each side as far as it goes on with no step,
/// for 4 mm, and until it is over [`DEEPEST`] behind that point.
fn outline(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool, jaw: bool) -> Vec<Range> {
    /// A surface that goes back by more than this in one step has a step there, mm.
    const JUMP: f64 = 5.0 * STEP;
    if !has_length(piece) {
        return Vec::new();
    }
    let places = (0..=32).map(|k| piece.0 + (piece.1 - piece.0) * (f64::from(k) + 0.5) / 33.0);
    // A face that is read too far in has stock before it: back to where that begins.
    let air = |u: f64| (1..=20).map(|k| -JUMP * f64::from(k)).find(|&d| !deep(u, d)).unwrap_or(-JUMP);
    let first = places.filter_map(|u| Some((u, begins(&|d| deep(u, d), air(u), film)?))).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some(first) = first else { return Vec::new() };
    let mut out = vec![first];
    for side in [-STEP, STEP] {
        let (mut u, mut d) = first;
        for _ in 0..400 {
            u += side;
            let Some(next) = begins(&|d| deep(u, d), d - JUMP, d + JUMP) else { break };
            // On a top a wall goes up: it is followed less far, and no step is looked for.
            if next - first.1 > if jaw { DEEPEST } else { 1.5 } || (jaw && is_step(deep, (u - 0.5 * side, d, next))) {
                break;
            }
            d = next;
            out.push((u, d));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// What the contact `piece`, `film` deep, is: `None` for the line of a round side or of
/// a corner, whose width is a number of the film and no length of a grip; else its
/// length at the face. `edge`: a stock that stands on its edge on a top has no other
/// word, so there the line must be that of a round side ([`blunt`]).
///
/// All is measured from the outermost point of the stock itself, so a face that is read a
/// part of a film too far in or out changes nothing.
pub(super) fn length(piece: Range, film: f64, (top, edge): (bool, bool), deep: &impl Fn(f64, f64) -> bool) -> Option<f64> {
    let line = outline(piece, film, deep, !top);
    // On a top the depth is the height, and the contact has its own width: no flat is read.
    let flat = if top { 0.0 } else { super::face::flat(piece, deep) };
    // A round of a model has a flat at the steel: only the circle answers for it.
    if on_a_circle(&line, flat) {
        return None;
    }
    if flat > 0.0 {
        return Some(flat);
    }
    let round = !edge || blunt(&line);
    // A wall of a top goes straight up: a line draws back, and a wall does not.
    if round && (!top || draws_back(&line)) && is_line(&line, deep, !top) { None } else { Some(piece.1 - piece.0) }
}

/// Has the surface `line` at a tenth of a film less than most of the width that it has at
/// a whole film?
fn draws_back(line: &[Range]) -> bool {
    let first = outermost(line).1;
    let wide = |to: f64| line.iter().filter(|p| p.1 - first <= to).count() as f64 * STEP;
    wide(0.1 * TOL) < 0.7 * wide(TOL)
}

/// Does the surface `line` go back to a wide body?
///
/// - a wide body comes to the steel there: its side is over 1.0 mm wide 0.45 mm behind the
///   outermost point, or over 1.5 mm at 1.0 mm;
/// - at a jaw also over 1.0 mm at 2.0 mm and still growing (an edge of 30 degrees and more),
///   with no step on the way, and that body is thick: it holds a round of 1.0 mm. A thin rib that stands at
///   an angle has a side that is as wide, and holds none.
fn is_line(line: &[Range], deep: &impl Fn(f64, f64) -> bool, jaw: bool) -> bool {
    /// The wide body: over `.1` mm wide at most `.0` mm behind the outermost point.
    const WIDE: [Range; 2] = [(0.45, 1.0), (1.0, 1.5)];
    let first = outermost(line);
    let wide = |to: f64| line.iter().filter(|p| p.1 - first.1 <= to).count() as f64 * STEP;
    // A thin leg has parallel sides: its width stops, and that of an edge grows on.
    let edge = jaw && wide(DEEPEST) > 1.0 && wide(DEEPEST) >= 1.5 * wide(1.0);
    (edge || WIDE.iter().any(|w| wide(w.0) > w.1)) && (!jaw || thick(first, deep))
}

/// The outermost point of the surface `line`.
fn outermost(line: &[Range]) -> Range {
    line.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0.0, 0.0))
}

/// Does the stock behind the point `at` hold a round of 1.0 mm, that begins at most 2 mm
/// behind it?
fn thick(at: Range, deep: &impl Fn(f64, f64) -> bool) -> bool {
    const R: f64 = 0.499;
    let solid = |u: f64, d: f64| {
        let ring = |r: f64, n: u32| (0..n).all(|k| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos();
            deep(u + r * cos, d + r * sin)
        });
        deep(u, d) && ring(R, 16) && ring(0.5 * R, 8)
    };
    (0..=20).any(|j| {
        let d = at.1 + R + 0.1 * f64::from(j);
        (0..=20).any(|k| solid(at.0 + 0.2 * f64::from(k), d) || (k > 0 && solid(at.0 - 0.2 * f64::from(k), d)))
    })
}

/// Is the surface `line` at most 0.3 mm behind its outermost point 0.5 mm to each side? A
/// round of a model can touch with a corner: its sides go back by 30 degrees at most (12
/// facets), and one side of a right angle by 45 or more.
fn blunt(line: &[Range]) -> bool {
    /// So far to each side of the outermost point, mm, the surface is at most `.1` behind it.
    const BLUNT: Range = (0.5, 0.3);
    let first = outermost(line);
    let side = |to: f64| line.iter().any(|p| (p.0 - first.0 - to).abs() <= 0.6 * STEP && p.1 - first.1 <= BLUNT.1);
    side(BLUNT.0) && side(-BLUNT.0)
}

/// The part of the surface `line` that is at most a film behind its outermost point. Each end
/// is between two places of the line, where the surface goes through the film.
fn in_the_film(line: &[Range]) -> Range {
    let film = line.iter().map(|p| p.1).fold(f64::INFINITY, f64::min) + TOL;
    let end = |last: Option<usize>, next: Option<usize>| {
        let inside = last.and_then(|k| line.get(k))?;
        let through = next.and_then(|k| line.get(k)).filter(|o| o.1 > film).map_or(0.0, |o| (o.0 - inside.0) * (film - inside.1) / (o.1 - inside.1));
        Some(inside.0 + through)
    };
    let (lo, hi) = (line.iter().position(|p| p.1 <= film), line.iter().rposition(|p| p.1 <= film));
    end(lo, lo.and_then(|k| k.checked_sub(1))).zip(end(hi, hi.map(|k| k + 1))).unwrap_or((0.0, 0.0))
}

/// Does the surface `line` lie on one circle, of a round of any size from 2 mm on? The
/// contact is what stands at most a film behind its outermost point, wherever the steel is
/// read. It can be one flat: a flat of the width `w` stands `w * w / 8 r` inside its circle,
/// and no flat of a round stands further in. A leg with a wide body behind it is further
/// from each circle than that. A flat with a bevel at each side is a piece of a round only
/// when the surface turns there as in one of 12 facets or more.
fn on_a_circle(line: &[Range], flat: f64) -> bool {
    /// The smallest circle, its radius in mm: that in the flats of a round of 2 mm with 12
    /// facets, `cos 15`. The circle that fits such a round is between its flats and corners.
    const LEAST: f64 = 0.9659;
    /// The rounding of a surface that is read, mm.
    const READ: f64 = 0.003;
    /// A flat of a round of 12 facets, in parts of its radius: `2 tan 15`.
    const FLAT: f64 = 0.536;
    /// What a film adds to the width of such a flat, mm: `2 * 0.02 / tan 30`.
    const FILM: f64 = 2.0 * TOL * 1.733;
    let at = in_the_film(line);
    if !has_length(at) {
        return false;
    }
    let (mid, w) = (0.5 * (at.0 + at.1), at.1 - at.0);
    // The flat at the steel and two more at each side of it, as far as the surface is followed.
    let side = (2.5 * w).clamp(0.5, 2.5);
    let low = outermost(line).1;
    let near: Vec<Range> = line.iter().copied().filter(|p| (p.0 - mid).abs() <= side && p.1 - low <= 1.5).map(|p| (p.0 - mid, p.1)).collect();
    let Some((u, d, r)) = circle(&near) else { return false };
    // So far to each side it is followed: a surface that ends sooner is that of a leg.
    let far = side.min(0.7 * r) - 2.0 * STEP;
    let goes_on = near.first().is_some_and(|p| p.0 <= -far) && near.last().is_some_and(|p| p.0 >= far);
    let off = near.iter().map(|p| ((p.0 - u).hypot(p.1 - d) - r).abs()).fold(0.0, f64::max);
    // No flat of a round stands further in than its own width says. A leg with a flat and
    // rounded corners does.
    let stands = if flat > 0.0 { flat } else { w };
    r >= LEAST && w <= FLAT * r + FILM && d > 0.0 && goes_on && off <= stands * stands / (8.0 * r) + READ
}

/// The circle through `points` with the least squares of its equation: the middle and the
/// radius. `None` for points on a straight line, or too few.
fn circle(points: &[Range]) -> Option<(f64, f64, f64)> {
    let n = points.len() as f64;
    if points.len() < 8 {
        return None;
    }
    let mean = |f: &dyn Fn(&Range) -> f64| points.iter().map(f).sum::<f64>() / n;
    let (mu, md) = (mean(&|p| p.0), mean(&|p| p.1));
    let of = |p: &Range| (p.0 - mu, p.1 - md, (p.0 - mu).powi(2) + (p.1 - md).powi(2));
    let (uu, dd, ud) = (mean(&|p| of(p).0.powi(2)), mean(&|p| of(p).1.powi(2)), mean(&|p| of(p).0 * of(p).1));
    let (uz, dz) = (mean(&|p| of(p).0 * of(p).2), mean(&|p| of(p).1 * of(p).2));
    let det = uu * dd - ud * ud;
    if !det.is_finite() || det <= 1e-12 {
        return None;
    }
    let (a, b) = (0.5 * (uz * dd - dz * ud) / det, 0.5 * (dz * uu - uz * ud) / det);
    let r = (a * a + b * b + uu + dd).sqrt();
    r.is_finite().then_some((a + mu, b + md, r))
}

#[cfg(test)]
#[path = "seat_check_scan_tests.rs"]
mod tests;
