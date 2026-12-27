//! #9241: a 2D ring arc that stands past the wall by more than the
//! verifier reads as clean posts as the lines of its own vertices.
//!
//! The sided fit (`arc_side`) keeps each vertex of a run on the part's
//! side of its arc, and bounds how far the arc stands off each chord at
//! the fit tolerance, 0.01 mm. That is the verifier's whole gouge
//! allowance. Where the arc's centre lies on the area's side (a hollow of
//! the wall), the arc bows off its chords toward the wall. The solid law
//! sweeps an arc as chords of 0.002 mm sagitta, each widened by that
//! much, so it convicts an arc from about 0.008 mm past the wall: on the
//! issue's boss an arc 0.0091 mm past the wall held the program, though
//! each line of the same ring is clean.
//!
//! The walls are not known here, only the walk and the area. A chord of
//! the walk is a move that the plan proved, so an arc is read by what it
//! adds to its chords: its bow off each chord that has the area on the
//! side of the arc's centre, on top of the chord's own depth where the
//! chord can be one of a round join (the area's offset chords its joins,
//! up to 0.005 mm inside the true offset). An arc past [`WALL_BUDGET`]
//! goes back to lines, and the path's arc note counts it with the arcs
//! that "could not be proved inside the cutter-centre area".
//!
//! The lines must not be past the wall at a point by more than the arc
//! that they replace. Four limits see to that; an arc under one of them
//! keeps the decision of `main`, and the check of the posted program
//! still rules on it, as on every arc that stays:
//!
//! - A chord with the area on the other side than the arc's centre is
//!   not read, and an arc that stands off such a chord stays. Round a
//!   boss the arc stands off its chords away from the wall, and a line
//!   would cut deeper than it does.
//! - An arc with a chord that lies past its circle stays.
//! - An arc stays where one of its vertices stands as far past its
//!   circle as the arc bows past a chord.
//! - An arc stays where a vertex that stands past its circle is beside a
//!   chord that can be one of a round join ([`near_join`]). The lines
//!   stand nearer the wall than the arc only on the two chords at such a
//!   vertex, by at most as much as the vertex does. That is a deeper cut
//!   only where a line is past the wall itself. An edge of the area's
//!   offset touches the wall and does not pass it; a chord of a round
//!   join is up to 0.005 mm past it, and so is an edge where it meets
//!   such a chord. #9276: the first form of this module compared the
//!   arc's largest bow with the farthest vertex, two different spots,
//!   and its lines were 0.002 mm past a wall where the arc was 0.0002 mm.
//!
//! This reads the wall as the mesh that the area was offset from. It is
//! an argument, not a proof of the offset code: the comparison runs of
//! the change are in `docs/decisions/9241-ring-arc-inside-the-wall-reading.md`.
//!
//! The side of the area is read chord by chord. The fit reads it on the
//! first chord of a run that has one, and a run can have chords with the
//! area on the other side.
//!
//! Provenance: the sagitta of a circular segment (elementary plane
//! geometry); the bounds are measured on our own verifier
//! (`camcraft_sim::verify::solid`). No vendor material consulted.

use crate::geo2d::Point2;

use super::super::arcs::Seg;

/// The most an arc may bow off a chord toward the wall, in mm. The
/// verifier's allowance is 0.010 mm; its solid law widens an arc's
/// chords by 0.002 mm, and the arc's centre stands on a lattice of
/// 0.001 mm. What is left is this.
pub(super) const WALL_BUDGET: f64 = 0.007;

/// The largest sagitta, on the circle of the offset's radius, of a chord
/// that is read as a chord of a round join, in mm. The area's offset
/// chords its joins at 0.005 mm; a chord past this is a straight edge.
pub(super) const JOIN_SAG_MAX: f64 = 0.006;

/// How far a vertex may stand past the circle of an arc that goes back
/// to lines, in mm: the lattice of a path coordinate, under which two
/// paths do not differ.
pub(super) const VERTEX_PAST: f64 = 1e-6;

/// The radial stock to leave from which no arc is read, in mm. A fitted
/// arc bows at most the fit tolerance (0.01 mm) off its chords, on top
/// of a chord's own 0.005 mm at a round join, and the verifier reads the
/// wall itself, so a leave of this much holds the bow. The app's scoped
/// salt (`stamp_9241`) reads this same bound.
pub const RING_BOW_LEAVE: f64 = 0.02;

/// The sine of the least turn that is read as a turn: far above the
/// rounding noise of collinear points (1e-12), far under the turn of a
/// join chord that can cut 0.0001 mm (0.01 rad at a 3 mm tool).
const TURN_SIN: f64 = 1e-6;

/// A run of the walk that the sided fit made arcs of, and what its arcs
/// are read with.
pub(super) struct Walk<'a> {
    pub run: &'a [Point2],
    /// The side of the area that the fit read: left of travel when true.
    pub side: bool,
    /// The side of the area at each chord of `run` that has one. The fit
    /// read `side` on the first of them; a chord that has the other is
    /// read by its own.
    pub sides: &'a [Option<bool>],
    /// The radius of the area's offset.
    pub rho: f64,
    /// The walk's points on each side of `run`, where it has them.
    pub ends: (Option<Point2>, Option<Point2>),
    /// The walk's points one farther out than `ends`, where it has them.
    pub far: (Option<Point2>, Option<Point2>),
}

