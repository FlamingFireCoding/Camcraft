//! The wall and the mouth of a thread's own hole, found in the mesh (#10101,
//! #10167): a facet is the thread's by its PLACE - metal of the same hole, in
//! the span of the thread or joined to it - and not by its shape alone.
//!
//! - **In the span** (between the bottom and the entry) each wall facet on the
//!   band of the bore that is joined to the wall is its own, with a draft too (a
//!   cast or moulded hole). A facet that also stands past an end keeps the grant
//!   for its part in the span: a grant has heights ([`Grant`]), so the split of
//!   the mesh decides nothing.
//! - **Past an end of the span** the wall is read as one profile, its radius over
//!   its height, and not facet by facet ([`goes_on_to`]). An edge of the wall AT
//!   the end is the end of the hole: a cone or a wider wall from there is a
//!   different feature, also when the cone lies in the span (#10360). Without an
//!   edge there the same metal goes on, over later edges too, up to a line that
//!   is steeper than a draft. A step and a second body are not joined to it.
//! - **The mouth face** can stand over the declared entry, where the record
//!   names an entry under the real mouth. It is the bore's where it touches a
//!   wall that the bore was granted. A steep face there is a cone in the way of
//!   the crests, unless it is short (an edge break) or the foot of a round.
//!
//! Provenance: our own mesh adjacency on the welding lattice of
//! `thread_opening`, and a plain chord test of a polyline. No vendor source
//! consulted.

use std::collections::{HashMap, HashSet};

use super::super::thread_bore::{CHORD_CREDIT, ThreadBore, WALL_BAND};
use super::{PLANE_TOL, Vertex, flood, key, neighbours};
use crate::geometry::{Point3, Triangle};

/// The least upward part of a mouth face's normal, 27 degrees off the axis. A
/// chosen limit: of the cones measured in #10288 the crests of a thread stand
/// in the one of 20 degrees and leave the one of 30.
const MOUTH_NZ: f64 = 0.45;

/// How far a corner of a round can stand off its circle, mm: two times the
/// tolerance of the simulation verdict, for a mesh with two decimals.
const ROUND_TOL: f64 = 2.0 * CHORD_CREDIT;

/// The steepest draft of a wall past an end of the span, mm for each mm of
/// height (1 degree). A chosen limit, to tell a draft from a cone.
const DRAFT: f64 = 0.017_5;

/// Corners of the wall this near in height are one ring, mm: the two sides of a
/// height that a file with two decimals rounded.
const RING: f64 = 0.02;

/// The grant of one facet to one bore: the radius that the cap reads, and the
/// heights between which the metal is the thread's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::verify) struct Grant {
    pub hole: usize,
    pub wall: f64,
    lo: f64,
    hi: f64,
}

impl Grant {
    /// Whether a cutter between the heights `z0` and `z1` meets the facet `t` only
    /// where this grant holds.
    pub(in crate::verify) fn covers(&self, t: &Triangle, z0: f64, z1: f64) -> bool {
        let (lo, hi) = heights(t);
        lo.max(z0) >= self.lo - WALL_BAND && hi.min(z1) <= self.hi + WALL_BAND
    }
}

fn corners(t: &Triangle) -> [Point3; 3] {
    [t.a, t.b, t.c]
}

fn heights(t: &Triangle) -> (f64, f64) {
    (t.a.z.min(t.b.z).min(t.c.z), t.a.z.max(t.b.z).max(t.c.z))
}

/// The bottom of the span: the exit, or the floor of a blind thread.
fn bottom(bore: &ThreadBore) -> Option<f64> {
    bore.exit.filter(|e| e.is_finite()).or_else(|| bore.opening_floor.filter(|f| f.is_finite() && *f < bore.top))
}

/// Whether a wall facet proves by itself that it is the wall in the span. One
/// that also stands past an end does when it covers the span or half of it: a
/// second body can reach a little over a declared end (#10101).
fn in_span(bore: &ThreadBore, t: &Triangle) -> bool {
    let (lo, hi) = heights(t);
    let floor = bottom(bore);
    if lo >= bore.top - WALL_BAND || floor.is_some_and(|b| hi <= b + WALL_BAND) {
        return false;
    }
    let half = |part: f64, b: f64| part >= 0.5 * (bore.top - b) - PLANE_TOL;
    let from_floor = floor.is_none_or(|b| lo >= b - WALL_BAND || hi >= bore.top - WALL_BAND || half(hi - b, b));
    let to_entry = hi <= bore.top + WALL_BAND || floor.is_some_and(|b| lo <= b + WALL_BAND || half(bore.top - lo, b));
    from_floor && to_entry
}

