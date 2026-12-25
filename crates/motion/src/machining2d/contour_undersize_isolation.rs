//! #8172: an undersize on PICKED walls may only remove material whose
//! nearest wall is the picked wall itself. The path law
//! (`contour_undersize_reach`) holds the tool off everything beyond the
//! picked wall's skin, the material within `u` (+ slack) of the picks;
//! this law makes sure that skin holds no other wall. Every wall facet of
//! the part (and of each kept or neighbour part) that comes within
//! `2u + SKIN_SLACK + KEEP` of a picked wall, above the lowest point the
//! tool goes, must be that wall's own, or the operation is refused by
//! name; nor may the pick face itself across that much of its own material
//! (a fin, neck or tip). Then any point the undersize removes (at
//! most `u + SKIN_SLACK` from the pick) is at least `u + KEEP` from every
//! other wall: no other wall loses material, and none is thinned through.
//!
//! The pick's own wall is read by IDENTITY (`PickIdentity`), never guessed
//! from the geometry: the facets the user picked, and those reached from
//! them along shared manifold edges within the same topological face of
//! the same solid where the model carries a face record. On a soup, nothing beyond
//! the picked facets is the pick's own. Two separate picks are other walls
//! to each other. The one exception is the wall that meets the end of a
//! picked open run at a square or blunter outside corner, of the pick's
//! solid and joined to it along an edge: the undersize trims that wall's
//! end, as it must.
//!
//! Provenance: our own distance law on the part's facets and the picked
//! outline (2D point/segment distances); no vendor source.

use crate::cl::Toolpath;
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

use super::face::GenError;

/// The picked wall's skin beyond the undersize (as `contour_undersize_reach`).
const SKIN_SLACK: f64 = 0.01;
/// What every other wall keeps beyond the undersize's reach: the gouge
/// tolerance.
const KEEP: f64 = super::UNDERSIZE_GOUGE_TOL;
/// A facet this flat is a floor or a top, the floor law's (clamped at 0).
const FLAT: f64 = 0.999;
/// A facet this upright is a wall for the corner rule.
const PLUMB: f64 = 1e-3;
/// Two facets of a corner wall this near in the wall's plane touch: the 1
/// um lattice.
const CONTACT: f64 = 0.001;
/// An outside corner at a run's end at least this square (cos of the
/// angle between the run, walked back, and the corner wall) is trimmed.
const SQUARE: f64 = 0.01;

type P = (f64, f64);

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn dot(a: P, b: P) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn cross(a: P, b: P) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn pt_seg(p: P, a: P, b: P) -> f64 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    let t = if l2 > 0.0 { (dot(sub(p, a), ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    let q = (a.0 + ab.0 * t, a.1 + ab.1 * t);
    (p.0 - q.0).hypot(p.1 - q.1)
}

fn seg_seg(a: P, b: P, c: P, d: P) -> f64 {
    let (r, s) = (sub(b, a), sub(d, c));
    let den = cross(r, s);
    if den.abs() > 1e-300 {
        let t = cross(sub(c, a), s) / den;
        let u = cross(sub(c, a), r) / den;
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            return 0.0;
        }
    }
    pt_seg(a, c, d).min(pt_seg(b, c, d)).min(pt_seg(c, a, b)).min(pt_seg(d, a, b))
}

/// One picked wall: a closed ring or an open run (runs that meet end to
/// end are one wall).
struct Wall {
    pts: Vec<P>,
    closed: bool,
    lo: P,
    hi: P,
}

impl Wall {
    fn new(pts: Vec<P>, closed: bool) -> Self {
        let lo = pts.iter().fold((f64::INFINITY, f64::INFINITY), |m, p| (m.0.min(p.0), m.1.min(p.1)));
        let hi = pts.iter().fold((f64::NEG_INFINITY, f64::NEG_INFINITY), |m, p| (m.0.max(p.0), m.1.max(p.1)));
        Self { pts, closed, lo, hi }
    }

    fn segs(&self) -> impl Iterator<Item = (P, P)> + '_ {
        let n = self.pts.len();
        let extra = usize::from(self.closed && n > 2);
        (0..n.saturating_sub(1) + extra).map(move |i| (self.pts[i], self.pts[(i + 1) % n]))
    }

    fn near_box(&self, lo: P, hi: P, d: f64) -> bool {
        lo.0 <= self.hi.0 + d && hi.0 >= self.lo.0 - d && lo.1 <= self.hi.1 + d && hi.1 >= self.lo.1 - d
    }

    fn dist(&self, p: P) -> f64 {
        if self.pts.len() == 1 {
            return (p.0 - self.pts[0].0).hypot(p.1 - self.pts[0].1);
        }
        self.segs().map(|(a, b)| pt_seg(p, a, b)).fold(f64::INFINITY, f64::min)
    }

    /// Distance from the projected facet `t` (a triangle, maybe flat to a
    /// segment) to this wall.
    fn dist_tri(&self, t: [P; 3]) -> f64 {
        if self.pts.first().is_some_and(|&q| inside(&t, q)) {
            return 0.0;
        }
        let mut best = f64::INFINITY;
        let segs: Vec<(P, P)> = if self.pts.len() == 1 { vec![(self.pts[0], self.pts[0])] } else { self.segs().collect() };
        for (a, b) in segs {
            for k in 0..3 {
                best = best.min(seg_seg(a, b, t[k], t[(k + 1) % 3]));
            }
        }
        best
    }
}

