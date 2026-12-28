//! Arcs in place of short lines in a finished 2D Contour beside a "Do not
//! touch" item (#8664). A piece starts and ends at the item's keep-out, so the
//! arc fitted there touches it, and `safe_walk` posts such an arc as its chords
//! (#8600): a bowed wall was many short lines, though most of it is far from
//! the item.
//!
//! The rule (#8738): the path is made complete first. Then new arcs replace runs
//! of lines in it. So each move of the result is a move of that path, unchanged,
//! or a new arc from one of its vertices to another over a run of its lines
//! ([`holds`] reads that on the result). A lead, a link, a blend, a tab and an arc
//! of the path never change.
//!
//! A new arc is a part of an arc that the ring has there without the items, on the
//! same level ([`RingArcs`]). Where such a part covers fewer lines, a new fit under
//! that arc counts, if it stands off the lines by no more than that arc does, to
//! either side. So along the wall a new arc is no worse than the path without the
//! items. And it is no more than the tolerance off its lines, and no nearer to any
//! item than the lines of the cut that it is in ([`gap3`]).
//!
//! Provenance: elementary circle and chord geometry; no vendor material
//! consulted.

use std::collections::HashMap;
use std::f64::consts::TAU;

use camcraft_sim::verify::{AVOID_VERIFY_TOL, AvoidSpec};

use crate::cl::{ArcPlane, Move, MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::arcs::{Seg, fit_arcs_sided};
use super::contour::ContourParams;
use super::ring::{Ring, dist};

#[path = "contour_avoid_gap3.rs"]
mod gap3;
use gap3::{Cut, Items};

/// What counts as the same distance (mm) between two readings of a wall, at the
/// tolerance `tol`: a hundredth part of it, and no more than a fifth of the
/// rounding of a posted coordinate with 3 decimals.
fn same(tol: f64) -> f64 {
    (tol / 100.0).min(1e-4)
}

/// An arc of a ring that no item cut: its center and way round, and its end,
/// which tells it from the next arc on the same circle.
#[derive(Clone, Copy, PartialEq)]
struct RingArc {
    center: Point2,
    ccw: bool,
    to: Point2,
}

/// The arcs that the rings and the cuts between tabs have without the items, by
/// the chords below them: for each level its height, and the arc or `None`.
#[derive(Default)]
pub(super) struct RingArcs {
    of: HashMap<[u64; 4], Vec<(f64, Option<RingArc>)>>,
    /// Each ring read so far with the arc over each of its chords: a ring is on
    /// many levels.
    read: Vec<(Vec<Point2>, Vec<Option<RingArc>>)>,
}

impl RingArcs {
    /// Read the arcs of `poly`, a ring or a cut between two tabs at the height `z`,
    /// before an item cuts it. The contour without items makes the same fit.
    pub(super) fn read(&mut self, z: f64, poly: &[Point2], p: &ContourParams) {
        let known = self.read.iter().position(|(q, _)| q == poly);
        let k = known.unwrap_or_else(|| {
            let mut over = vec![None; poly.len().saturating_sub(1)];
            for (a, e, center, ccw) in arcs_of(poly, p) {
                over[a..e].fill(Some(RingArc { center, ccw, to: poly[e] }));
            }
            self.read.push((poly.to_vec(), over));
            self.read.len() - 1
        });
        for (w, &arc) in poly.windows(2).zip(&self.read[k].1) {
            self.of.entry(chord(w[0].x, w[0].y, w[1].x, w[1].y)).or_default().push((z, arc));
        }
    }

    /// [`Self::read`] for the whole ring `pts`, from its first point.
    pub(super) fn read_ring(&mut self, z: f64, pts: Vec<Point2>, p: &ContourParams) {
        let ring = Ring::new(pts);
        self.read(z, &ring.arc_between(0.0, ring.len), p);
    }

    /// The arc over the line `m` on its own level. `None` where the ring has a line
    /// there without the items too, or where two rings of the level disagree.
    fn over(&self, m: &Move) -> Option<RingArc> {
        let known = self.of.get(&chord(m.from.x, m.from.y, m.to.x, m.to.y)).filter(|_| flat_line(m))?;
        let mut arcs = known.iter().filter(|(z, _)| *z == m.from.z).map(|(_, arc)| *arc);
        let first = arcs.next()?;
        first.filter(|_| arcs.all(|arc| arc == first))
    }
}

/// The arcs that the contour's own fit has on `poly`: the index of the point where
/// each one starts and ends, its center and its way round.
fn arcs_of<'a>(poly: &'a [Point2], p: &ContourParams) -> impl Iterator<Item = (usize, usize, Point2, bool)> + use<'a> {
    let mut i = 0;
    fit_arcs_sided(poly, p.tolerance, Some(p.climb)).into_iter().filter_map(move |seg| match seg {
        Seg::Line(qs) => {
            i += qs.len();
            None
        }
        Seg::Arc { center, ccw, to } => {
            let a = i;
            i = (a + 1..poly.len()).find(|&k| poly[k] == to)?;
            Some((a, i, center, ccw))
        }
    })
}

