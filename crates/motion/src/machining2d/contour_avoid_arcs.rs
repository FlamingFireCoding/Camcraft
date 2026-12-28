//! Fit arcs again on the chords of a 2D Contour piece beside a "Do not
//! touch" item (#8664). `safe_walk` keeps each fitted arc that is clear of the
//! keep-out (#8600) and posts the arc that touches it as its chords. A piece
//! starts and ends at the keep-out, so its first arc often touches it: a bowed
//! wall was still posted as many short lines, though most of it is far from the
//! item. Here arcs are fitted again on those chords, away from the item. The
//! arcs that `safe_walk` kept stay as they are.
//!
//! A new arc must not bring the path nearer to any item than the walk it
//! starts from. Two tests hold that, item by item (#8738):
//! - In the plane, exact, with no sampling: its gap to the item's own keep-out
//!   is at least the walk's least gap to it plus the margin of [`gap_margin`].
//!   So an arc beside a second item is held to that item's own gap, not to
//!   the item that cuts the piece (also where the two keep-outs merge into
//!   one loop).
//! - In 3D, with the verifier ([`gap3`]): beside a sloped or a stepped
//!   item the keep-out reaches past the true one by a part of the clearance,
//!   so the plane alone does not tell which place is the nearest.
//!
//! Provenance: clean-room segment and circular-arc distance geometry over
//! `geo2d::Region`; no vendor material consulted.

use std::f64::consts::TAU;

use camcraft_sim::verify::AvoidSpec;

use crate::geo2d::{Point2, Region};

use super::arcs::{Seg, fit_arcs_sided};
use super::contour_avoid_clip::segs_clear_of;
use super::ring::dist;

#[path = "contour_avoid_gap3.rs"]
mod gap3;

/// The least margin (mm) an arc's gap to the keep-out must keep above the
/// walk's least gap; [`gap_margin`] raises it for a wide tool.
const GAP_MARGIN: f64 = 0.05;

/// The margin (mm) an arc's gap to each item's keep-out must keep above
/// the walk's least gap to it, with the keep-out pad `pad`. It covers the
/// facets of the keep-out polygon: beside an upright wall a point's true gap
/// is at least its gap to the polygon and at most that plus
/// [`AvoidSpec::keepout_slack`]. That error grows with the widest atom's
/// radius plus the clearance and pad (#8738: past [`GAP_MARGIN`] once that
/// sum passes 39.96 mm), so the margin follows it. Beside a sloped face the
/// polygon reaches out further than that; [`gap3`] holds the arc there.
pub(super) fn gap_margin(avoid: &AvoidSpec, pad: f64) -> f64 {
    GAP_MARGIN.max(avoid.keepout_slack(pad) + 1e-6)
}

/// Each item at one Z (#8738). Built only when a piece of a ring at that Z
/// needs it (its fitted walk touches the keep-out), then kept for the other
/// pieces and rings at that Z; a ring at another Z drops it. The
/// `AvoidSink` that holds it lives for one job, with one `AvoidSpec`.
#[derive(Default)]
pub(super) struct ItemKeepouts {
    /// The Z (bits) and pad of the rings now cut.
    at: Option<(u64, u64)>,
    /// The items at `at`, once built; `Err` when one failed to build.
    built: Option<Result<Items, ()>>,
}

/// The items that have a keep-out at the height `z` of the tool tip.
pub(super) struct Items {
    z: f64,
    /// The keep-out of each item, the parts of the union. Empty with one
    /// item: the union is that item's.
    kos: Vec<Region>,
    /// Each item alone, in the order of `kos`.
    specs: Vec<AvoidSpec>,
    /// Their [`gap_margin`].
    margin: f64,
}

impl ItemKeepouts {
    /// The rings now cut are at `z`, with the keep-out pad `pad`.
    pub(super) fn at(&mut self, z: f64, pad: f64) {
        let key = Some((z.to_bits(), pad.to_bits()));
        if self.at != key {
            self.at = key;
            self.built = None;
        }
    }

