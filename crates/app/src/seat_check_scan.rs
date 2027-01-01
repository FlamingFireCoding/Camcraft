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
        let vs = places(over, wide.max(CELL));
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

/// Is the contact `piece`, `film` deep, the line of a round side or the corner of a body
/// that stands at an angle? Its width is then a number of the film and no length of a grip.
/// `deep(u, d)`: is there stock at `u`, `d` mm behind the face of the steel?
///
/// The stock is followed from the contact to each side, as far as its surface goes on with
/// no step. All is measured from its own outermost point, so a face that is read a part of
/// a film too far in or out changes nothing. Two things make such a contact:
/// - it draws back: at a tenth of a film it has less than most of the width that it has at
///   a whole film. A flat face has the same width, with bevelled corners most of it;
/// - a wide body comes to the steel there: a round of over 1.0 mm, or a corner of a right
///   angle that is over 1.5 mm wide. A thin leg, also a round one, is a small rest.
pub(super) fn draws_back(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool) -> bool {
    /// The step along the surface, mm.
    const STEP: f64 = 0.01;
    /// A surface that goes back by more than this in one step has a step there, mm.
    const JUMP: f64 = 5.0 * STEP;
    /// The wide body: over `.1` mm wide at most `.0` mm behind the outermost point.
    const WIDE: [Range; 2] = [(0.45, 1.0), (1.0, 1.5)];
    /// A flat with bevelled corners has more than this share of its width at once.
    const MOST: f64 = 0.7;
    if !has_length(piece) {
        return false;
    }
    let places = (0..=32).map(|k| piece.0 + (piece.1 - piece.0) * (f64::from(k) + 0.5) / 33.0);
    let first = places.filter_map(|u| Some((u, begins(&|d| deep(u, d), -JUMP, film)?))).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some(first) = first else { return false };
    let mut depths = vec![first.1];
    for side in [-STEP, STEP] {
        let (mut u, mut d) = first;
        for _ in 0..200 {
            u += side;
            let Some(next) = begins(&|d| deep(u, d), d - JUMP, d + JUMP) else { break };
            // Past the last depth that is asked for.
            if next - first.1 > WIDE[1].0 {
                break;
            }
            d = next;
            depths.push(d);
        }
    }
    let out = depths.iter().copied().fold(f64::INFINITY, f64::min);
    let wide = |to: f64| depths.iter().filter(|d| **d - out <= to).count() as f64 * STEP;
    wide(0.1 * TOL) < MOST * wide(TOL) && WIDE.iter().any(|w| wide(w.0) > w.1)
}

#[cfg(test)]
mod tests {
    use super::{CELL, draws_back, pieces, sum};
    use crate::held_stock::Range;

    /// The material is `solid`, over the whole width.
    fn read(solid: &[Range], range: Range) -> Vec<Range> {
        pieces(range, (0.0, 1.0), 1.0, |u, _| solid.iter().any(|r| r.0 <= u && u <= r.1))
    }

    #[test]
    fn no_part_of_a_contact_counts_twice_at_any_place_and_any_gap() {
        for gap in [0.001, 0.004, 0.009, 0.011, 0.02, 0.1] {
            for k in 0..97 {
                let x = -3.0 + 0.0137 * f64::from(k);
                let solid = [(x, x + 0.3), (x + 0.3 + gap, x + 0.5 + gap), (x + 0.5 + 2.0 * gap, x + 0.7 + 2.0 * gap)];
                let found = read(&solid, (-5.0, 5.0));
                assert!(found.windows(2).all(|w| w[0].1 <= w[1].0), "{gap} {x}: {found:?}");
                // A step can go over air that is under one step wide, and over no more.
                let air = if gap < CELL { 2.0 * gap } else { 0.0 };
                let left = sum(&found);
                assert!(left > 0.7 - 1e-6 && left < 0.7 + air + 1e-6, "{gap} {x}: {left} {found:?}");
            }
        }
    }

    #[test]
    fn an_empty_range_or_one_with_no_number_has_no_contact() {
        let (inf, nan) = (f64::INFINITY, f64::NAN);
        for bad in [(1.0, 0.0), (0.0, 0.0), (nan, 1.0), (0.0, nan), (nan, nan), (inf, -inf), (-inf, inf), (0.0, inf)] {
            assert!(pieces(bad, (0.0, 1.0), 1.0, |_, _| true).is_empty(), "{bad:?}");
            assert!(pieces((0.0, 0.5), bad, 1.0, |_, _| true).is_empty(), "{bad:?}");
        }
        // Shorter than the film that each end keeps free: read, in its own ends.
        let hair = pieces((0.0, 1e-4), (0.0, 1.0), 1.0, |_, _| true);
        assert!((sum(&hair) - 1e-4).abs() < 1e-9, "{hair:?}");
    }

    /// The contact that the surface `back` (how far behind the steel it is at `u`) has in a
    /// film of 0.02 mm, where the face is read `off` mm too far in.
    fn line(back: impl Fn(f64) -> f64, off: f64) -> bool {
        let deep = |u: f64, d: f64| back(u) <= d + off;
        let on: Vec<f64> = (-3000..3000).map(|k| 0.001 * f64::from(k)).filter(|u| deep(*u, 0.01)).collect();
        draws_back((on[0], on[on.len() - 1]), 0.02, &deep)
    }

    fn round(d: f64) -> impl Fn(f64) -> f64 {
        move |u| if 2.0 * u.abs() > d { f64::INFINITY } else { 0.5 * d - (0.25 * d * d - u * u).sqrt() }
    }

    #[test]
    fn a_round_and_a_corner_draw_back_wherever_the_face_is_read() {
        for off in [-0.008, 0.0, 0.006, 0.012] {
            for d in [1.2, 3.0, 6.0, 18.0, 19.05, 22.0, 40.0] {
                assert!(line(round(d), off), "{d} {off}");
            }
            for deg in [2.0_f64, 5.0, 30.0, 45.0, 60.0, 88.0] {
                let lean = deg.to_radians().tan();
                assert!(line(|u| if u < 0.0 { -u * lean } else { u / lean }, off), "{deg} {off}");
            }
        }
    }

    #[test]
    fn a_flat_or_a_thin_leg_does_not_draw_back() {
        for off in [-0.008, 0.0, 0.006, 0.012] {
            for half in [0.0127, 0.15, 0.48] {
                // Alone, with a wide body 0.03 and 0.3 mm behind it, and with bevelled corners.
                for body in [f64::INFINITY, 0.03, 0.3] {
                    assert!(!line(|u| if u.abs() <= half { 0.0 } else { body }, off), "{half} {body} {off}");
                }
                if half > 0.1 {
                    assert!(!line(|u| (u.abs() - half).max(0.0), off), "{half} bevelled {off}");
                }
            }
            for d in [0.3, 0.6, 0.9] {
                assert!(!line(round(d), off), "{d} {off}");
                let corner = d * std::f64::consts::FRAC_1_SQRT_2;
                assert!(!line(|u| if u.abs() > corner { f64::INFINITY } else { u.abs() }, off), "square {d} {off}");
            }
        }
    }
}