fn chord(ax: f64, ay: f64, bx: f64, by: f64) -> [u64; 4] {
    [ax, ay, bx, by].map(f64::to_bits)
}

/// A new arc in the place of the moves `at..end`.
struct Swap {
    at: usize,
    end: usize,
    arc: Move,
}

/// `path` with parts of the arcs in `rings` in place of runs of its lines, or
/// `path` itself where there is no such run or [`checked`] does not pass the result.
pub(super) fn refit(path: Toolpath, rings: &RingArcs, p: &ContourParams, avoid: &AvoidSpec) -> Toolpath {
    #[cfg(test)]
    rule_tests::GIVEN.set(Some(path.clone()));
    let items = Items::of(avoid);
    let mut swaps = Vec::new();
    let mut at = 0;
    while at < path.moves.len() {
        let end = cut_end(&path, at);
        swaps.extend(arcs_on(&path.moves[at..end], at, rings, p, &items).unwrap_or_default());
        at = end.max(at + 1);
    }
    if swaps.is_empty() {
        return path;
    }
    let next = splice(&path, &swaps);
    checked(path, next, p.tolerance, avoid)
}

/// `next`, or `path` where `next` breaks the rule of this file at the tolerance
/// `tol`, or where the verifier of the items refuses it.
fn checked(path: Toolpath, next: Toolpath, tol: f64, avoid: &AvoidSpec) -> Toolpath {
    let clear = || avoid.hits_named(&next, AVOID_VERIFY_TOL).is_ok_and(|hits| hits.is_empty());
    if holds(&path, &next, tol) && clear() { next } else { path }
}

/// The end of the lines from move `at` on that are one cut: one height and one
/// feed. A span that the control compensates is no cut here: the post writes other
/// moves there.
fn cut_end(path: &Toolpath, at: usize) -> usize {
    let first = &path.moves[at];
    let free = |i: usize| path.comps.iter().all(|c| i < c.first || i > c.last);
    let more = |i: usize, m: &Move| free(i) && flat_line(m) && m.from.z == first.from.z && m.feed == first.feed;
    at + path.moves[at..].iter().enumerate().take_while(|(k, m)| more(at + k, m)).count()
}

