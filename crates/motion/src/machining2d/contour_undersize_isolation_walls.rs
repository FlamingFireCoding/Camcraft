//! #8172: which facets of the part are the picked wall's own for
//! `contour_undersize_isolation`: the corner walls at a run's end, and the
//! wall within the skin, each the part's own and reached facet to facet.
//!
//! Provenance: our own adjacency law on the part's facets; no vendor source.

use std::ops::Range;

use super::*;

/// The part's walls (`part`, never a kept or neighbour part's) that meet
/// a run's end at a square or blunter outside corner: (end, outward run
/// tangent, corner wall direction, the corner facet).
fn corners(w: &Wall, part: &[Triangle], zmin: f64) -> Vec<(P, P, P, usize)> {
    let n = w.pts.len();
    if w.closed || n < 2 {
        return Vec::new();
    }
    let unit = |v: P| {
        let l = v.0.hypot(v.1);
        (l > 1e-12).then(|| (v.0 / l, v.1 / l))
    };
    let mut out = Vec::new();
    for (e, prev) in [(w.pts[n - 1], w.pts[n - 2]), (w.pts[0], w.pts[1])] {
        let Some(t) = unit(sub(e, prev)) else { continue };
        for (k, f) in part.iter().enumerate() {
            let (p, nrm, _, hi) = flat(f);
            if hi <= zmin + 1e-6 || nrm.z.abs() > PLUMB || !p.iter().any(|&q| same(q, e)) {
                continue;
            }
            let far = p.iter().copied().max_by(|a, b| (a.0 - e.0).hypot(a.1 - e.1).total_cmp(&(b.0 - e.0).hypot(b.1 - e.1)));
            let Some(dir) = far.and_then(|q| unit(sub(q, e))) else { continue };
            let Some(out_n) = unit((nrm.x, nrm.y)) else { continue };
            if dot(out_n, t) > SQUARE && dot((-t.0, -t.1), dir) <= SQUARE {
                out.push((e, t, dir, k));
            }
        }
    }
    out
}

/// Is the projected upright facet `p` (normal `nrm`) on the corner's ray,
/// the same way out?
fn on_ray(p: &[P; 3], nrm: Point3, (e, t, dir): (P, P, P)) -> bool {
    nrm.z.abs() <= PLUMB
        && dot((nrm.x, nrm.y), t) > 0.0
        && p.iter().all(|&q| {
            let s = dot(sub(q, e), dir);
            let perp = if s <= 0.0 { (q.0 - e.0).hypot(q.1 - e.1) } else { cross(dir, sub(q, e)).abs() };
            perp <= SKIN_SLACK
        })
}

/// The corner walls of `w` on the part: each corner facet, and every
/// facet on its ray (faced its way out) that it reaches facet to facet,
/// each within `CONTACT` of the last in the wall's plane and of its body.
/// A facet on the ray across a gap, or of another body, is another wall.
pub(super) fn corner_walls(w: &Wall, part: &[Triangle], body: &[Option<usize>], zmin: f64) -> Vec<bool> {
    let mut wall = vec![false; part.len()];
    for (e, t, dir, seed) in corners(w, part, zmin) {
        if wall[seed] {
            continue;
        }
        let plane = |f: &Triangle| [f.a, f.b, f.c].map(|v| (dot(sub((v.x, v.y), e), dir), v.z));
        let mut ray: Vec<(usize, [P; 3])> = Vec::new();
        for (k, f) in part.iter().enumerate() {
            let (p, nrm, _, _) = flat(f);
            if !wall[k] && on_ray(&p, nrm, (e, t, dir)) {
                ray.push((k, plane(f)));
            }
        }
        let Some(i) = ray.iter().position(|r| r.0 == seed) else { continue };
        let mut todo = vec![ray.swap_remove(i)];
        while let Some((k, a)) = todo.pop() {
            wall[k] = true;
            let mut j = 0;
            while j < ray.len() {
                if body[ray[j].0] == body[k] && tri_tri(a, ray[j].1) <= CONTACT { todo.push(ray.swap_remove(j)) } else { j += 1 }
            }
        }
    }
    wall
}

