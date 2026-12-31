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

/// The places of a lattice of `step` in `range`, with one just inside each end.
fn places(range: Range, step: f64) -> Vec<f64> {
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
            out.push((end(&on, u, range.0, enough), end(&on, u, range.1, enough)));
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