/// The new arcs in `cut`, the lines from move `at` on. `None` when an item cannot
/// be read.
fn arcs_on(cut: &[Move], at: usize, rings: &RingArcs, p: &ContourParams, items: &Items) -> Option<Vec<Swap>> {
    let mut out = Vec::new();
    let mut read: Option<(Vec<Cut>, Vec<f64>)> = None;
    let mut a = 0;
    for run in cut.chunk_by(|m, n| rings.over(m) == rings.over(n)) {
        let arcs = rings.over(&run[0]).map(|ring| (ring, parts(ring, run, a, p))).filter(|(_, arcs)| !arcs.is_empty());
        if let Some((ring, arcs)) = arcs {
            if read.is_none() {
                let lines: Vec<Cut> = cut.iter().map(Cut::line).collect();
                let least = items.least(&lines)?;
                read = Some((lines, least));
            }
            let (lines, least) = read.as_ref()?;
            for s in arcs {
                if items.keeps(&Cut::arc(&s.arc, &lines[s.at..s.end], p.tolerance), least)? {
                    out.push(s);
                    continue;
                }
                // Away from the items a shorter part can still be an arc. It is no
                // more than the tolerance off its lines, so over lines that are that
                // much farther than the least gap it is not nearer than that gap.
                let near = items.near(&lines[s.at..s.end], least, p.tolerance)?;
                let mut k = s.at;
                for same in near.chunk_by(|m, n| m == n) {
                    if !same[0] {
                        out.extend(parts(ring, &cut[k..k + same.len()], k, p));
                    }
                    k += same.len();
                }
            }
        }
        a += run.len();
    }
    out.iter_mut().for_each(|s| (s.at, s.end) = (s.at + at, s.end + at));
    Some(out)
}

/// `ring` over the lines `run` (from line `at` on): its longest part between two
/// vertices on its circle; or, where they cover more lines, the arcs that the
/// contour's own fit finds there and that stand off their lines by no more than
/// `ring` does off the same lines, to either side.
fn parts(ring: RingArc, run: &[Move], at: usize, p: &ContourParams) -> Vec<Swap> {
    let (radius, same) = (dist(ring.to, ring.center), same(p.tolerance));
    let on = |q: Point3| (dist(xy(q), ring.center) - radius).abs() <= same;
    let ends = run.iter().position(|m| on(m.from)).zip(run.iter().rposition(|m| on(m.to)));
    let own = ends.filter(|(a, e)| a < e).and_then(|(a, e)| swap(&run[a..=e], at + a, ring.center, ring.ccw, p));
    if own.as_ref().is_some_and(|s| s.end - s.at == run.len()) {
        return own.into_iter().collect();
    }
    let poly: Vec<Point2> = run.iter().take(1).map(|m| xy(m.from)).chain(run.iter().map(|m| xy(m.to))).collect();
    let mut fit = Vec::new();
    for (a, e, center, ccw) in arcs_of(&poly, p) {
        let (pts, ends) = (&poly[a..=e], [dist(poly[a], center), dist(poly[e], center)]);
        let (new, own) = (most(off_lines(center, ends, pts)), most(off_lines(ring.center, [radius; 2], pts)));
        if ccw == ring.ccw && new.0 <= own.0 + same && new.1 <= own.1 + same {
            fit.extend(swap(&run[a..e], at + a, center, ccw, p));
        }
    }
    let lines = |v: &[Swap]| v.iter().map(|s| s.end - s.at).sum::<usize>();
    let own: Vec<Swap> = own.into_iter().collect();
    if lines(&fit) > lines(&own) { fit } else { own }
}

/// The arc about `center` over `lines`. `None` where the builder posts it as a line
/// (its floor for short arcs), or where it leaves the lines.
fn swap(lines: &[Move], at: usize, center: Point2, ccw: bool, p: &ContourParams) -> Option<Swap> {
    let mut b = PathBuilder::new(lines.first()?.from);
    b.push_arc(MoveKind::Feed, lines.last()?.to, lines[0].feed, center, ccw);
    let arc = *b.moves().first().filter(|m| on_lines(m, lines, p.tolerance))?;
    Some(Swap { at, end: at + lines.len(), arc })
}