/// The corners of a wall at one height: `s` along the way out of the span, the
/// mean radius, and how far that mean can stand off the metal: four times the
/// error of the mean, read from the scatter of the corners. Rounding repeats in
/// the eight parts of a circle, so a ring has an eighth of its corners as
/// samples. A ring of fewer than eight corners says nothing about its scatter.
#[derive(Clone, Copy)]
struct Ring {
    s: f64,
    r: f64,
    tol: f64,
}

/// The profile of the wall `own`, from the lowest ring to the highest. The mean of
/// a ring takes out the rounding of its corners.
fn profile(facets: &[Triangle], bore: &ThreadBore, own: &[usize]) -> Vec<Ring> {
    let mut seen = HashSet::new();
    let mut at: Vec<(f64, f64, f64)> = own.iter().flat_map(|&i| corners(&facets[i]))
        .filter(|p| key(*p).is_some_and(|k| seen.insert(k)))
        .map(|p| (p.z, bore.rho(p), (p.y - bore.xy.y).atan2(p.x - bore.xy.x))).collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    at.chunk_by(|a, b| b.0 - a.0 <= RING).flat_map(|run| {
        // A sloped rim has corners at each height: no ring is higher than two steps.
        run.chunk_by(move |a, b| ((a.0 - run[0].0) / (2.0 * RING)).floor() == ((b.0 - run[0].0) / (2.0 * RING)).floor())
    }).map(|ring| {
        let n = ring.len() as f64;
        let (s, r) = (ring.iter().map(|p| p.0).sum::<f64>() / n, ring.iter().map(|p| p.1).sum::<f64>() / n);
        // A record off the centre gives the radius one wave for each turn: it is no scatter.
        let wave = |f: fn(f64) -> f64| 2.0 / n * ring.iter().map(|p| (p.1 - r) * f(p.2)).sum::<f64>();
        let (x, y) = (wave(f64::cos), wave(f64::sin));
        let rms = |x: f64, y: f64| (ring.iter().map(|p| (p.1 - r - x * p.2.cos() - y * p.2.sin()).powi(2)).sum::<f64>() / n).sqrt();
        let scatter = rms(0.0, 0.0).min(rms(x, y));
        Ring { s, r, tol: if n < 8.0 { CHORD_CREDIT } else { 0.01 * CHORD_CREDIT + 4.0 * scatter / (n / 8.0).sqrt() } }
    }).collect()
}

/// The last ring of the straight line that leaves `from`, outward or inward.
fn line_end(rings: &[Ring], from: usize, outward: bool) -> usize {
    let a = rings[from];
    let mut last = from;
    loop {
        let next = if outward { last + 1 } else { last.wrapping_sub(1) };
        let Some(b) = rings.get(next) else { return last };
        let between = if outward { &rings[from + 1..next] } else { &rings[next + 1..from] };
        if between.iter().any(|m| off(a, *b, *m) > m.tol) {
            return last;
        }
        last = next;
    }
}

fn slope(a: Ring, b: Ring) -> f64 {
    if (b.s - a.s).abs() > PLANE_TOL { (b.r - a.r) / (b.s - a.s) } else { 0.0 }
}

/// How far the ring `m` stands off the line from `a` to `b`.
fn off(a: Ring, b: Ring, m: Ring) -> f64 {
    (m.r - a.r - slope(a, b) * (m.s - a.s)).abs()
}

