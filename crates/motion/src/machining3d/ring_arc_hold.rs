//! #8881: a ring arc of the 3-D rough stays in the level's cutter-centre
//! area, or its run stays chords. The arc fit (`fit_arcs_sided`) bounds
//! each vertex's side and each chord's bow at the fit tolerance, and that
//! tolerance is the verifier's whole gouge allowance (0.01 mm). Where a
//! ring runs along the area's edge and the edge bends away from the area
//! (a corner of the area seen from outside it), the arc bows past its
//! chords out of the area, toward the part. At stock to leave 0 that bow
//! (0.009 mm on the issue's boss) came on top of the offset's own round
//! join chords (up to 0.005 mm inside the true offset), so the cut reached
//! 0.0136 mm past the finish surface and `verify` held the program.
//!
//! Each fitted arc is traced against the area it was planned in. An arc
//! whose trace leaves the area by more than [`ARC_AREA_SLACK`] plus the
//! radial stock to leave posts its vertices as lines instead: the points
//! the plan proved, and the level's arc note counts it among the arcs that
//! could not be proved inside the area. A positive leave is room the arc
//! may spend, so a rough with a leave keeps the arcs it had.
//!
//! Provenance: sampling a circular arc at a bounded sagitta and the
//! point-to-segment distance (elementary plane geometry); no vendor
//! material consulted.

use crate::geo2d::{Point2, Region};
use crate::machining2d::Seg;

/// How far a ring arc may stand outside the cutter-centre area at stock
/// to leave 0, in mm: one micron, ten times under the verifier's 0.01 mm
/// and a thousand lattice units over the area's own rounding.
pub(super) const ARC_AREA_SLACK: f64 = 1e-3;

/// The most an arc's trace bows between two of its samples, in mm; added
/// to every reading.
const TRACE_SAG: f64 = 1e-5;

/// Most even samples one arc is read at. A longer arc (a half turn past
/// about r 136 mm) is read coarser and its larger bow between samples is
/// added to its reading instead: 0.00004 mm for a half turn at r 500 mm.
const TRACE_MAX: usize = 4096;

/// `segs` (the fit of `pass`) with every arc that leaves `center` by more
/// than [`ARC_AREA_SLACK`] plus `leave` (the radial stock to leave, a
/// negative one counted 0) put back as the lines of its own vertex run,
/// each counted in `held`. Every arc ends on a pass vertex, so the lines
/// chain exactly. Segments that do not map back onto the pass (never
/// expected) hold every arc: the pass posts as its own vertices.
pub(super) fn hold_in_area(center: &Region, leave: f64, pass: &[Point2], segs: Vec<Seg>, held: &mut usize) -> Vec<Seg> {
    let slack = ARC_AREA_SLACK + if leave.is_finite() { leave.max(0.0) } else { 0.0 };
    let arcs = segs.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
    match judge(center, slack, pass, segs) {
        Some((out, n)) => {
            *held += n;
            out
        }
        None => {
            *held += arcs;
            vec![Seg::Line(pass.get(1..).unwrap_or(&[]).to_vec())]
        }
    }
}

/// [`hold_in_area`]'s walk of `segs` along `pass`: the segments and how
/// many arcs it held, or None when a segment does not map back onto the
/// pass (an arc ends off it, a line leaves it, or the walk stops short).
fn judge(center: &Region, slack: f64, pass: &[Point2], segs: Vec<Seg>) -> Option<(Vec<Seg>, usize)> {
    let mut out = Vec::with_capacity(segs.len());
    let (mut at, mut held) = (0usize, 0usize);
    for seg in segs {
        match &seg {
            Seg::Arc { center: c, ccw, to } => {
                let from = *pass.get(at)?;
                let e = (at + 1..pass.len()).find(|&k| pass[k] == *to)?;
                let run = &pass[at + 1..=e];
                at = e;
                // A reading that is not a number holds the arc too.
                let keeps = |gap: f64| gap <= slack;
                if !keeps(outside(center, from, *c, *ccw, *to, slack)) {
                    held += 1;
                    out.push(Seg::Line(run.to_vec()));
                    continue;
                }
            }
            Seg::Line(qs) => {
                if pass.get(at + 1..=at + qs.len())? != qs.as_slice() {
                    return None;
                }
                at += qs.len();
            }
        }
        out.push(seg);
    }
    (at + 1 >= pass.len()).then_some((out, held))
}

