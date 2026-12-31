//! The wall and the mouth of a thread's own hole, found in the mesh (#10101,
//! #10167): a facet is the thread's by its PLACE - metal of the same hole, in
//! the span of the thread or joined to it - and not by its shape alone.
//!
//! - **In the span** (between the bottom and the entry) each wall facet on the
//!   band of the bore is its own, with a draft too (a cast or moulded hole).
//! - **Past an end of the span** a wall facet is the bore's while it goes on
//!   from the wall in the span: over shared edges, on the same radius, or on the
//!   line of draft of that whole wall. A cone or a step at the end is a different
//!   feature, also when the cone begins inside the span, and so is a second body.
//! - **The mouth face** can stand over the declared entry, where the record
//!   names an entry under the real mouth. It is the bore's where it touches a
//!   wall that the bore was granted. A steep face there is a cone in the way of
//!   the crests, unless it is short (an edge break).
//!
//! Provenance: our own mesh adjacency on the welding lattice of
//! `thread_opening`. No vendor source consulted.

use std::collections::{HashMap, VecDeque};

use super::super::thread_bore::{CHORD_CREDIT, ThreadBore, WALL_BAND};
use super::{PLANE_TOL, Vertex, key, neighbours};
use crate::geometry::{Point3, Triangle};

/// The least upward part of a mouth face's normal, 27 degrees off the axis. A
/// chosen limit: of the cones measured in #10288 the crests of a thread stand
/// in the one of 20 degrees and leave the one of 30.
const MOUTH_NZ: f64 = 0.45;

fn corners(t: &Triangle) -> [Point3; 3] {
    [t.a, t.b, t.c]
}

fn heights(t: &Triangle) -> (f64, f64) {
    (t.a.z.min(t.b.z).min(t.c.z), t.a.z.max(t.b.z).max(t.c.z))
}

/// The line of draft of the wall in the span, in the plane of the axis: from the
/// lowest corner of `wall` to the highest. `None` when a corner stands off it: a
/// cone at one end of the span says nothing about what is past that end.
fn draft_line<'a>(bore: &ThreadBore, wall: impl Iterator<Item = &'a Triangle> + Clone) -> Option<(Point3, f64)> {
    let all = wall.flat_map(corners);
    let lo = all.clone().min_by(|a, b| a.z.total_cmp(&b.z))?;
    let hi = all.clone().max_by(|a, b| a.z.total_cmp(&b.z))?;
    let rise = hi.z - lo.z;
    let slope = if rise > PLANE_TOL { (bore.rho(hi) - bore.rho(lo)) / rise } else { 0.0 };
    let line = (lo, slope);
    all.clone().all(|p| on_line(bore, line, p)).then_some(line)
}

fn on_line(bore: &ThreadBore, (foot, slope): (Point3, f64), p: Point3) -> bool {
    (bore.rho(p) - bore.rho(foot) - slope * (p.z - foot.z)).abs() <= CHORD_CREDIT
}

/// The middle radius of a wall facet in the span.
fn round(bore: &ThreadBore, t: &Triangle) -> f64 {
    let r = corners(t).map(|p| bore.rho(p));
    0.5 * (r[0].min(r[1]).min(r[2]) + r[0].max(r[1]).max(r[2]))
}

/// Whether `t` goes on from the wall in the span: on the radius `r` of the facet
/// that it is joined to there, or on the wall's line of draft. It is never asked
/// against the facet before it, so a cone in many rings cannot creep away.
fn goes_on(bore: &ThreadBore, r: f64, line: Option<(Point3, f64)>, t: &Triangle) -> bool {
    corners(t).iter().all(|p| (bore.rho(*p) - r).abs() <= CHORD_CREDIT)
        || line.is_some_and(|l| corners(t).iter().all(|p| on_line(bore, l, *p)))
}

