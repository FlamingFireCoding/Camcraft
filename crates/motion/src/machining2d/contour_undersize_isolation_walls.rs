//! #8172: which facets of the part are the picked wall's own for
//! `contour_undersize_isolation`: the corner walls at a run's end, and the
//! wall within the skin, each the part's own and reached facet to facet.
//!
//! Provenance: our own adjacency law on the part's facets; no vendor source.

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
/// each within `CONTACT` of the last in the wall's plane. A facet on the
/// ray across a gap is another wall.
pub(super) fn corner_walls(w: &Wall, part: &[Triangle], zmin: f64) -> Vec<bool> {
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
                if tri_tri(a, ray[j].1) <= CONTACT { todo.push(ray.swap_remove(j)) } else { j += 1 }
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

/// Do two facets meet (a corner of one within `CONTACT` of an edge of the
/// other)?
fn touch(a: &Triangle, b: &Triangle) -> bool {
    let pt_seg3 = |p: Point3, a: Point3, b: Point3| {
        let (ab, ap) = (b - a, p - a);
        let t = (ap.dot(ab) / ab.dot(ab).max(1e-300)).clamp(0.0, 1.0);
        let q = Point3::new(ap.x - ab.x * t, ap.y - ab.y * t, ap.z - ab.z * t);
        q.dot(q).sqrt()
    };
    let near = |x: &Triangle, y: &Triangle| {
        [x.a, x.b, x.c].iter().any(|&p| [(y.a, y.b), (y.b, y.c), (y.c, y.a)].iter().any(|&(a, b)| pt_seg3(p, a, b) <= CONTACT))
    };
    near(a, b) || near(b, a)
}

/// The pick's own facets of `w` on the part: the upright facets within
/// `SKIN_SLACK` of it, one wall facet to facet. `Err` names a facet of a
/// second such wall above `zmin` (another body or face flush with the
/// pick, which the undersize would cut).
pub(super) fn own_walls(w: &Wall, part: &[Triangle], zmin: f64) -> Result<Vec<bool>, usize> {
    let mut mine = vec![false; part.len()];
    let mut left: Vec<usize> = (0..part.len())
        .filter(|&k| {
            let (p, nrm, _, _) = flat(&part[k]);
            let lo = (p[0].0.min(p[1].0).min(p[2].0), p[0].1.min(p[1].1).min(p[2].1));
            let hi = (p[0].0.max(p[1].0).max(p[2].0), p[0].1.max(p[1].1).max(p[2].1));
            nrm.z.abs() < FLAT && (nrm.x != 0.0 || nrm.y != 0.0) && w.near_box(lo, hi, SKIN_SLACK) && own(w, &p)
        })
        .collect();
    let mut one = false;
    while let Some(s) = left.pop() {
        let (mut wall, mut todo) = (vec![s], vec![s]);
        while let Some(k) = todo.pop() {
            let mut j = 0;
            while j < left.len() {
                if touch(&part[k], &part[left[j]]) {
                    let n = left.swap_remove(j);
                    wall.push(n);
                    todo.push(n);
                } else {
                    j += 1;
                }
            }
        }
        if let Some(&k) = wall.iter().find(|&&k| flat(&part[k]).3 > zmin + 1e-6) {
            if one {
                return Err(k);
            }
            one = true;
        }
        wall.iter().for_each(|&k| mine[k] = true);
    }
    Ok(mine)
}