fn same(a: P, b: P) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) <= SKIN_SLACK
}

/// The picked rings, and the runs joined end to end into walls.
fn walls_of(rings: &[Vec<Point2>], runs: &[Vec<Point2>]) -> Vec<Wall> {
    let to = |v: &[Point2]| v.iter().map(|p| (p.x, p.y)).collect::<Vec<P>>();
    let mut out: Vec<Wall> = rings.iter().filter(|r| !r.is_empty()).map(|r| Wall::new(to(r), true)).collect();
    let mut open: Vec<Vec<P>> = runs.iter().filter(|r| !r.is_empty()).map(|r| to(r)).collect();
    while let Some(mut chain) = open.pop() {
        while let (Some(&head), Some(&tail)) = (chain.first(), chain.last()) {
            let Some(i) = open.iter().position(|o| {
                let (a, b) = (o[0], o[o.len() - 1]);
                same(tail, a) || same(tail, b) || same(head, a) || same(head, b)
            }) else {
                break;
            };
            let mut o = open.swap_remove(i);
            let (a, b) = (o[0], o[o.len() - 1]);
            if same(tail, a) {
                chain.extend(o.into_iter().skip(1));
            } else if same(tail, b) {
                o.reverse();
                chain.extend(o.into_iter().skip(1));
            } else if same(head, b) {
                o.extend(chain.into_iter().skip(1));
                chain = o;
            } else {
                o.reverse();
                o.extend(chain.into_iter().skip(1));
                chain = o;
            }
        }
        let closed = chain.len() > 2 && same(chain[0], chain[chain.len() - 1]);
        out.push(Wall::new(chain, closed));
    }
    out
}

/// The facet's projection, its outward normal, and its height span.
fn flat(t: &Triangle) -> ([P; 3], Point3, f64, f64) {
    let p = [(t.a.x, t.a.y), (t.b.x, t.b.y), (t.c.x, t.c.y)];
    (p, t.normal(), t.a.z.min(t.b.z).min(t.c.z), t.a.z.max(t.b.z).max(t.c.z))
}

/// Is `p` inside the triangle `t` (on its edge included)?
fn inside(t: &[P; 3], p: P) -> bool {
    let area = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    area.abs() > 1e-12 && {
        let s = [cross(sub(t[1], t[0]), sub(p, t[0])), cross(sub(t[2], t[1]), sub(p, t[1])), cross(sub(t[0], t[2]), sub(p, t[2]))];
        s.iter().all(|v| v * area >= 0.0)
    }
}

fn own(w: &Wall, p: &[P; 3]) -> bool {
    let mid = |a: P, b: P, s: f64| (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s);
    (0..3).all(|k| [0.0, 0.25, 0.5, 0.75].iter().all(|&s| w.dist(mid(p[k], p[(k + 1) % 3], s)) <= SKIN_SLACK))
}

fn refused(leave: f64, d: f64, near: P, z: f64, (what, keep): (&str, f64)) -> GenError {
    let most = ((d - keep) / 2.0).max(0.0);
    let or = if most > 0.0 { format!(" (or no deeper than -{most:.3})") } else { String::new() };
    GenError::invalid_at(
        format!(
            "undersize wall: at stock_to_leave {leave} mm {what} stands {d:.3} mm from the picked wall near ({:.3}, {:.3}) - an \
             undersize cuts only material whose nearest wall is the picked wall, so every other wall must stand at least twice \
             the undersize plus {keep} mm off it; set stock_to_leave to 0 or more{or}, or pick \
             each wall on its own",
            near.0, near.1
        ),
        Point3::new(near.0, near.1, z),
    )
}

