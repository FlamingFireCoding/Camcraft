//! What a contact at a jaw is at the face of the steel (#9505), asked only where the
//! reading in the film ([`scan`]) gives no word: this one can add a word, and takes
//! none away. The flat part is read from the
//! width at four depths behind the outermost point of the stock, so what a depth
//! adds (a bevel, a rounded corner) is taken off.
//! Provenance: our own design; the extrapolation is Aitken's delta-squared (1926).

use super::scan;
use crate::held_stock::{Range, TOL};

/// The depths behind the outermost point, mm: each is four times the one before.
const DEPTHS: [f64; 4] = [0.000125, 0.0005, 0.002, 0.008];
/// A flat of at least this width is a real one, mm.
const FLAT_MIN: f64 = 0.015;
/// A length from here to the limit is asked again, closer to the face, mm.
const NEAR_LIMIT: f64 = 0.9;
/// So much nearer to the face the depths are then.
const CLOSER: f64 = 1.0 / 64.0;
/// A flat that is read so much over the limit there is no small grip, mm: closer than this
/// the two are not told apart, and the word stays.
const OVER_THE_LIMIT: f64 = 0.005;
/// The places a piece is read at, about this far apart, mm, and at most this many.
const EVERY: (f64, usize) = (0.005, 400);

/// The flat part of the contact `piece`, mm, at the face; 0 where it begins at a
/// point. `deep(u, d)`: is there stock at `u`, `d` mm behind the steel?
pub(super) fn flat(piece: Range, deep: &impl Fn(f64, f64) -> bool) -> f64 {
    flat_within(piece, deep, 1.0)
}

/// [`flat`] from depths that are `near` times [`DEPTHS`].
fn flat_within(piece: Range, deep: &impl Fn(f64, f64) -> bool, near: f64) -> f64 {
    let long = piece.1 - piece.0;
    if !(long.is_finite() && long > 0.0) {
        return 0.0;
    }
    let n = ((long / EVERY.0).ceil() as usize).clamp(8, EVERY.1);
    let at: Vec<f64> = (0..n).map(|k| piece.0 + long * (k as f64 + 0.5) / n as f64).collect();
    // The outermost point of the stock in this piece, to its own place: an offset in it
    // would read a point as a flat.
    let begins = |u: f64, deepest: f64| {
        if !deep(u, deepest) {
            return f64::INFINITY;
        }
        // A face that is read too far in has stock before it: back to where that begins.
        let (mut air, mut steel) = (-0.05, deepest);
        for _ in 0..20 {
            if !deep(u, air) {
                break;
            }
            air -= 0.05;
        }
        for _ in 0..30 {
            let mid = 0.5 * (air + steel);
            if deep(u, mid) { steel = mid } else { air = mid }
        }
        steel
    };
    let (mut best, mut steel) = (piece.0, f64::INFINITY);
    for &u in &at {
        // Only a place that has stock before the best one so far can be further out.
        if deep(u, if steel.is_finite() { steel } else { TOL }) {
            let d = begins(u, if steel.is_finite() { steel } else { TOL });
            if d < steel {
                (best, steel) = (u, d);
            }
        }
    }
    if !steel.is_finite() {
        return 0.0;
    }
    let (mut lo, mut hi) = ((best - long / n as f64).max(piece.0), (best + long / n as f64).min(piece.1));
    for _ in 0..40 {
        let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        let (x, y) = (begins(a, steel + TOL), begins(b, steel + TOL));
        steel = steel.min(x).min(y);
        if x <= y { hi = b } else { lo = a }
    }
    let [at_once, a, b, c] = DEPTHS.map(|d| width(piece, &at, &|u| deep(u, steel + near * d)));
    let (first, then) = (b - a, c - b);
    // A width that grows faster with depth is that of a rounded corner: its root is taken
    // off. One that grows no faster than the depth, or ends, is taken off as a line.
    let flat = if then > first + 1e-5 { a - first * first / (then - first) } else { a - first.max(0.0) / 3.0 };
    // What begins at a point has a quarter or a half of it there, also a facet that is a
    // little tilted: a flat is the most of the width that is there at once.
    if flat >= near * FLAT_MIN && at_once >= 0.6 * a { flat } else { 0.0 }
}

/// How much of `piece` stands, read at the places `at`, each end then by halves.
fn width(piece: Range, at: &[f64], stands: &impl Fn(f64) -> bool) -> f64 {
    let end = |mut yes: f64, mut no: f64| {
        if stands(no) {
            return no;
        }
        for _ in 0..30 {
            let mid = 0.5 * (yes + no);
            if stands(mid) { yes = mid } else { no = mid }
        }
        yes
    };
    let on: Vec<bool> = at.iter().map(|&u| stands(u)).collect();
    let mut sum = 0.0;
    let mut from = None;
    for (k, &u) in at.iter().enumerate() {
        if !on.get(k).copied().unwrap_or(false) {
            continue;
        }
        if from.is_none() {
            let before = if k == 0 { piece.0 } else { at.get(k - 1).copied().unwrap_or(piece.0) };
            from = Some(end(u, before));
        }
        if !on.get(k + 1).copied().unwrap_or(false) {
            let after = at.get(k + 1).copied().unwrap_or(piece.1);
            sum += end(u, after) - from.take().unwrap_or(u);
        }
    }
    sum
}