/// The gap between two triangles in one plane (0 where they meet).
fn tri_tri(a: [P; 3], b: [P; 3]) -> f64 {
    if a.iter().any(|&q| inside(&b, q)) || b.iter().any(|&q| inside(&a, q)) {
        return 0.0;
    }
    (0..9).map(|i| seg_seg(a[i / 3], a[(i / 3 + 1) % 3], b[i % 3], b[(i % 3 + 1) % 3])).fold(f64::INFINITY, f64::min)
}

/// The body of each facet of the part: its solid's index when two or more
/// solids tile the facets (the STEP reader's ranges), else `None` - a soup,
/// whose bodies are not known.
pub(super) fn body_of(bodies: &[Range<usize>], n: usize) -> Vec<Option<usize>> {
    let mut out = vec![None; n];
    if bodies.len() >= 2 {
        for (i, r) in bodies.iter().enumerate() {
            out.iter_mut().take(r.end).skip(r.start).for_each(|o| *o = Some(i));
        }
    }
    out
}

fn edges(t: &Triangle) -> [(Point3, Point3); 3] {
    [(t.a, t.b), (t.b, t.c), (t.c, t.a)]
}

fn lerp(a: Point3, b: Point3, t: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
}

/// The stretch of the edge `e` that the edge `f` lies along (both ends of
/// `f` within `CONTACT` of `e`'s line), clipped to `e`, when it is longer
/// than `CONTACT`: a shared point is not contact.
fn along(e: (Point3, Point3), f: (Point3, Point3)) -> Option<(Point3, Point3)> {
    let d = e.1 - e.0;
    let l2 = d.dot(d);
    if l2 <= CONTACT * CONTACT {
        return None;
    }
    let at = |p: Point3| (p - e.0).dot(d) / l2;
    let off = |p: Point3| {
        let q = p - lerp(e.0, e.1, at(p));
        q.dot(q).sqrt()
    };
    if off(f.0) > CONTACT || off(f.1) > CONTACT {
        return None;
    }
    let (lo, hi) = (at(f.0).min(at(f.1)).max(0.0), at(f.0).max(at(f.1)).min(1.0));
    ((hi - lo) * l2.sqrt() > CONTACT).then(|| (lerp(e.0, e.1, lo), lerp(e.0, e.1, hi)))
}

/// Does one facet stand on the other across the stretch `s` (one wholly
/// above it, reaching higher, the other wholly below, reaching lower)? A
/// wall face's own diagonal is not such a seam; two solids stacked flush
/// meet at one.
fn stacked(a: &Triangle, b: &Triangle, s: (Point3, Point3)) -> bool {
    let (lo, hi) = (s.0.z.min(s.1.z), s.0.z.max(s.1.z));
    let span = |t: &Triangle| (t.a.z.min(t.b.z).min(t.c.z), t.a.z.max(t.b.z).max(t.c.z));
    let on = |up: (f64, f64), down: (f64, f64)| up.0 >= lo - CONTACT && up.1 > hi + CONTACT && down.1 <= hi + CONTACT && down.0 < lo - CONTACT;
    on(span(a), span(b)) || on(span(b), span(a))
}

/// Do the pick's facets `a` and `b` join as one wall? They must be of one
/// body and share an edge stretch longer than `CONTACT` (a point is not
/// contact). A soup's facets that stand one on the other join not at all:
/// its bodies are not known, and two bodies stacked flush - with their caps
/// between or none - meet just so. (Two bodies side by side meet across
/// their own upright walls, which touch the pick and are not its own.)
fn joins(part: &[Triangle], body: &[Option<usize>], (a, b): (usize, usize)) -> bool {
    if body[a] != body[b] {
        return false;
    }
    let shared = edges(&part[a]).into_iter().find_map(|e| edges(&part[b]).into_iter().find_map(|f| along(e, f)));
    shared.is_some_and(|s| body[a].is_some() || !stacked(&part[a], &part[b], s))
}