    /// The items at the Z of [`Self::at`]. `None` when one keep-out fails to
    /// build: the caller then posts the walk it has.
    pub(super) fn get(&mut self, avoid: &AvoidSpec) -> Option<&Items> {
        let (z, pad) = self.at.map(|(z, pad)| (f64::from_bits(z), f64::from_bits(pad)))?;
        let built = self.built.get_or_insert_with(|| {
            let mut out = Items { z, kos: Vec::new(), specs: Vec::new(), margin: gap_margin(avoid, pad) };
            if avoid.items.len() < 2 {
                out.specs.push(avoid.clone());
                return Ok(out);
            }
            for item in &avoid.items {
                let one = AvoidSpec { items: vec![item.clone()], cutter: avoid.cutter, clearance: avoid.clearance };
                let r = one.keepout_region(z, z, pad).map_err(|_| ())?;
                if !r.is_empty() {
                    out.kos.push(r);
                    out.specs.push(one);
                }
            }
            Ok(out)
        });
        built.as_ref().ok()
    }
}

/// `walk` from `from`, clear of `ko`, with arcs fitted again on its lines
/// (#8664); its arcs stay. `None` when no new arc is kept: the caller then posts
/// `walk`. See [`refit`] for the rule in the plane; each arc that passes it
/// is tried in 3D too.
pub(super) fn refit_chords(
    from: Point2,
    walk: &[Seg],
    ko: &Region,
    items: &Items,
    tol: f64,
    air_left: Option<bool>,
) -> Option<Vec<Seg>> {
    let kos = if items.kos.is_empty() { std::slice::from_ref(ko) } else { &items.kos };
    let gaps = std::cell::LazyCell::new(|| gap3::Gaps::of(from, walk, items.z, kos, &items.specs));
    let clear3 = |at: Point2, arc: &Seg| gaps.as_ref().is_some_and(|g| g.keeps(at, arc));
    let out = refit(from, walk, ko, (kos, items.margin), tol, air_left, &clear3)?;
    let arcs = |w: &[Seg]| w.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
    (arcs(&out) > arcs(walk)).then_some(out)
}

/// `walk` with arcs fitted again on its lines, whose keep-outs per item are
/// `items` (#8738). Each item has its own floor: the walk's least gap to
/// that item's keep-out plus `margin` (from [`gap_margin`]). Each chord that
/// comes within an item's floor and `tol` of that item's keep-out stays a
/// line; arcs are fitted on each run of the other chords, and each arc that
/// touches `ko`, comes within an item's floor of that item's keep-out, or
/// fails `clear3`, goes back to its chords. `None` when a fit does not follow
/// the vertices of its run.
fn refit(
    from: Point2,
    walk: &[Seg],
    ko: &Region,
    (items, margin): (&[Region], f64),
    tol: f64,
    air_left: Option<bool>,
    clear3: Clear3,
) -> Option<Vec<Seg>> {
    let floors: Vec<f64> = items.iter().map(|it| walk_gap(from, walk, it) + margin).collect();
    let near = |a: Point2, b: Point2| {
        items.iter().zip(&floors).any(|(it, &f)| edges(it).any(|(c, d)| seg_seg(a, b, c, d) < f + tol.max(0.0)))
    };
    let mut out: Vec<Seg> = Vec::new();
    let mut at = from;
    for seg in walk {
        let qs = match seg {
            Seg::Arc { to, .. } => {
                out.push(seg.clone());
                at = *to;
                continue;
            }
            Seg::Line(qs) => qs,
        };
        let mut poly = vec![at];
        poly.extend_from_slice(qs);
        at = *qs.last()?;
        let mut k = 0usize;
        while k + 1 < poly.len() {
            if near(poly[k], poly[k + 1]) {
                push_line(&mut out, &poly[k + 1..=k + 1]);
                k += 1;
                continue;
            }
            let mut e = k + 1;
            while e + 1 < poly.len() && !near(poly[e], poly[e + 1]) {
                e += 1;
            }
            let run = &poly[k..=e];
            for seg in keep_arcs(run, &fit_arcs_sided(run, tol, air_left), ko, (items, &floors), clear3)? {
                match seg {
                    Seg::Line(qs) => push_line(&mut out, &qs),
                    arc => out.push(arc),
                }
            }
            k = e;
        }
    }
    Some(out)
}

