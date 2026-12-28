//! The 3D gap of a cut to each "Do not touch" item, read with the verifier
//! (#8738). The keep-out region of an item is wider than the true one beside a
//! sloped or a stepped item: the part of the item that lies under the tip, by
//! less than the clearance, is widened by the full radius of the tool. So the
//! place of a walk that is nearest in the plane is not always the nearest one,
//! and an arc that passes the plane test can still be the nearest place in 3D.
//! Here such an arc is found and goes back to its chords.
//! Provenance: our own bisection on `AvoidSpec::hits_named`; no vendor material
//! consulted.

use camcraft_sim::verify::{AvoidItem, AvoidSpec, Warning};

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;

use super::super::arcs::{Seg, push_segs};
use super::{edges, seg_seg};

/// How near (mm) the bisection comes to the gap; an arc may come this much
/// nearer than it.
const GAP_EPS: f64 = 1e-6;

/// Each item alone, its clearance set to a gap that the walk itself has at some
/// place. So the walk's least gap to the item is not more than it.
pub(super) struct Gaps {
    z: f64,
    items: Vec<AvoidSpec>,
}

impl Gaps {
    /// The gap of `walk` at `z` from `from` to each item of `specs`, taken at
    /// the line that is nearest to the item's keep-out in `kos`. `None` when a
    /// gap cannot be read: no arc is then kept.
    pub(super) fn of(from: Point2, walk: &[Seg], z: f64, kos: &[Region], specs: &[AvoidSpec]) -> Option<Self> {
        let mut lines: Vec<(Point2, Point2)> = Vec::new();
        let mut at = from;
        for seg in walk {
            match seg {
                Seg::Line(qs) => {
                    for &q in qs {
                        lines.push((at, q));
                        at = q;
                    }
                }
                Seg::Arc { to, .. } => at = *to,
            }
        }
        let mut items = Vec::with_capacity(specs.len());
        for (ko, spec) in kos.iter().zip(specs) {
            let gap = |&(a, b): &(Point2, Point2)| edges(ko).map(|(c, d)| seg_seg(a, b, c, d)).fold(f64::INFINITY, f64::min);
            let &(a, b) = lines.iter().min_by(|m, n| gap(m).total_cmp(&gap(n)))?;
            let clearance = gap_of(spec, &path(a, z, &Seg::Line(vec![b])))?;
            items.push(AvoidSpec { clearance, ..spec.clone() });
        }
        Some(Self { z, items })
    }

    /// True when `arc` from `at` is not nearer to any item than its gap.
    pub(super) fn keeps(&self, at: Point2, arc: &Seg) -> bool {
        let path = path(at, self.z, arc);
        !path.moves.is_empty() && self.items.iter().all(|one| one.hits_named(&path, 0.0).is_ok_and(|h| h.is_empty()))
    }
}

/// The cut of `seg` from `at` with the tip at `z`.
fn path(at: Point2, z: f64, seg: &Seg) -> Toolpath {
    let mut b = PathBuilder::new(Point3::new(at.x, at.y, z));
    push_segs(&mut b, std::slice::from_ref(seg), z, 1.0);
    b.finish()
}

/// The 3D gap (mm) of `path` to the item of `one`, less at most [`GAP_EPS`].
///
/// The verifier rejects a facet that is further away than the clearance after one
/// distance, but it searches along the height of each other one. So the clearance
/// starts near the gap: at the gap to the nearest facet alone, which is not less
/// than the gap to the item. The gap found is asked once more of all the facets.
fn gap_of(one: &AvoidSpec, path: &Toolpath) -> Option<f64> {
    let parts = split(one);
    let off = |it: &AvoidItem| {
        let tris = it.tris.iter().flat_map(|t| [(t.a, t.b), (t.b, t.c), (t.c, t.a)]).map(|(p, q)| (Point2::new(p.x, p.y), Point2::new(q.x, q.y)));
        let edges = it.edges.iter().map(|(p, q)| (Point2::new(p[0], p[1]), Point2::new(q[0], q[1])));
        let sides: Vec<_> = tris.chain(edges).collect();
        let cuts = path.moves.iter().map(|m| (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y)));
        cuts.flat_map(|(a, b)| sides.iter().map(move |&(c, d)| seg_seg(a, b, c, d))).fold(f64::INFINITY, f64::min)
    };
    let front = parts.items.iter().map(|it| (off(it), it)).min_by(|m, n| m.0.total_cmp(&n.0))?.1.clone();
    let (_, hi) = bisect(AvoidSpec { items: vec![front], ..parts }, path, one.clearance.max(1.0))?;
    let (gap, _) = bisect(parts.clone(), path, hi)?;
    clear_of_all(parts, path, gap).then_some(gap)
}