/// The pick's own facets of `w` on the part: the upright facets within
/// `SKIN_SLACK` of it, one wall of one body, facet to facet along their
/// edges (`joins`). `Err` names a facet above `zmin` of a second such wall
/// (another body or face flush with the pick, which the undersize would
/// cut): the pick's wall is the one that reaches highest, so the facet
/// named is the flush one's.
pub(super) fn own_walls(w: &Wall, part: &[Triangle], body: &[Option<usize>], zmin: f64) -> Result<Vec<bool>, usize> {
    let mut left: Vec<usize> = (0..part.len())
        .filter(|&k| {
            let (p, nrm, _, _) = flat(&part[k]);
            let lo = (p[0].0.min(p[1].0).min(p[2].0), p[0].1.min(p[1].1).min(p[2].1));
            let hi = (p[0].0.max(p[1].0).max(p[2].0), p[0].1.max(p[1].1).max(p[2].1));
            nrm.z.abs() < FLAT && (nrm.x != 0.0 || nrm.y != 0.0) && w.near_box(lo, hi, SKIN_SLACK) && own(w, &p)
        })
        .collect();
    let mut mine = vec![false; part.len()];
    let mut read: Vec<(f64, usize)> = Vec::new(); // (top, a facet above zmin) of each wall read
    while let Some(s) = left.pop() {
        let (mut wall, mut todo) = (vec![s], vec![s]);
        while let Some(k) = todo.pop() {
            let mut j = 0;
            while j < left.len() {
                if joins(part, body, (k, left[j])) {
                    let n = left.swap_remove(j);
                    wall.push(n);
                    todo.push(n);
                } else {
                    j += 1;
                }
            }
        }
        if let Some(&k) = wall.iter().find(|&&k| flat(&part[k]).3 > zmin + 1e-6) {
            read.push((wall.iter().map(|&k| flat(&part[k]).3).fold(f64::NEG_INFINITY, f64::max), k));
        }
        wall.iter().for_each(|&k| mine[k] = true);
    }
    if read.len() > 1 {
        let top = read.iter().enumerate().max_by(|a, b| a.1 .0.total_cmp(&b.1 .0)).map_or(0, |(i, _)| i);
        return Err(read[if top == 0 { 1 } else { 0 }].1);
    }
    Ok(mine)
}

/// Two of the pick's own facets (`mine`) above `zmin` that face apart
/// across the pick's own material nearer than `reach` in plan - a fin, a
/// neck or a sharp tip of the pick itself, which the undersize on both
/// sides would thin through or remove: one of them and the distance.
pub(super) fn faces_itself(part: &[Triangle], mine: &[bool], zmin: f64, reach: f64) -> Option<(usize, f64)> {
    let up: Vec<usize> = (0..part.len()).filter(|&k| mine[k] && flat(&part[k]).3 > zmin + 1e-6).collect();
    let mid = |p: [P; 3]| ((p[0].0 + p[1].0 + p[2].0) / 3.0, (p[0].1 + p[1].1 + p[2].1) / 3.0);
    for (i, &a) in up.iter().enumerate() {
        let (pa, na, _, _) = flat(&part[a]);
        let na = (na.x, na.y);
        for &b in &up[i + 1..] {
            let (pb, nb, _, _) = flat(&part[b]);
            let nb = (nb.x, nb.y);
            let apart = dot(na, nb) < 0.0 && dot(sub(mid(pb), mid(pa)), na) < 0.0 && dot(sub(mid(pa), mid(pb)), nb) < 0.0;
            if apart {
                let d = tri_tri(pa, pb);
                if d < reach {
                    return Some((b, d));
                }
            }
        }
    }
    None
}