/// Whether a wall facet is in the span of the thread. One that also stands past
/// an end is, when it covers the span or half of it.
fn in_span(bore: &ThreadBore, t: &Triangle) -> bool {
    let (lo, hi) = heights(t);
    let exit = bore.exit.filter(|e| e.is_finite());
    let bottom = exit.or_else(|| bore.opening_floor.filter(|f| f.is_finite() && *f < bore.top));
    if lo >= bore.top - WALL_BAND || bottom.is_some_and(|b| hi <= b + WALL_BAND) {
        return false;
    }
    let from_exit = exit.is_none_or(|e| lo >= e - WALL_BAND || hi >= bore.top - WALL_BAND || hi - e >= 0.5 * (bore.top - e));
    let to_entry = hi <= bore.top + WALL_BAND
        || bottom.is_some_and(|b| lo <= b + WALL_BAND || bore.top - lo >= 0.5 * (bore.top - b));
    from_exit && to_entry
}

/// The wall facets of `bore`, each with the radius that the cap reads.
fn own_walls(facets: &[Triangle], links: &[Vec<usize>], bore: &ThreadBore) -> Vec<(usize, f64)> {
    let walls: Vec<Option<f64>> = facets.iter().map(|t| bore.vertical_wall_reach(t)).collect();
    let mut from: Vec<Option<f64>> = vec![None; facets.len()];
    let mut queue = VecDeque::new();
    for (i, t) in facets.iter().enumerate() {
        if walls[i].is_some() && in_span(bore, t) {
            from[i] = Some(round(bore, t));
            queue.push_back(i);
        }
    }
    let line = draft_line(bore, queue.iter().map(|&i| &facets[i]));
    let mut own = Vec::new();
    while let Some(i) = queue.pop_front() {
        own.extend(walls[i].map(|r| (i, r)));
        for &k in &links[i] {
            if from[k].is_none() && walls[k].is_some() && from[i].is_some_and(|r| goes_on(bore, r, line, &facets[k])) {
                from[k] = from[i];
                queue.push_back(k);
            }
        }
    }
    own
}

/// The faces of the mouth of `bore`: at or over the entry, a corner on the
/// circle, and a corner on a wall of `own` or on a mouth face found before.
fn own_mouth(facets: &[Triangle], bore: &ThreadBore, own: &[(usize, f64)]) -> Vec<(usize, f64)> {
    // The height at which the wall under each corner ends.
    let mut ends: HashMap<Vertex, f64> = HashMap::new();
    for p in own.iter().flat_map(|(i, _)| corners(&facets[*i])) {
        if let Some(k) = key(p) {
            ends.insert(k, p.z);
        }
    }
    let mut open: Vec<(usize, f64)> = facets.iter().enumerate().filter_map(|(i, t)| Some((i, bore.mouth_reach(t)?))).collect();
    let mut found = Vec::new();
    loop {
        let before = open.len();
        open.retain(|&(i, wall_r)| {
            let t = &facets[i];
            let keys = corners(t).map(key);
            let end = keys.iter().flatten().filter_map(|k| ends.get(k)).copied().fold(f64::INFINITY, f64::min);
            let n = (t.b - t.a).cross(t.c - t.a);
            let steep = n.z.abs() < MOUTH_NZ * n.dot(n).sqrt();
            if end.is_infinite() || steep && heights(t).1 > end + bore.major - bore.minor + PLANE_TOL {
                return true;
            }
            for k in keys.into_iter().flatten() {
                ends.entry(k).or_insert(end);
            }
            found.push((i, wall_r));
            false
        });
        if open.len() == before {
            return found;
        }
    }
}

/// Sparse mapping from the facets of a bore's own wall and mouth to `(bore,
/// wall_radius)` (module doc). The two ends of a plain bore, where the face
/// stands at the declared height, are [`ThreadBore::reach`]'s.
pub(in crate::verify) fn wall_facets(facets: &[Triangle], bores: &[ThreadBore]) -> HashMap<usize, Vec<(usize, f64)>> {
    let mut result: HashMap<usize, Vec<(usize, f64)>> = HashMap::new();
    if !bores.iter().any(ThreadBore::valid) {
        return result;
    }
    let links = neighbours(facets);
    for (hole, bore) in bores.iter().enumerate().filter(|(_, b)| b.valid()) {
        let own = own_walls(facets, &links, bore);
        let mouth = own_mouth(facets, bore, &own);
        for (i, wall_r) in own.into_iter().chain(mouth) {
            result.entry(i).or_default().push((hole, wall_r));
        }
    }
    result
}
