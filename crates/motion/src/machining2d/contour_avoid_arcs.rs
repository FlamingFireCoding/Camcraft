//! Keep each clear fitted arc of a 2D Contour piece beside a "Do not touch"
//! item (#8664). `safe_walk` used to drop every arc of a piece when one of
//! them touched the keep-out, so a blended corner or a bowed wall far from
//! the item was posted as many short lines. Here only the arcs that touch
//! the keep-out, or that come nearer to it than the piece's own chords
//! already do, go back to their chords; every other arc stays.
//!
//! The nearness test is exact: the gap of a chord or an arc to each edge of
//! the keep-out's loops, with no sampling. An arc is kept only where its gap
//! is at least the piece's least chord gap plus [`GAP_MARGIN`], so the
//! posted path never comes nearer to the item than main's all-chord walk.
//! Provenance: clean-room segment and circular-arc distance geometry over
//! `geo2d::Region`; no vendor material consulted.

use std::f64::consts::TAU;

use crate::geo2d::{Point2, Region};

use super::arcs::{Seg, fit_arcs_sided};
use super::contour_avoid_clip::segs_clear_of;
use super::ring::dist;

/// The margin (mm) an arc's gap to the keep-out must keep above the
/// piece's least chord gap. It covers the keep-out region's own polygon
/// error against the item, so a kept arc is not nearer to the item than
/// the nearest chord of main's walk.
const GAP_MARGIN: f64 = 0.05;

/// The fitted walk of `poly` beside `ko` (#8664). Each chord that comes
/// within the piece's least chord gap plus [`GAP_MARGIN`] and `tol` of `ko`
/// stays a line; arcs are fitted again on each run of the other chords, and
/// each arc that touches `ko`, or comes within that least gap plus
/// [`GAP_MARGIN`] of it, goes back to its chords. `None` when a fitted walk
/// does not follow the vertices of its run: the caller then posts chords.
pub(super) fn keep_clear_arcs(
    poly: &[Point2],
    ko: &Region,
    tol: f64,
    air_left: Option<bool>,
) -> Option<Vec<Seg>> {
    let floor = chain_gap(poly, ko) + GAP_MARGIN;
    let near = |k: usize| {
        edges(ko).any(|(c, d)| seg_seg(poly[k], poly[k + 1], c, d) < floor + tol.max(0.0))
    };
    let mut out: Vec<Seg> = Vec::new();
    let mut k = 0usize;
    while k + 1 < poly.len() {
        if near(k) {
            push_line(&mut out, &poly[k + 1..=k + 1]);
            k += 1;
            continue;
        }
        let mut e = k + 1;
        while e + 1 < poly.len() && !near(e) {
            e += 1;
        }
        let run = &poly[k..=e];
        for seg in keep_arcs(run, &fit_arcs_sided(run, tol, air_left), ko, floor)? {
            match seg {
                Seg::Line(qs) => push_line(&mut out, &qs),
                arc => out.push(arc),
            }
        }
        k = e;
    }
    Some(out)
}

/// `walk` of `poly` with each arc that touches `ko`, or comes within
/// `floor` of it, replaced by its own chords.
fn keep_arcs(poly: &[Point2], walk: &[Seg], ko: &Region, floor: f64) -> Option<Vec<Seg>> {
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
                    && arc_gap(from, *center, *ccw, *to, ko) >= floor;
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