/// How far the arc from `from` to `to` about `c` (counter-clockwise when
/// `ccw`) stands outside `center` at most, in mm (0 inside): read at even
/// samples and where each of the area's own corners near the arc faces
/// it, so a corner that pokes over the arc between two samples is read
/// too. A reading over `limit` only says it is over. Infinity when the arc
/// cannot be read.
pub(super) fn outside(center: &Region, from: Point2, c: Point2, ccw: bool, to: Point2, limit: f64) -> f64 {
    let r = (from.x - c.x).hypot(from.y - c.y);
    let (t0, t1) = ((from.y - c.y).atan2(from.x - c.x), (to.y - c.y).atan2(to.x - c.x));
    let sweep = if ccw { t1 - t0 } else { t0 - t1 }.rem_euclid(std::f64::consts::TAU);
    if !(r.is_finite() && r > TRACE_SAG && sweep.is_finite() && limit.is_finite()) {
        return f64::INFINITY;
    }
    let n = (sweep / (2.0 * (1.0 - TRACE_SAG / r).acos())).ceil();
    if n.is_nan() {
        return f64::INFINITY;
    }
    let n = n.clamp(1.0, TRACE_MAX as f64) as usize;
    let step = sweep / n as f64;
    // The bow between two samples: TRACE_SAG, or more on an arc read coarser.
    let sag = (2.0 * r * (step * 0.25).sin().powi(2)).max(TRACE_SAG);
    let dir = if ccw { 1.0 } else { -1.0 };
    let on = |turn: f64| {
        let t = t0 + dir * turn;
        Point2::new(c.x + r * t.cos(), c.y + r * t.sin())
    };
    let mut samples: Vec<Point2> = (1..n).map(|k| on(sweep * k as f64 / n as f64)).collect();
    // Only the area's edges within `reach` of the arc's box and of its
    // circle can stand within `reach` of a sample: a sample nearer none of
    // them is either inside, or out by more than `reach`, which is over
    // the limit.
    let reach = 2.0 * (limit + sag) + r * step;
    let Some((lo, hi)) = bbox(&samples, reach) else {
        return 0.0;
    };
    let off = |p: Point2| (p.x - c.x).hypot(p.y - c.y);
    let near: Vec<(Point2, Point2)> = center
        .loops()
        .iter()
        .flat_map(|l| {
            let pts = l.points();
            (0..pts.len()).map(move |i| (pts[i], pts[(i + 1) % pts.len()]))
        })
        .filter(|(a, b)| a.x.max(b.x) >= lo.x && a.x.min(b.x) <= hi.x && a.y.max(b.y) >= lo.y && a.y.min(b.y) <= hi.y)
        .filter(|&(a, b)| off(a).max(off(b)) >= r - reach && seg_dist(c, a, b) <= r + reach)
        .collect();
    if near.is_empty() {
        // No edge near the arc: it never meets the area's edge, and its
        // ends are pass vertices in the area.
        return 0.0;
    }
    let corners = near.iter().flat_map(|&(a, b)| [a, b]).filter(|&p| (off(p) - r).abs() <= reach);
    let turns = corners.map(|p| (dir * ((p.y - c.y).atan2(p.x - c.x) - t0)).rem_euclid(std::f64::consts::TAU));
    samples.extend(turns.filter(|&turn| turn < sweep).map(on));
    let worst = samples
        .iter()
        .filter(|&&p| !center.contains(p))
        .map(|&p| near.iter().map(|&(a, b)| seg_dist(p, a, b)).fold(f64::INFINITY, f64::min))
        .fold(0.0, f64::max);
    worst + sag
}

/// The box of `pts` grown by `m`; None when `pts` is empty.
fn bbox(pts: &[Point2], m: f64) -> Option<(Point2, Point2)> {
    let first = pts.first()?;
    let (mut lo, mut hi) = (*first, *first);
    for p in pts {
        lo = Point2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    Some((Point2::new(lo.x - m, lo.y - m), Point2::new(hi.x + m, hi.y + m)))
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

#[cfg(test)]
#[path = "ring_arc_hold_tests.rs"]
mod tests;
