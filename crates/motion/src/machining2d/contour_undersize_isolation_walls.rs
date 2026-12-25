//! #8172: which facets of the part are the picked wall's own for
//! `contour_undersize_isolation`, by IDENTITY, never by a guess at the
//! geometry: the facets the user picked (`PickIdentity::picked`), and the
//! facets reached from them along shared manifold edges (two facets, no
//! third) within the same topological face of the same solid, where the
//! model carries a face record. On a soup (no record) nothing beyond the
//! picked facets is the pick's own.
//! The corner walls at a run's end follow the same rule.
//!
//! Provenance: our own identity law over the pick records and the face
//! tables this repo lands; no vendor source.

use std::collections::HashMap;

use super::*;

/// What the pick records of the part's facets (#8172): the facets the user
/// picked, by the pick's own face, chain or patch identity, and each
/// facet's solid and topological face where the model carries a face
/// record (`None` on a soup). A facet past the end of either list is not
/// picked and has no face: a short record exempts nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickIdentity {
    pub picked: Vec<bool>,
    pub face: Vec<Option<(u32, u32)>>,
}

impl PickIdentity {
    fn picked(&self, k: usize) -> bool {
        self.picked.get(k).copied().unwrap_or(false)
    }

    pub(super) fn face(&self, k: usize) -> Option<(u32, u32)> {
        self.face.get(k).copied().flatten()
    }
}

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

/// The corner walls of `w` on the part: a corner facet that shares an edge
/// with the pick's own wall (`mine`) of its own solid, and the facets on
/// its ray (faced its way out) reached from it along shared manifold edges
/// within its topological face. A facet of a soup, of another solid or face, or
/// across a gap is another wall.
pub(super) fn corner_walls(w: &Wall, part: &[Triangle], ident: &PickIdentity, mine: &[bool], zmin: f64) -> Vec<bool> {
    let mut wall = vec![false; part.len()];
    for (e, t, dir, seed) in corners(w, part, zmin) {
        let Some(face) = ident.face(seed) else { continue };
        if wall[seed] {
            continue;
        }
        let ray: Vec<usize> = (0..part.len())
            .filter(|&k| ident.face(k) == Some(face) && {
                let (p, nrm, _, _) = flat(&part[k]);
                on_ray(&p, nrm, (e, t, dir))
            })
            .collect();
        let (lo, hi) = ray.iter().chain([&seed]).map(|&k| bounds(&part[k])).fold(
            ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
            |(lo, hi), (a, b)| (std::array::from_fn(|i| lo[i].min(a[i])), std::array::from_fn(|i| hi[i].max(b[i]))),
        );
        let joins = Edges::new(part, |t| {
            let (a, b) = bounds(t);
            (0..3).all(|i| a[i] <= hi[i] + CONTACT && b[i] >= lo[i] - CONTACT)
        });
        let meets = |m: usize| mine[m] && ident.face(m).is_some_and(|f| f.0 == face.0) && joins.joined(m, seed);
        if !(0..part.len()).any(meets) {
            continue;
        }
        flood(&joins, &ray, seed, &mut wall);
    }
    wall
}

/// Mark `seed` and every facet of `among` reached from it along shared
/// manifold edges ([`Edges::joined`]) in `out`.
fn flood(joins: &Edges, among: &[usize], seed: usize, out: &mut [bool]) {
    let mut todo = vec![seed];
    while let Some(k) = todo.pop() {
        if std::mem::replace(&mut out[k], true) {
            continue;
        }
        todo.extend(among.iter().copied().filter(|&j| !out[j] && joins.joined(k, j)));
    }
}

/// The grid that [`Edges`] files facet corners on: wider than `CONTACT`, so
/// every corner within `CONTACT` of a point lies in its cell or one of the
/// 26 around it.
const CELL: f64 = 0.01;

fn cell(p: Point3) -> [i64; 3] {
    [p.x, p.y, p.z].map(|v| (v / CELL).floor() as i64)
}

fn bounds(t: &Triangle) -> ([f64; 3], [f64; 3]) {
    let v = [t.a, t.b, t.c].map(|p| [p.x, p.y, p.z]);
    (std::array::from_fn(|i| v[0][i].min(v[1][i]).min(v[2][i])), std::array::from_fn(|i| v[0][i].max(v[1][i]).max(v[2][i])))
}

/// The facets that can carry an edge of a flood, filed by the grid cell of
/// each corner. The flood crosses only a manifold edge: one that exactly
/// the two facets it joins carry. A third facet on it (two shells meeting
/// along the edge, as when a record names two solids' walls one face)
/// stops the flood there, and what lies past it is another wall.
struct Edges<'a> {
    part: &'a [Triangle],
    cells: HashMap<[i64; 3], Vec<usize>>,
}

impl<'a> Edges<'a> {
    /// File every facet of `part` that `keep` holds; it must hold each one
    /// that can carry an edge the flood asks about.
    fn new(part: &'a [Triangle], keep: impl Fn(&Triangle) -> bool) -> Self {
        let mut cells: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
        for (k, t) in part.iter().enumerate().filter(|(_, t)| keep(t)) {
            for p in [t.a, t.b, t.c] {
                let v = cells.entry(cell(p)).or_default();
                if v.last() != Some(&k) {
                    v.push(k);
                }
            }
        }
        Self { part, cells }
    }

    /// Do facets `a` and `b` share a whole edge that no third filed facet
    /// carries?
    fn joined(&self, a: usize, b: usize) -> bool {
        edges(&self.part[a]).into_iter().any(|e| carries(&self.part[b], e) && self.carriers(e) == 2)
    }