/// The 3D test of an arc from a point.
type Clear3<'a> = &'a dyn Fn(Point2, &Seg) -> bool;

/// `walk` of `poly` with each arc that touches `ko`, comes within an item's
/// floor (`floors`, one per keep-out in `items`) of that item's keep-out, or
/// fails `clear3`, replaced by its own chords.
fn keep_arcs(poly: &[Point2], walk: &[Seg], ko: &Region, (items, floors): (&[Region], &[f64]), clear3: Clear3) -> Option<Vec<Seg>> {
    let mut out: Vec<Seg> = Vec::new();
    let mut i = 0usize;
    for seg in walk {
        match seg {
            Seg::Line(qs) => {
                for &q in qs {
                    i = vertex_after(poly, i, q)?;
                }
                push_line(&mut out, qs);
            }
            Seg::Arc { center, ccw, to } => {
                let j = vertex_after(poly, i, *to)?;
                let from = poly[i];
                let keep = segs_clear_of(from, std::slice::from_ref(seg), ko)
                    && items.iter().zip(floors).all(|(it, &f)| arc_gap(from, *center, *ccw, *to, it) >= f)
                    && clear3(from, seg);
                if keep {
                    out.push(seg.clone());
                } else {
                    push_line(&mut out, &poly[i + 1..=j]);
                }
                i = j;
            }
        }
    }
    (i + 1 == poly.len()).then_some(out)
}

/// The first index after `i` where `poly` holds exactly `q`.
fn vertex_after(poly: &[Point2], i: usize, q: Point2) -> Option<usize> {
    (i + 1..poly.len()).find(|&k| poly[k] == q)
}

/// The least gap of `walk` from `from` to `ko`: 0 where a vertex is inside.
fn walk_gap(from: Point2, walk: &[Seg], ko: &Region) -> f64 {
    let mut at = from;
    let mut g = f64::INFINITY;
    for seg in walk {
        match seg {
            Seg::Line(qs) => {
                for &q in qs {
                    g = g.min(chain_gap(&[at, q], ko));
                    at = q;
                }
            }
            Seg::Arc { center, ccw, to } => {
                g = g.min(arc_gap(at, *center, *ccw, *to, ko));
                at = *to;
            }
        }
    }
    g
}

/// Append `qs` to `out`, joining a line that ends `out`.
fn push_line(out: &mut Vec<Seg>, qs: &[Point2]) {
    if let Some(Seg::Line(last)) = out.last_mut() {
        last.extend_from_slice(qs);
    } else if !qs.is_empty() {
        out.push(Seg::Line(qs.to_vec()));
    }
}

/// Each edge of the loops of `ko`.
fn edges(ko: &Region) -> impl Iterator<Item = (Point2, Point2)> + '_ {
    ko.loops().iter().flat_map(|l| {
        let p = l.points();
        (0..p.len()).map(move |k| (p[k], p[(k + 1) % p.len()]))
    })
}

/// The least gap of the chain `poly` to `ko`: 0 where a vertex is inside.
fn chain_gap(poly: &[Point2], ko: &Region) -> f64 {
    if poly.iter().any(|&q| ko.contains(q)) {
        return 0.0;
    }
    let mut g = f64::INFINITY;
    for w in poly.windows(2) {
        for (c, d) in edges(ko) {
            g = g.min(seg_seg(w[0], w[1], c, d));
        }
    }
    g
}