fn xy(p: Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

/// How far (mm) an arc about `c`, with these radii at its ends, stands off each of
/// the lines through `pts` at the most: away from `c`, and to it. A ray from the
/// center meets the arc and the line below it: on a line the distance to the
/// center is least at the foot, or at an end, and most at an end.
fn off_lines(c: Point2, ends: [f64; 2], pts: &[Point2]) -> impl Iterator<Item = (f64, f64)> + use<'_> {
    pts.windows(2).map(move |w| {
        let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
        let t = (((c.x - w[0].x) * dx + (c.y - w[0].y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let least = dist(Point2::new(w[0].x + dx * t, w[0].y + dy * t), c);
        let most = dist(w[0], c).max(dist(w[1], c));
        (ends[0].max(ends[1]) - least, most - ends[0].min(ends[1]))
    })
}

/// The most of each side over all the lines.
fn most(off: impl Iterator<Item = (f64, f64)>) -> (f64, f64) {
    off.fold((0.0, 0.0), |a: (f64, f64), b| (a.0.max(b.0), a.1.max(b.1)))
}

/// `path` with each of `swaps` in it.
fn splice(path: &Toolpath, swaps: &[Swap]) -> Toolpath {
    let moved = |i: usize| i - swaps.iter().filter(|s| s.end <= i).map(|s| s.end - s.at - 1).sum::<usize>();
    let mut next = path.clone();
    for c in &mut next.comps {
        (c.first, c.last) = (moved(c.first), moved(c.last));
    }
    next.moves.clear();
    let mut at = 0;
    for s in swaps {
        next.moves.extend_from_slice(&path.moves[at..s.at]);
        next.moves.push(s.arc);
        at = s.end;
    }
    next.moves.extend_from_slice(&path.moves[at..]);
    next
}

/// The rule on the result: each move of `next` is the next move of `path`,
/// unchanged, or an arc from vertex to vertex of `path` that lies within `reach`
/// (mm) of the run of lines in its place; and each compensated span holds the
/// moves it held.
fn holds(path: &Toolpath, next: &Toolpath, reach: f64) -> bool {
    let mut left = path.moves.as_slice();
    for m in &next.moves {
        let n = if left.first() == Some(m) {
            1
        } else {
            let lines = left.iter().take_while(|l| flat_line(l) && l.feed == m.feed && l.from.z == m.from.z).count();
            match left[..lines].iter().position(|l| l.to == m.to) {
                Some(k) if on_lines(m, &left[..=k], reach) => k + 1,
                _ => return false,
            }
        };
        left = &left[n..];
    }
    let spans = |t: &Toolpath| t.comps.iter().map(|c| t.moves.get(c.first..=c.last).map(<[Move]>::to_vec)).collect::<Vec<_>>();
    left.is_empty() && spans(path) == spans(next)
}

/// A straight feed at one height, with no pose of its own.
fn flat_line(m: &Move) -> bool {
    m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == m.to.z && m.axis.is_none() && m.rotary.is_none()
}

/// Is `m` a flat feed arc over `lines`, from the start of the first one to the
/// end of the last one, no point of it more than `reach` (mm) off them?
fn on_lines(m: &Move, lines: &[Move], reach: f64) -> bool {
    let (Some(arc), Some(first), Some(last)) = (m.arc, lines.first(), lines.last()) else {
        return false;
    };
    let ends = m.from == first.from && m.to == last.to && m.from.z == m.to.z;
    if !ends || m.kind != MoveKind::Feed || arc.plane != ArcPlane::Xy {
        return false;
    }
    let c = arc.center;
    let dir = if arc.ccw { 1.0 } else { -1.0 };
    let turn = |l: &Move| {
        let (ax, ay, bx, by) = (l.from.x - c.x, l.from.y - c.y, l.to.x - c.x, l.to.y - c.y);
        dir * (ax * by - ay * bx).atan2(ax * bx + ay * by)
    };
    let sweep = (dir * ((m.to.y - c.y).atan2(m.to.x - c.x) - (m.from.y - c.y).atan2(m.from.x - c.x))).rem_euclid(TAU);
    let pts: Vec<Point2> = std::iter::once(xy(m.from)).chain(lines.iter().map(|l| xy(l.to))).collect();
    let mut off = off_lines(c, [dist(xy(m.from), c), dist(xy(m.to), c)], &pts);
    off.all(|(out, inward)| out.max(inward) <= reach) && (lines.iter().map(turn).sum::<f64>() - sweep).abs() < 1e-6
}

#[cfg(test)]
#[path = "contour_avoid_arcs_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "contour_avoid_arcs_rule_tests.rs"]
mod rule_tests;