/// `segs`, the sided fit of `w.run`, with each arc that bows past
/// [`WALL_BUDGET`] put back as the lines of its own vertices. `held`
/// counts the arcs put back; `vertex` gets the index of each vertex of such an arc,
/// and whether it is one of the arc's two ends. A vertex between two
/// lines of one arc is no corner of the plan: a corner arc there
/// (`blend_turns`) would leave stock that the fitted arc did not.
pub(super) fn proved(w: &Walk<'_>, segs: Vec<Seg>, held: &mut usize, vertex: &mut dyn FnMut(usize, bool)) -> Vec<Seg> {
    let run = w.run;
    let mut out = Vec::with_capacity(segs.len());
    let mut at = 0usize;
    for seg in segs {
        match &seg {
            Seg::Line(qs) => at += qs.len(),
            Seg::Arc { center, ccw, to } => {
                let Some(end) = run.iter().skip(at + 1).position(|q| q == to).map(|k| at + 1 + k) else {
                    // The arc's vertices are not known: nothing to read
                    // it with, and nothing to walk in its place.
                    out.push(seg);
                    continue;
                };
                let start = at;
                at = end;
                if bows_past(w, (start, end), *center, *ccw) {
                    out.extend(run.iter().take(end + 1).skip(start + 1).map(|q| Seg::Line(vec![*q])));
                    (start..=end).for_each(|k| vertex(k, k == start || k == end));
                    *held += 1;
                    continue;
                }
            }
        }
        out.push(seg);
    }
    out
}

/// Whether the arc about `c` over `run[from..=to]` goes back to lines:
/// on a chord that has the area on its centre's side, the chord's own
/// depth and the arc's bow come to more than [`WALL_BUDGET`]; and none of
/// the module's limits keeps the arc. A sum that is not a number is past
/// the budget.
fn bows_past(w: &Walk<'_>, (from, to): (usize, usize), c: Point2, ccw: bool) -> bool {
    let run = w.run;
    let off = |p: Point2| (p.x - c.x).hypot(p.y - c.y);
    let (Some(&a), Some(&b)) = (run.get(from), run.get(to)) else {
        return true;
    };
    // The control and the verifier read the larger of the two end radii;
    // a vertex is past the circle from the smaller one.
    let (r, least) = (off(a).max(off(b)), off(a).min(off(b)));
    let at = |i: usize| run.get(i).copied();
    let prev = |i: usize| if i == 0 { w.ends.0 } else { at(i - 1) };
    let next = |i: usize| at(i + 1).or(if i + 1 == run.len() { w.ends.1 } else { None });
    // The largest bow of a chord that is past the budget, how far the
    // vertices of the chords that are read stand past the circle, and
    // whether a line could be past the wall beside one that does.
    let (mut past, mut out, mut deeper) = (f64::NEG_INFINITY, 0.0_f64, false);
    for i in from..to {
        let (Some(p), Some(q)) = (at(i), at(i + 1)) else {
            return true;
        };
        let area_left = w.sides.get(i).copied().flatten().unwrap_or(w.side);
        // How far the arc stands off the chord, away from its centre.
        let bow = r - seg_dist(c, p, q);
        if bow.is_nan() {
            return true;
        }
        if ccw != area_left {
            // The centre on the wall's side: the arc stands off this
            // chord away from the wall, and a line would cut deeper.
            if bow > VERTEX_PAST {
                return false;
            }
            continue;
        }
        // A chord that lies past the circle: the line is the deeper one.
        if bow < -VERTEX_PAST {
            return false;
        }
        for (k, v) in [(i, p), (i + 1, q)] {
            out = out.max(off(v) - least);
            deeper |= off(v) - least > VERTEX_PAST && near_join(w, k);
        }
        let turns = toward_wall(prev(i), p, Some(q), area_left) || toward_wall(Some(p), q, next(i + 1), area_left);
        if bow + if turns { join_depth(p, q, w.rho) } else { 0.0 } > WALL_BUDGET {
            past = past.max(bow);
        }
    }
    // Lines stand nearer the wall than the arc only beside a vertex that
    // is past the circle, by at most that much: no deeper a cut where
    // the lines there are edges of the area's true offset.
    out < past && !deeper
}

/// Whether a line of the walk can be past the wall beside the vertex `k`
/// of `w.run`: one of the two chords on each side of it is short enough
/// to be a chord of a round join, or a piece of one, whichever way the
/// walk turns at its ends (a join chord that two other edges cut short
/// turns toward the wall at neither). The second chord counts because an
/// edge is past the wall where it meets a join chord. A chord that is not
/// known (the walk gives two points past each end of the run, where it
/// has them) is read as such a chord.
fn near_join(w: &Walk<'_>, k: usize) -> bool {
    let n = w.run.len();
    // The walk's point `i - 2` (`run` starts at 2).
    let at = |i: usize| match i {
        0 => w.far.0,
        1 => w.ends.0,
        _ if i - 2 < n => w.run.get(i - 2).copied(),
        _ if i - 2 == n => w.ends.1,
        _ => w.far.1.filter(|_| i - 2 == n + 1),
    };
    (k..k + 4).any(|i| match (at(i), at(i + 1)) {
        (Some(a), Some(b)) => join_depth(a, b, w.rho) > 0.0,
        _ => true,
    })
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
