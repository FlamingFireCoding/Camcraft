//! #9241: a 2D ring arc that may stand past the wall by more than the
//! verifier reads as clean posts as the lines of its own vertices.
//!
//! The sided fit (`arc_side`) keeps each vertex of a run on the part's
//! side of its arc, and bounds how far the arc stands off each chord at
//! the fit tolerance, 0.01 mm. That is the verifier's whole gouge
//! allowance. Where the arc's centre lies on the area's side (a hollow of
//! the wall), the arc bows off its chords toward the wall. The solid law
//! sweeps an arc as its inscribed chords of 0.002 mm sagitta, each
//! widened by that much. In a hollow the chords cut away from the wall,
//! so it convicts an arc from about 0.008 mm past the wall: on the
//! issue's boss an arc 0.0091 mm past the wall held the program, though
//! each line of the same ring is clean. Round a boss (the centre on the
//! wall's side) the chords cut toward the wall by their sagitta too, so
//! there it convicts from about 0.006 mm.
//!
//! The walls are not known here, only the walk. So the depth of an arc
//! past the wall is bounded piece by piece, over each chord of its run:
//!
//! - **The chord's own depth.** A chord of a straight offset edge
//!   touches the wall's offset. A chord of a round join (the offset of a
//!   corner of the part that points into the area) cuts inside the true
//!   offset by its sagitta on the join's circle, whose radius is the
//!   offset's: the tool radius plus the stock to leave. The offset chords
//!   its joins at 0.005 mm, the most a line of main's rings stands past a
//!   wall. So a chord whose sagitta on that circle is over
//!   [`JOIN_SAG_MAX`] is too long to be a join chord, and round a join
//!   the walk turns toward the wall. A chord that is short enough, with
//!   such a turn at an end (or an end whose turn is not known), is read
//!   as a join chord at that sagitta; every other chord as an edge.
//! - **The bow.** How far the arc stands off the chord toward the wall.
//!   Where its centre is on the area's side this is its sagitta on the
//!   chord. Where the centre is on the wall's side the arc stands off the
//!   chord away from the wall, so its sagitta is taken off the chord's
//!   own depth (an arc on the circle of a join has no depth, though its
//!   chords have), and the excess of a vertex past the circle is added.
//!
//! An arc whose sum on a chord is over its budget ([`HOLLOW_BUDGET`],
//! [`BOSS_BUDGET`]) goes back to lines: the points the plan proved. The path's arc note counts it with
//! the arcs that "could not be proved inside the cutter-centre area".
//! Every other arc stays, so the arcs of a round wall and of a boss post
//! as before. The check of the posted program still rules on every arc
//! that stays.
//!
//! Provenance: the sagitta of a circular segment and the turn of a
//! polyline (elementary plane geometry); the bounds are measured on our
//! own verifier (`camcraft_sim::verify::solid`). No vendor material
//! consulted.

use crate::geo2d::Point2;

use super::super::arcs::Seg;

/// The most an arc whose centre is on the area's side may stand past the
/// wall, in mm, by the bound of this module. The verifier's allowance is
/// 0.010 mm; its solid law widens an arc's chords by 0.002 mm, and the
/// arc's centre stands on a lattice of 0.001 mm. What is left is this.
pub(super) const HOLLOW_BUDGET: f64 = 0.007;

/// The same for an arc whose centre is on the wall's side. The chords
/// that the solid law sweeps stand inside the circle by up to 0.002 mm:
/// here that is toward the wall, so 0.002 mm less is left.
pub(super) const BOSS_BUDGET: f64 = 0.005;

/// The largest sagitta, on the circle of the offset's radius, of a chord
/// that is read as a chord of a round join, in mm. The area's offset
/// chords its joins at 0.005 mm; a chord past this is a straight edge.
pub(super) const JOIN_SAG_MAX: f64 = 0.006;

/// The radial stock to leave from which no arc is read, in mm. A fitted
/// arc stands at most about 0.016 mm past the wall's offset (a join
/// chord and the fit tolerance), and the verifier reads the wall itself,
/// so a leave of this much holds the bow. The app's scoped salt
/// (`stamp_9241`) reads this same bound.
pub const RING_BOW_LEAVE: f64 = 0.02;

/// The sine of the least turn that is read as a turn: far above the
/// rounding noise of collinear points (1e-12), far under the turn of a
/// join chord that can cut 0.0001 mm (0.01 rad at a 3 mm tool).
const TURN_SIN: f64 = 1e-6;