/// Is no facet or edge of `parts` nearer to `path` than `gap`? None can be nearer
/// than a gap of 0 (the tool touches the item).
fn clear_of_all(mut parts: AvoidSpec, path: &Toolpath, gap: f64) -> bool {
    gap <= 0.0 || short(&mut parts, path, gap).is_some_and(|s| s.is_none_or(|s| s <= GAP_EPS))
}

/// Each facet and each edge of the items of `one` as an item of its own: the
/// verifier then names each one that it hits.
fn split(one: &AvoidSpec) -> AvoidSpec {
    let part = |tris, edges| AvoidItem { label: String::new(), tris, edges };
    let tris = one.items.iter().flat_map(|it| &it.tris).map(|&t| part(vec![t], Vec::new()));
    let edges = one.items.iter().flat_map(|it| &it.edges).map(|&e| part(Vec::new(), vec![e]));
    AvoidSpec { items: tris.chain(edges).collect(), cutter: one.cutter, clearance: one.clearance }
}

/// Two clearances at most [`GAP_EPS`] apart: the verifier has no hit of `path` on
/// `parts` at the first one (or it is 0), and has one at the second. The search
/// starts at `hi`, and goes up from there where that is no hit.
///
/// [`short`] drops the parts that a step does not hit, and no later step needs
/// them. It drops only at a step with a hit, and that step's clearance is the new
/// `hi`. Each later step is below `hi`, also one that goes up again after a step
/// with no hit (it is the middle of `lo` and `hi`). A part with no hit at `hi` has
/// none at a smaller clearance: the verifier widens each height of the tool by
/// the clearance, so the smaller tool is inside the larger one.
fn bisect(mut parts: AvoidSpec, path: &Toolpath, mut hi: f64) -> Option<(f64, f64)> {
    // The verifier's shortfall at a clearance is never less than the true one,
    // so clearance less shortfall is a lower end; beside an upright wall it is
    // the gap itself.
    let mut lo = loop {
        if let Some(s) = short(&mut parts, path, hi)? {
            break (hi - s).max(0.0);
        }
        hi *= 2.0;
        if hi > 1e6 {
            return None;
        }
    };
    if short(&mut parts, path, lo + GAP_EPS)?.is_some() {
        return Some((lo, lo + GAP_EPS));
    }
    while hi - lo > GAP_EPS {
        let mid = 0.5 * (lo + hi);
        match short(&mut parts, path, mid)? {
            Some(s) => {
                hi = mid;
                lo = lo.max(mid - s);
            }
            None => lo = mid,
        }
    }
    Some((lo, hi))
}

/// The verifier's largest shortfall of `path` at `clearance`, `Some(None)` for no
/// hit, and `None` when it cannot judge the path. After a hit, `parts` keeps only
/// the ones that it hits: the others have no hit at a smaller clearance.
fn short(parts: &mut AvoidSpec, path: &Toolpath, clearance: f64) -> Option<Option<f64>> {
    parts.clearance = clearance;
    let mut worst: Option<f64> = None;
    let mut hit = vec![false; parts.items.len()];
    for (w, _) in parts.hits_named(path, 0.0).ok()? {
        if let Warning::AvoidHit { item, short_mm, .. } = w {
            worst = Some(worst.map_or(short_mm, |s| s.max(short_mm)));
            if let Some(h) = (item as usize).checked_sub(1).and_then(|k| hit.get_mut(k)) {
                *h = true;
            }
        }
    }
    if worst.is_some() {
        let mut hit = hit.into_iter();
        parts.items.retain(|_| hit.next().unwrap_or(true));
    }
    Some(worst)
}

#[cfg(test)]
#[path = "contour_avoid_gap3_tests.rs"]
mod tests;