/// The small grip that the contact `piece` has at the face, where the reading in the film
/// says nothing; `None` for a line or a round side, which gives no length.
pub(super) fn more(piece: Range, film: f64, deep: &impl Fn(f64, f64) -> bool) -> Option<f64> {
    let line = scan::outline(piece, film, deep);
    let flat = flat(piece, deep);
    if scan::on_a_circle(&line, flat) {
        return None;
    }
    if flat > 0.0 {
        // A corner of facets bends between the depths, and then too much is taken off: a
        // flat a little over the limit reads a little under it. Closer to the face no
        // facet of the corner ends, and the flat reads as it is.
        if flat > NEAR_LIMIT && flat <= super::ENOUGH {
            let closer = flat_within(piece, deep, CLOSER);
            if closer > super::ENOUGH + OVER_THE_LIMIT {
                return Some(closer);
            }
        }
        return Some(flat);
    }
    if scan::is_line(&line) && in_the_wall(&line, deep) { None } else { Some(piece.1 - piece.0) }
}

/// The radius of the round that a wide body holds, mm.
const ROUND: f64 = 0.499;

/// So far behind the outermost point a side is traced, mm ([`scan::outline`]).
const TRACED: f64 = 1.5;

/// Is there a round of 1.0 mm in the wall that the contact is of? It stands between the
/// two traced sides, with no step between them, and all between it and the outermost
/// point is stock: so a body across air, or behind a rib that stands out, does not count.
/// It reaches no deeper than the sides are traced, and not past an inward corner.
fn in_the_wall(line: &[Range], deep: &impl Fn(f64, f64) -> bool) -> bool {
    let Some((first, &tip)) = line.iter().enumerate().min_by(|a, b| a.1.1.total_cmp(&b.1.1)) else { return false };
    let mut lo = first;
    while lo > 0 && !step(line[lo], line[lo - 1], deep) {
        lo -= 1;
    }
    let mut hi = first;
    while hi + 1 < line.len() && !step(line[hi], line[hi + 1], deep) {
        hi += 1;
    }
    let ((lo, left), (hi, right)) = (inward(line, first, lo), inward(line, first, hi));
    let floor = (tip.1 + TRACED).min(left).min(right) + 0.01;
    let sides = (line[lo].0 - 0.02, line[hi].0 + 0.02);
    let solid = |u: f64, d: f64, r: f64| {
        deep(u, d)
            && (0..16).all(|k| {
                let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / 16.0).sin_cos();
                deep(u + r * cos, d + r * sin)
            })
    };
    // From the outermost point to the round, the round grows: its hull with that point.
    let joined = |u: f64, d: f64| {
        (2..10).all(|k| {
            let t = f64::from(k) / 10.0;
            solid(tip.0 + t * (u - tip.0), tip.1 + 0.002 + t * (d - tip.1 - 0.002), 0.96 * t * ROUND)
        })
    };
    (0..=20).any(|j| {
        let d = tip.1 + ROUND + 0.002 + 0.1 * f64::from(j);
        (-25..=25).any(|k| {
            let u = tip.0 + 0.1 * f64::from(k);
            u - ROUND >= sides.0 && u + ROUND <= sides.1 && d + ROUND <= floor && solid(u, d, ROUND) && solid(u, d, 0.5 * ROUND) && joined(u, d)
        })
    })
}

/// Where the side of `line` from `first` to `end` runs into an inward corner: the end of
/// the side there, and the depth of the corner. There the side goes back less than before
/// it, as a rib does that runs into a body behind; the side of one convex body never does.
/// With no such corner: `end`, and no depth.
fn inward(line: &[Range], first: usize, end: usize) -> (usize, f64) {
    /// The places before and after that the slope is taken over.
    const OVER: usize = 4;
    /// So much less of a slope is a corner: more than a read depth is off by.
    const BEND: f64 = 0.1;
    let at = |n: usize| if end < first { first - n } else { first + n };
    let count = end.abs_diff(first);
    for k in OVER..=count.saturating_sub(OVER) {
        let (before, here, after) = (line[at(k - OVER)].1, line[at(k)].1, line[at(k + OVER)].1);
        if (here - before) - (after - here) > BEND * OVER as f64 * scan::STEP {
            return (at(k + OVER), after);
        }
    }
    (end, f64::INFINITY)
}

/// Does the surface go back in a step between two places of its line, and not by a slope?
/// A slope changes less over a shorter way; a step keeps its height.
fn step(from: Range, to: Range, deep: &impl Fn(f64, f64) -> bool) -> bool {
    let by = (to.1 - from.1).abs();
    if by <= 0.001 {
        return false;
    }
    let begins = |u: f64| {
        let (mut air, mut steel) = (from.1.min(to.1) - 0.06, from.1.max(to.1) + 0.06);
        for _ in 0..16 {
            let mid = 0.5 * (air + steel);
            if deep(u, mid) { steel = mid } else { air = mid }
        }
        steel
    };
    let (mut a, mut b) = (from, to);
    for _ in 0..8 {
        let u = 0.5 * (a.0 + b.0);
        let mid = (u, begins(u));
        if (mid.1 - a.1).abs() >= (b.1 - mid.1).abs() { b = mid } else { a = mid }
    }
    (b.1 - a.1).abs() > 0.5 * by
}