/// The picked `rings` and `runs` on the part (`solids[0]`, what its picks
/// record of its facets `ident`) and its kept and neighbour parts (the
/// rest) at the negative stock `leave`: refused by name when any wall that
/// is not the pick's own, above the lowest point of `path`, stands within
/// `2u + SKIN_SLACK + KEEP` of a picked wall, two picked walls stand within
/// that plus `SKIN_SLACK` of each other, or a picked wall faces itself
/// across that much of its own material (a fin, neck or tip of the pick).
/// `Ok` at 0 or more without a read.
pub fn undersize_wall_isolation(
    path: &Toolpath,
    rings: &[Vec<Point2>],
    runs: &[Vec<Point2>],
    solids: &[&[Triangle]],
    ident: &PickIdentity,
    leave: f64,
) -> Result<(), GenError> {
    if leave.is_nan() || leave >= 0.0 {
        return Ok(());
    }
    let reach = 2.0 * -leave + SKIN_SLACK + KEEP;
    let zmin = path.moves.iter().filter(|m| m.from.is_finite() && m.to.is_finite()).map(|m| m.from.z.min(m.to.z)).fold(f64::INFINITY, f64::min);
    if !zmin.is_finite() {
        return Ok(());
    }
    let walls = walls_of(rings, runs);
    // Two picked walls: the other's own facets lie within SKIN_SLACK of it.
    for (i, a) in walls.iter().enumerate() {
        for b in &walls[i + 1..] {
            if !a.near_box(b.lo, b.hi, reach + SKIN_SLACK) {
                continue;
            }
            for &q in &b.pts {
                let d = a.dist(q);
                if d < reach + SKIN_SLACK {
                    return Err(refused(leave, d, q, zmin, ("another picked wall", 2.0 * SKIN_SLACK + KEEP)));
                }
            }
            for (s, e) in b.segs() {
                let d = a.segs().map(|(x, y)| seg_seg(x, y, s, e)).fold(f64::INFINITY, f64::min);
                if d < reach + SKIN_SLACK {
                    return Err(refused(leave, d, s, zmin, ("another picked wall", 2.0 * SKIN_SLACK + KEEP)));
                }
            }
        }
    }
    // The pick's own wall and corner walls are the part's (`solids[0]`),
    // never a kept or neighbour part's.
    let part = solids.first().copied().unwrap_or(&[]);
    let near_of = |w: &Wall, p: [P; 3]| p.iter().copied().min_by(|a, b| w.dist(*a).total_cmp(&w.dist(*b))).unwrap_or(p[0]);
    let (mut mine, mut corner) = (Vec::with_capacity(walls.len()), Vec::with_capacity(walls.len()));
    for w in &walls {
        let m = own_walls(w, part, ident);
        // Nor may the pick face itself across its own material that near.
        if let Some((k, d)) = faces_itself(part, &m, zmin, reach + SKIN_SLACK, -leave) {
            let (p, _, z0, _) = flat(&part[k]);
            return Err(refused(leave, d, near_of(w, p), z0.max(zmin), ("the picked wall's own far side (a fin, neck or tip of the pick)", 2.0 * SKIN_SLACK + KEEP)));
        }
        corner.push(corner_walls(w, part, ident, &m, zmin));
        mine.push(m);
    }
    for (k, f) in solids.iter().enumerate().flat_map(|(i, s)| s.iter().enumerate().map(move |(k, f)| ((i == 0).then_some(k), f))) {
        let (p, nrm, z0, hi) = flat(f);
        if hi <= zmin + 1e-6 || nrm.z.abs() >= FLAT || (nrm.x == 0.0 && nrm.y == 0.0 && nrm.z == 0.0) {
            continue; // below the tool, a floor or top, or no facet at all
        }
        let lo = (p[0].0.min(p[1].0).min(p[2].0), p[0].1.min(p[1].1).min(p[2].1));
        let hi2 = (p[0].0.max(p[1].0).max(p[2].0), p[0].1.max(p[1].1).max(p[2].1));
        for ((w, c), m) in walls.iter().zip(&corner).zip(&mine) {
            if !w.near_box(lo, hi2, reach) {
                continue;
            }
            let d = w.dist_tri(p);
            if d >= reach || k.is_some_and(|k| m[k] || c[k]) {
                continue;
            }
            let what = match k {
                Some(k) if ident.face(k).is_none() => NO_RECORD,
                _ => "a wall that was not picked",
            };
            return Err(refused(leave, d, near_of(w, p), z0.max(zmin), (what, SKIN_SLACK + KEEP)));
        }
    }
    Ok(())
}

/// The refusal's name for a part facet with no face record: on a soup only
/// the picked facets themselves are the pick's own.
const NO_RECORD: &str = "a wall that was not picked (the model carries no face record, so only the picked facets themselves are the pick's own)";

#[path = "contour_undersize_isolation_walls.rs"]
mod own_wall;
pub use own_wall::PickIdentity;
use own_wall::{corner_walls, faces_itself, own_walls};

#[cfg(test)]
#[path = "contour_undersize_isolation_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "contour_undersize_isolation_identity_tests.rs"]
mod identity_tests;