/// How far outward the wall of the span goes on past its end at `end` (module
/// doc). `rings` run outward; `span` is the height of the span. An edge counts
/// when it moves the wall by more than [`CHORD_CREDIT`] over the shorter of its
/// two lines, a steep line when it gains that much.
fn goes_on_to(rings: &[Ring], end: f64, span: f64) -> f64 {
    let Some(past) = rings.iter().position(|r| r.s > end + WALL_BAND) else { return f64::INFINITY };
    let limit = CHORD_CREDIT + PLANE_TOL;
    let edge = |p: usize| {
        let (i, o) = (line_end(rings, p, false), line_end(rings, p, true));
        let (a, b, c) = (rings[i], rings[p], rings[o]);
        (slope(b, c) - slope(a, b)).abs() * (b.s - a.s).min(c.s - b.s) > limit
    };
    if past == 0 || (0..past).any(|p| rings[p].s >= end - WALL_BAND && edge(p)) {
        return end;
    }
    // The line that crosses the end is the hole's own, however steep, when it is half of the wall.
    let crossing = if end - rings[line_end(rings, past, false)].s >= 0.5 * span - PLANE_TOL { line_end(rings, past - 1, true) } else { 0 };
    let steep = |at: usize| {
        let a = rings[at];
        (at + 1..rings.len()).find(|&k| {
            let (b, gain) = (rings[k], (rings[k].r - a.r).abs());
            gain > limit && gain - a.tol - b.tol > DRAFT * (b.s - a.s)
        })
    };
    let Some((at, k)) = (past - 1..rings.len()).filter(|&at| at >= crossing).find_map(|at| Some((at, steep(at)?))) else { return f64::INFINITY };
    // The foot of the steep line: the corner between the two rings, if there is one.
    let (a, b) = (rings[at], rings[k]);
    let foot = rings[at + 1..k].iter().filter(|m| off(a, b, **m) > m.tol).max_by(|m, n| off(a, b, **m).total_cmp(&off(a, b, **n)));
    end.max(foot.unwrap_or(&a).s)
}

/// The grants of the wall of `bore`: from each wall facet that proves itself in the
/// span, over shared edges, between the heights to which that wall goes on.
fn own_walls(facets: &[Triangle], links: &[Vec<usize>], hole: usize, bore: &ThreadBore) -> Vec<(usize, Grant)> {
    let walls: Vec<Option<f64>> = facets.iter().map(|t| bore.vertical_wall_reach(t)).collect();
    let floor = bottom(bore);
    let mut seen = vec![false; facets.len()];
    let mut own = Vec::new();
    for seed in 0..facets.len() {
        if seen[seed] || walls[seed].is_none() || !in_span(bore, &facets[seed]) {
            continue;
        }
        let joined = flood([seed], links, &mut seen, |_, k| walls[k].is_some());
        let mut rings = profile(facets, bore, &joined);
        let span = bore.top - floor.unwrap_or_else(|| rings.first().map_or(bore.top, |r| r.s));
        let hi = goes_on_to(&rings, bore.top, span);
        rings.reverse();
        rings.iter_mut().for_each(|r| r.s = -r.s);
        let lo = floor.map_or(f64::NEG_INFINITY, |b| -goes_on_to(&rings, -b, span));
        own.extend(joined.into_iter().filter_map(|i| {
            let (z0, z1) = heights(&facets[i]);
            (z0 < hi + WALL_BAND && z1 > lo - WALL_BAND).then_some((i, Grant { hole, wall: walls[i]?, lo, hi }))
        }));
    }
    own
}

/// The upward part of the unit normal of `t`.
fn upward(t: &Triangle) -> f64 {
    let n = (t.b - t.a).cross(t.c - t.a);
    n.z / n.dot(n).sqrt()
}

