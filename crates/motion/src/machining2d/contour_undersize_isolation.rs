//! #8172: an undersize on PICKED walls may only remove material whose
//! nearest wall is the picked wall itself. The path law
//! (`contour_undersize_reach`) holds the tool off everything beyond the
//! picked wall's skin, the material within `u` (+ slack) of the picks;
//! this law makes sure that skin holds no other wall. Every wall facet of
//! the part (and of each kept or neighbour part) that comes within
//! `2u + SKIN_SLACK + KEEP` of a picked wall, above the lowest point the
//! tool goes, must be that wall's own (within `SKIN_SLACK` of it), or the
//! operation is refused by name. Then any point the undersize removes (at
//! most `u + SKIN_SLACK` from the pick) is at least `u + KEEP` from every
//! other wall: no other wall loses material, and none is thinned through.
//! Two separate picks are other walls to each other. The one exception is
//! the wall that meets the end of a picked open run at a square or blunter
//! outside corner: the undersize trims that wall's end, as it must.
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
        let area = cross(sub(t[1], t[0]), sub(t[2], t[0]));
        let inside = |p: P| {
            area.abs() > 1e-12 && {
                let s = [cross(sub(t[1], t[0]), sub(p, t[0])), cross(sub(t[2], t[1]), sub(p, t[1])), cross(sub(t[0], t[2]), sub(p, t[2]))];
                s.iter().all(|v| v * area >= 0.0)
            }
        };
        if self.pts.first().copied().is_some_and(inside) {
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

/// The walls that meet a run's end at a square or blunter outside corner:
/// (end, outward run tangent, corner wall direction).
fn corners(w: &Wall, solids: &[&[Triangle]], zmin: f64) -> Vec<(P, P, P)> {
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
        for f in solids.iter().flat_map(|s| s.iter()) {
            let (p, nrm, _, hi) = flat(f);
            if hi <= zmin + 1e-6 || nrm.z.abs() > PLUMB || !p.iter().any(|&q| same(q, e)) {
                continue;
            }
            let far = p.iter().copied().max_by(|a, b| (a.0 - e.0).hypot(a.1 - e.1).total_cmp(&(b.0 - e.0).hypot(b.1 - e.1)));
            let Some(dir) = far.and_then(|q| unit(sub(q, e))) else { continue };
            let Some(out_n) = unit((nrm.x, nrm.y)) else { continue };
            if dot(out_n, t) > SQUARE && dot((-t.0, -t.1), dir) <= SQUARE {
                out.push((e, t, dir));
            }
        }
    }
    out
}

/// Is the projected upright facet `p` (normal `nrm`) on one of `corners`'
/// walls, the same way out?
fn on_corner(p: &[P; 3], nrm: Point3, corners: &[(P, P, P)]) -> bool {
    nrm.z.abs() <= PLUMB
        && corners.iter().any(|&(e, t, dir)| {
            dot((nrm.x, nrm.y), t) > 0.0
                && p.iter().all(|&q| {
                    let s = dot(sub(q, e), dir);
                    let perp = if s <= 0.0 { (q.0 - e.0).hypot(q.1 - e.1) } else { cross(dir, sub(q, e)).abs() };
                    perp <= SKIN_SLACK
                })
        })
}

fn own(w: &Wall, p: &[P; 3]) -> bool {
    let mid = |a: P, b: P, s: f64| (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s);
    (0..3).all(|k| [0.0, 0.25, 0.5, 0.75].iter().all(|&s| w.dist(mid(p[k], p[(k + 1) % 3], s)) <= SKIN_SLACK))
}

fn refused(leave: f64, d: f64, near: P, z: f64, (what, keep): (&str, f64)) -> GenError {
    let most = ((d - keep) / 2.0).max(0.0);
    GenError::invalid_at(
        format!(
            "undersize wall: at stock_to_leave {leave} mm {what} stands {d:.3} mm from the picked wall near ({:.3}, {:.3}) - an \
             undersize cuts only material whose nearest wall is the picked wall, so every other wall must stand at least twice \
             the undersize plus {keep} mm off it; set stock_to_leave to 0 or more (or no deeper than -{most:.3}), or pick \
             each wall on its own",
            near.0, near.1
        ),
        Point3::new(near.0, near.1, z),
    )
}

/// The picked `rings` and `runs` on the part (`solids[0]`) and its kept and
/// neighbour parts (the rest) at the negative stock `leave`: refused by
/// name when any wall that is not the pick's own, above the lowest point
/// of `path`, stands within `2u + SKIN_SLACK + KEEP` of a picked wall, or
/// two picked walls stand within that plus `SKIN_SLACK` of each other.
/// `Ok` at 0 or more without a read.
pub fn undersize_wall_isolation(path: &Toolpath, rings: &[Vec<Point2>], runs: &[Vec<Point2>], solids: &[&[Triangle]], leave: f64) -> Result<(), GenError> {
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
    let corners: Vec<Vec<(P, P, P)>> = walls.iter().map(|w| corners(w, solids, zmin)).collect();
    for f in solids.iter().flat_map(|s| s.iter()) {
        let (p, nrm, z0, hi) = flat(f);
        if hi <= zmin + 1e-6 || nrm.z.abs() >= FLAT || (nrm.x == 0.0 && nrm.y == 0.0 && nrm.z == 0.0) {
            continue; // below the tool, a floor or top, or no facet at all
        }
        let lo = (p[0].0.min(p[1].0).min(p[2].0), p[0].1.min(p[1].1).min(p[2].1));
        let hi2 = (p[0].0.max(p[1].0).max(p[2].0), p[0].1.max(p[1].1).max(p[2].1));
        for (w, c) in walls.iter().zip(&corners) {
            if !w.near_box(lo, hi2, reach) {
                continue;
            }
            let d = w.dist_tri(p);
            if d >= reach || own(w, &p) || on_corner(&p, nrm, c) {
                continue;
            }
            let near = p.iter().copied().min_by(|a, b| w.dist(*a).total_cmp(&w.dist(*b))).unwrap_or(p[0]);
            return Err(refused(leave, d, near, z0.max(zmin), ("a wall that was not picked", SKIN_SLACK + KEEP)));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "contour_undersize_isolation_tests.rs"]
mod tests;
