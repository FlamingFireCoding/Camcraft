//! What a small contact is at the face of the steel (#9505): the line of a round
//! side or of a corner, a flat, or a thin rest. The flat part is read from the
//! width at three depths behind the outermost point of the stock, so what a depth
//! adds (a bevel, a rounded corner) is taken off.
//! Provenance: our own design; the extrapolation is Aitken's delta-squared (1926).

use crate::held_stock::{Range, TOL};

/// The three depths behind the outermost point, mm: each is four times the one before.
const DEPTHS: [f64; 3] = [0.0005, 0.002, 0.008];
/// A flat of at least this width is a real one, mm.
const FLAT_MIN: f64 = 0.015;
/// The places a piece is read at, about this far apart, mm, and at most this many.
const EVERY: (f64, usize) = (0.005, 400);

/// The flat part of the contact `piece`, mm, at the face; 0 where it begins at a
/// point. `deep(u, d)`: is there stock at `u`, `d` mm behind the steel?
pub(super) fn flat(piece: Range, deep: &impl Fn(f64, f64) -> bool) -> f64 {
    let long = piece.1 - piece.0;
    if !(long.is_finite() && long > 0.0) {
        return 0.0;
    }
    let n = ((long / EVERY.0).ceil() as usize).clamp(8, EVERY.1);
    let at: Vec<f64> = (0..n).map(|k| piece.0 + long * (k as f64 + 0.5) / n as f64).collect();
    // The outermost point of the stock in this piece.
    let (mut air, mut steel) = (-0.05, TOL);
    for _ in 0..20 {
        let mid = 0.5 * (air + steel);
        if at.iter().any(|&u| deep(u, mid)) { steel = mid } else { air = mid }
    }
    let [a, b, c] = DEPTHS.map(|d| width(piece, &at, &|u| deep(u, steel + d)));
    let (first, then) = (b - a, c - b);
    let flat = if first > 1e-5 && then - first > 1e-5 { a - first * first / (then - first) } else { a };
    if flat >= FLAT_MIN { flat } else { 0.0 }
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