/// Whether the mouth surface from the face `from` is the foot of a round. `foot` is the
/// corner where the wall ends, as height and radius. Up to the first face that is
/// flatter than [`MOUTH_NZ`] each corner is on one circle that is tangent to the wall
/// there. A cone is not, in each number of rings, and with a chamfer over it neither.
fn opens(facets: &[Triangle], links: &[Vec<usize>], bore: &ThreadBore, from: usize, foot: (f64, f64)) -> bool {
    let near = |t: &Triangle| corners(t).iter().map(|p| bore.rho(*p) - foot.1).fold(f64::INFINITY, f64::min);
    let sloped = |t: &Triangle| (0.02..1.0 - PLANE_TOL).contains(&upward(t)) && near(t) <= 2.0 * (bore.major - bore.minor);
    let (mut seen, mut queue) = (HashSet::from([from]), vec![from]);
    while let Some(i) = queue.pop() {
        queue.extend(links[i].iter().copied().filter(|&k| sloped(&facets[k]) && seen.insert(k)));
    }
    let at: Vec<(f64, f64)> = seen.iter().flat_map(|&i| corners(&facets[i])).map(|p| (p.z - foot.0, bore.rho(p) - foot.1)).collect();
    let top = seen.iter().map(|&i| &facets[i]).filter(|t| sloped(t) && upward(t) >= MOUTH_NZ).map(|t| heights(t).1 - foot.0).fold(f64::INFINITY, f64::min);
    let Some(&(_, wide)) = at.iter().find(|p| (p.0 - top).abs() <= PLANE_TOL) else { return false };
    let r = (wide * wide + top * top) / (2.0 * wide.max(PLANE_TOL));
    at.iter().filter(|p| p.0 <= top + PLANE_TOL).all(|p| ((p.1 - r).hypot(p.0) - r).abs() <= ROUND_TOL)
}

/// The faces of the mouth of `bore`: at or over the entry, a corner on the
/// circle, and a corner on a wall of `own` or on a mouth face found before.
fn own_mouth(facets: &[Triangle], links: &[Vec<usize>], hole: usize, bore: &ThreadBore, own: &[(usize, Grant)]) -> Vec<(usize, Grant)> {
    // The height and the radius at which the wall under each corner ends.
    let mut ends: HashMap<Vertex, (f64, f64)> = HashMap::new();
    for (i, g) in own {
        for p in corners(&facets[*i]).into_iter().filter(|p| p.z <= g.hi + WALL_BAND) {
            if let Some(k) = key(p) {
                ends.insert(k, (p.z, bore.rho(p)));
            }
        }
    }
    // The first ring of a fine round is so steep that it reads as a wall (`foot`).
    let past = own.first().map_or(bore.top, |(_, g)| g.hi) + WALL_BAND;
    let mut open: Vec<(usize, f64, bool)> = facets.iter().enumerate().filter_map(|(i, t)| {
        let foot = || bore.vertical_wall_reach(t).filter(|_| heights(t).0 >= bore.top - WALL_BAND && heights(t).1 > past);
        bore.mouth_reach(t).map(|r| (i, r, false)).or_else(|| Some((i, foot()?, true)))
    }).collect();
    let mut found = Vec::new();
    loop {
        let before = open.len();
        open.retain(|&(i, wall, foot)| {
            let t = &facets[i];
            let keys = corners(t).map(key);
            let end = keys.iter().flatten().filter_map(|k| ends.get(k)).copied().fold((f64::INFINITY, 0.0), |a, b| if b.0 < a.0 { b } else { a });
            let tall = heights(t).1 > end.0 + bore.major - bore.minor + PLANE_TOL;
            if end.0.is_infinite() || (foot || tall && upward(t).abs() < MOUTH_NZ) && !opens(facets, links, bore, i, end) {
                return true;
            }
            for k in keys.into_iter().flatten() {
                ends.entry(k).or_insert(end);
            }
            found.push((i, Grant { hole, wall, lo: f64::NEG_INFINITY, hi: f64::INFINITY }));
            false
        });
        if open.len() == before {
            return found;
        }
    }
}

/// Sparse mapping from the facets of a bore's own wall and mouth to their grants
/// (module doc). The two ends of a plain bore, where the face stands at the
/// declared height, are [`ThreadBore::reach`]'s.
pub(in crate::verify) fn wall_facets(facets: &[Triangle], bores: &[ThreadBore]) -> HashMap<usize, Vec<Grant>> {
    let mut result: HashMap<usize, Vec<Grant>> = HashMap::new();
    if !bores.iter().any(ThreadBore::valid) {
        return result;
    }
    let links = neighbours(facets);
    for (hole, bore) in bores.iter().enumerate().filter(|(_, b)| b.valid()) {
        let own = own_walls(facets, &links, hole, bore);
        let mouth = own_mouth(facets, &links, hole, bore, &own);
        for (i, grant) in own.into_iter().chain(mouth) {
            result.entry(i).or_default().push(grant);
        }
    }
    result
}