/// The least gap of the arc from `a` about `center` to `to` to the edges of `ko`.
fn arc_gap(a: Point2, center: Point2, ccw: bool, to: Point2, ko: &Region) -> f64 {
    let rad = dist(a, center);
    let a0 = (a.y - center.y).atan2(a.x - center.x);
    let a1 = (to.y - center.y).atan2(to.x - center.x);
    let dir = if ccw { 1.0 } else { -1.0 };
    let sweep = (dir * (a1 - a0)).rem_euclid(TAU);
    if !(rad.is_finite() && sweep.is_finite()) {
        return 0.0;
    }
    let arc = Arc {
        center,
        rad,
        a0,
        dir,
        sweep,
        ends: [a, to],
    };
    edges(ko)
        .map(|(c, d)| arc.gap_to_seg(c, d))
        .fold(f64::INFINITY, f64::min)
}

struct Arc {
    center: Point2,
    rad: f64,
    a0: f64,
    dir: f64,
    sweep: f64,
    ends: [Point2; 2],
}

impl Arc {
    /// Is the direction from the center to `p` inside the sweep?
    fn spans(&self, p: Point2) -> bool {
        let a = (p.y - self.center.y).atan2(p.x - self.center.x);
        (self.dir * (a - self.a0)).rem_euclid(TAU) <= self.sweep
    }

    fn gap_to_point(&self, p: Point2) -> f64 {
        if self.spans(p) {
            (dist(p, self.center) - self.rad).abs()
        } else {
            dist(p, self.ends[0]).min(dist(p, self.ends[1]))
        }
    }

    /// Exact: the ends of either, the foot of the center on the segment,
    /// and a crossing of the circle inside the sweep.
    fn gap_to_seg(&self, c: Point2, d: Point2) -> f64 {
        let mut g = self.gap_to_point(c).min(self.gap_to_point(d));
        g = g
            .min(pt_seg(self.ends[0], c, d))
            .min(pt_seg(self.ends[1], c, d));
        let (ex, ey) = (d.x - c.x, d.y - c.y);
        let len2 = ex * ex + ey * ey;
        if len2 > 0.0 {
            let (fx, fy) = (c.x - self.center.x, c.y - self.center.y);
            let t = -(fx * ex + fy * ey) / len2;
            if (0.0..=1.0).contains(&t) {
                g = g.min(self.gap_to_point(Point2::new(c.x + ex * t, c.y + ey * t)));
            }
            // Circle crossings: |f + e t| = rad.
            let b = fx * ex + fy * ey;
            let disc = b * b - len2 * (fx * fx + fy * fy - self.rad * self.rad);
            if disc >= 0.0 {
                for t in [(-b - disc.sqrt()) / len2, (-b + disc.sqrt()) / len2] {
                    if (0.0..=1.0).contains(&t)
                        && self.spans(Point2::new(c.x + ex * t, c.y + ey * t))
                    {
                        return 0.0;
                    }
                }
            }
        }
        g
    }
}

fn pt_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (ex, ey) = (b.x - a.x, b.y - a.y);
    let len2 = ex * ex + ey * ey;
    let t = if len2 > 0.0 {
        (((p.x - a.x) * ex + (p.y - a.y) * ey) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist(p, Point2::new(a.x + ex * t, a.y + ey * t))
}

fn seg_seg(a: Point2, b: Point2, c: Point2, d: Point2) -> f64 {
    let orient =
        |p: Point2, q: Point2, r: Point2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    let (d1, d2) = (orient(a, b, c), orient(a, b, d));
    let (d3, d4) = (orient(c, d, a), orient(c, d, b));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return 0.0;
    }
    pt_seg(a, c, d)
        .min(pt_seg(b, c, d))
        .min(pt_seg(c, a, b))
        .min(pt_seg(d, a, b))
}

#[cfg(test)]
#[path = "contour_avoid_arcs_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "contour_avoid_arcs_wide_tests.rs"]
mod wide_tests;