    /// How many filed facets carry the edge `e`.
    fn carriers(&self, e: (Point3, Point3)) -> usize {
        let c = cell(e.0);
        let mut near: Vec<usize> = (0..27_i64)
            .filter_map(|d| self.cells.get(&[c[0].saturating_add(d / 9 - 1), c[1].saturating_add(d / 3 % 3 - 1), c[2].saturating_add(d % 3 - 1)]))
            .flatten()
            .copied()
            .collect();
        near.sort_unstable();
        near.dedup();
        near.into_iter().filter(|&k| carries(&self.part[k], e)).count()
    }
}

/// The gap between two triangles in one plane (0 where they meet).
fn tri_tri(a: [P; 3], b: [P; 3]) -> f64 {
    if a.iter().any(|&q| inside(&b, q)) || b.iter().any(|&q| inside(&a, q)) {
        return 0.0;
    }
    (0..9).map(|i| seg_seg(a[i / 3], a[(i / 3 + 1) % 3], b[i % 3], b[(i % 3 + 1) % 3])).fold(f64::INFINITY, f64::min)
}

fn edges(t: &Triangle) -> [(Point3, Point3); 3] {
    [(t.a, t.b), (t.b, t.c), (t.c, t.a)]
}

/// Does facet `t` carry the whole edge `e` (both ends within `CONTACT`)?
fn carries(t: &Triangle, e: (Point3, Point3)) -> bool {
    let near = |p: Point3, q: Point3| (p - q).dot(p - q) <= CONTACT * CONTACT;
    edges(t).into_iter().any(|f| (near(e.0, f.0) && near(e.1, f.1)) || (near(e.0, f.1) && near(e.1, f.0)))
}

/// The pick's own facets of `w` on the part: the upright facets within
/// `SKIN_SLACK` of it that the user picked, and those reached from them
/// along shared manifold edges within the same topological face of the
/// same solid. Every other facet near the pick is another wall.
pub(super) fn own_walls(w: &Wall, part: &[Triangle], ident: &PickIdentity) -> Vec<bool> {
    let near: Vec<usize> = (0..part.len())
        .filter(|&k| {
            let (p, nrm, _, _) = flat(&part[k]);
            let lo = (p[0].0.min(p[1].0).min(p[2].0), p[0].1.min(p[1].1).min(p[2].1));
            let hi = (p[0].0.max(p[1].0).max(p[2].0), p[0].1.max(p[1].1).max(p[2].1));
            nrm.z.abs() < FLAT && (nrm.x != 0.0 || nrm.y != 0.0) && w.near_box(lo, hi, SKIN_SLACK) && own(w, &p)
        })
        .collect();
    let mut mine = vec![false; part.len()];
    let mut joins = None;
    for &s in near.iter().filter(|&&k| ident.picked(k)) {
        if mine[s] {
            continue;
        }
        let Some(face) = ident.face(s) else {
            mine[s] = true;
            continue;
        };
        // Every facet that carries an edge of a `near` facet stands within
        // `SKIN_SLACK + CONTACT` of the pick.
        let joins = joins.get_or_insert_with(|| {
            Edges::new(part, |t| {
                let (lo, hi) = bounds(t);
                w.near_box((lo[0], lo[1]), (hi[0], hi[1]), SKIN_SLACK + CONTACT)
            })
        });
        let same: Vec<usize> = near.iter().copied().filter(|&k| ident.face(k) == Some(face)).collect();
        flood(joins, &same, s, &mut mine);
    }
    mine
}

/// Two outward normals this near square are not opposed (f32 and 1 um
/// grid noise on a 90 degree corner).
const OPPOSED: f64 = 1e-6;

/// Two of the pick's own facets (`mine`) above `zmin` that face apart
/// across the pick's own material - a fin, a neck or a sharp tip of the
/// pick itself, which the undersize `u` on both sides would thin through
/// or remove: one of them and the distance. Apart facets nearer than
/// `reach` in plan refuse; two that meet at a corner of interior angle θ
/// refuse only when the undersize's offsets meet beyond `reach` of the
/// corner (`u / sin(θ/2)`), a tip sharper than an ordinary corner.
pub(super) fn faces_itself(part: &[Triangle], mine: &[bool], zmin: f64, reach: f64, u: f64) -> Option<(usize, f64)> {
    let up: Vec<usize> = (0..part.len()).filter(|&k| mine[k] && flat(&part[k]).3 > zmin + 1e-6).collect();
    let mid = |p: [P; 3]| ((p[0].0 + p[1].0 + p[2].0) / 3.0, (p[0].1 + p[1].1 + p[2].1) / 3.0);
    let plan = |n: Point3| {
        let l = n.x.hypot(n.y);
        if l > 0.0 { (n.x / l, n.y / l) } else { (0.0, 0.0) }
    };
    for (i, &a) in up.iter().enumerate() {
        let (pa, na, _, _) = flat(&part[a]);
        let na = plan(na);
        for &b in &up[i + 1..] {
            let (pb, nb, _, _) = flat(&part[b]);
            let nb = plan(nb);
            let c = dot(na, nb);
            if c >= -OPPOSED || dot(sub(mid(pb), mid(pa)), na) >= 0.0 || dot(sub(mid(pa), mid(pb)), nb) >= 0.0 {
                continue;
            }
            let d = tri_tri(pa, pb);
            let thin = if d <= CONTACT { u / ((1.0 + c) / 2.0).sqrt() >= reach } else { d < reach };
            if thin {
                return Some((b, d));
            }
        }
    }
    None
}