/// `segs`, the sided fit of `run` with the area left of travel when
/// `area_left`, with each arc that is not proved inside its budget
/// put back as the lines of its own vertices. `rho` is the radius of the
/// area's offset; `before` and `after` are the walk's points on each side
/// of `run`, where it has them. `held` counts the arcs put back.
pub(super) fn proved(run: &[Point2], segs: Vec<Seg>, (area_left, rho): (bool, f64), (before, after): (Option<Point2>, Option<Point2>), held: &mut usize) -> Vec<Seg> {
    let mut out = Vec::with_capacity(segs.len());
    let mut at = 0usize;
    for seg in segs {
        match &seg {
            Seg::Line(qs) => at += qs.len(),
            Seg::Arc { center, ccw, to } => {
                let Some(end) = run.iter().skip(at + 1).position(|q| q == to).map(|k| at + 1 + k) else {
                    // The arc's vertices are not known: nothing to prove
                    // it with, and nothing to walk in its place.
                    out.push(seg);
                    continue;
                };
                let hollow = *ccw == area_left;
                let depth = depth_past_wall(run, (at, end), *center, hollow, (area_left, rho), before, after);
                let start = at;
                at = end;
                // A depth that is not a number is not proved.
                if depth.is_nan() || depth > if hollow { HOLLOW_BUDGET } else { BOSS_BUDGET } {
                    out.extend(run.iter().take(end + 1).skip(start + 1).map(|q| Seg::Line(vec![*q])));
                    *held += 1;
                    continue;
                }
            }
        }
        out.push(seg);
    }
    out
}

/// The bound on how far the arc about `c` over `run[from..=to]` stands
/// past the wall: the worst chord's own depth plus the arc's bow on it.
/// `hollow`: the centre is on the area's side.
fn depth_past_wall(run: &[Point2], (from, to): (usize, usize), c: Point2, hollow: bool, (area_left, rho): (bool, f64), before: Option<Point2>, after: Option<Point2>) -> f64 {
    let off = |p: Point2| (p.x - c.x).hypot(p.y - c.y);
    let (Some(&a), Some(&b)) = (run.get(from), run.get(to)) else {
        return f64::NAN;
    };
    // The control and the verifier read the larger of the two end radii.
    let r = off(a).max(off(b));
    let at = |i: usize| run.get(i).copied();
    let prev = |i: usize| if i == 0 { before } else { at(i - 1) };
    let next = |i: usize| at(i + 1).or(if i + 1 == run.len() { after } else { None });
    let mut worst = 0.0_f64;
    for i in from..to {
        let (Some(p), Some(q)) = (at(i), at(i + 1)) else {
            return f64::NAN;
        };
        let turns = toward_wall(prev(i), p, Some(q), area_left) || toward_wall(Some(p), q, next(i + 1), area_left);
        let own = if turns { join_depth(p, q, rho) } else { 0.0 };
        // How far the arc stands off the chord, away from its centre.
        let sag = r - seg_dist(c, p, q);
        let depth = if hollow { own + sag.max(0.0) } else { (own - sag.max(0.0)).max(0.0) + (off(p).max(off(q)) - r).max(0.0) };
        if depth.is_nan() || sag.is_nan() {
            return f64::NAN;
        }
        worst = worst.max(depth);
    }
    worst
}

/// How far the chord `p` - `q` can stand inside the true offset as a
/// chord of a round join of radius `rho`: its sagitta there, or nothing
/// where that is over [`JOIN_SAG_MAX`] (a straight edge). A radius or a
/// length that gives no number is read at the bound.
fn join_depth(p: Point2, q: Point2, rho: f64) -> f64 {
    let half = 0.5 * (q.x - p.x).hypot(q.y - p.y);
    let sag = rho - (rho * rho - half * half).sqrt();
    if rho.is_nan() || rho <= 0.0 || half.is_nan() {
        JOIN_SAG_MAX
    } else if sag <= JOIN_SAG_MAX {
        sag
    } else {
        0.0
    }
}

/// Whether the walk `u` - `v` - `w` turns toward the wall at `v`, the
/// side that is not the area's. A point that is missing, or a step with
/// no length, is read as such a turn.
fn toward_wall(u: Option<Point2>, v: Point2, w: Option<Point2>, area_left: bool) -> bool {
    let (Some(u), Some(w)) = (u, w) else {
        return true;
    };
    let (d1, d2) = ((v.x - u.x, v.y - u.y), (w.x - v.x, w.y - v.y));
    let (l1, l2) = (d1.0.hypot(d1.1), d2.0.hypot(d2.1));
    let sin = (d1.0 * d2.1 - d1.1 * d2.0) / (l1 * l2);
    if !sin.is_finite() {
        return true;
    }
    // A left turn has a positive sine; the wall is on the right when the
    // area is on the left.
    if area_left { sin < -TURN_SIN } else { sin > TURN_SIN }
}

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - dx * t).hypot(p.y - a.y - dy * t)
}

#[cfg(test)]
#[path = "arc_wall_bow_tests.rs"]
mod tests;
