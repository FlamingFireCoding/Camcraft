//! How the facets of a body stand to the bed of a vise (#10164, `seat_check_bed`): each one is cut
//! at the sides of the bed, so steel beside the bed is clear, and no box stands for the shape.
//!
//! Provenance: our own geometry; the cut at a plane is the one of `seat_check_shims`, and the side
//! of a face that has steel is the parity of the faces on a vertical line.

use super::bed;
use crate::geometry::{Point3, Triangle, transform_inverse_point, transform_point};
use crate::held_stock::TOL;
use crate::schema::Location;
use crate::vise::ViseParams;

/// How near to [`TOL`] a share is still a touch, mm: the rounding of the numbers.
const ROUNDING: f64 = 1e-6;

/// How a body stands to the bed of a vise.
pub(super) enum Read {
    /// No more than a touch.
    Clear,
    /// So much of its height is in the bed, mm.
    Deep(f64),
    /// It is an open mesh round the bed: on one side of the bed it has a face, and on the other
    /// side none. Nothing tells if the bed is in it.
    Open,
}

/// How a body stands to the bed of the vise `p` at `at`.
///
/// Its surface in the bed gives the heights. Where the lowest or the highest of it is a face
/// with steel on its far side, the steel goes on to the next face, or out of the bed. A body
/// with no surface in the bed is clear of it, or has all of it inside.
pub(super) fn read(p: &ViseParams, at: &Location, facets: &[Triangle], stands: &Location) -> Read {
    let [along, across, up] = bed(p);
    let seen = |q: Point3| {
        let q = transform_inverse_point(transform_point(q, stands.pos, stands.rot), at.pos, at.rot);
        [q.x, q.y, q.z]
    };
    let facets: Vec<[[f64; 3]; 3]> = facets.iter().map(|t| [seen(t.a), seen(t.b), seen(t.c)]).collect();
    // The lowest and the highest surface in the bed, each with a point of a face at that height.
    let (mut low, mut high) = ((f64::INFINITY, None), (f64::NEG_INFINITY, None));
    for f in &facets {
        let mut poly = f.to_vec();
        for (axis, r) in [(0, along), (1, across), (2, up)] {
            poly = cut(&poly, axis, r.0 + TOL + ROUNDING, 1.0);
            poly = cut(&poly, axis, r.1 - TOL - ROUNDING, -1.0);
        }
        if poly.is_empty() {
            continue;
        }
        let z = poly.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |z, q| (z.0.min(q[2]), z.1.max(q[2])));
        let n = poly.len() as f64;
        let mid = [0, 1].map(|k| poly.iter().map(|q| q[k]).sum::<f64>() / n);
        // A wall has no steel over it or under it to ask for. At one height a face goes first.
        let face = (area_from_above(f) > 0.0).then_some(mid);
        if z.0 < low.0 || (z.0 == low.0 && low.1.is_none()) {
            low = (z.0, face);
        }
        if z.1 > high.0 || (z.1 == high.0 && high.1.is_none()) {
            high = (z.1, face);
        }
    }
    let middle = 0.5 * (up.0 + up.1);
    if low.0 > high.0 {
        let mid = [0.5 * (along.0 + along.1), 0.5 * (across.0 + across.1)];
        let (under, over) = faces_at(&facets, mid, middle);
        return match (under.len() % 2, over.len() % 2) {
            (1, 1) => Read::Deep(up.1 - up.0),
            (0, 0) => Read::Clear,
            _ => Read::Open,
        };
    }
    let (mut z0, mut z1) = (low.0, high.0);
    if let Some(mid) = low.1 {
        let (under, _) = faces_at(&facets, mid, z0 - TOL);
        if under.len() % 2 == 1 {
            z0 = under.into_iter().fold(f64::NEG_INFINITY, f64::max);
        }
    }
    if let Some(mid) = high.1 {
        let (_, over) = faces_at(&facets, mid, z1 + TOL);
        if over.len() % 2 == 1 {
            z1 = over.into_iter().fold(f64::INFINITY, f64::min);
        }
    }
    // What was cut at the touch goes on to the end of the bed.
    let z0 = if z0 <= up.0 + TOL + 2.0 * ROUNDING { up.0 } else { z0 };
    let z1 = if z1 >= up.1 - TOL - 2.0 * ROUNDING { up.1 } else { z1 };
    // A sheet, or a face of an open mesh with no other face behind it: steel is there all the
    // same, and what is known of it is how far it is under the floor.
    Read::Deep(if z1 - z0 > TOL { z1 - z0 } else { up.1 - z0 })
}

/// Two times the area of a facet as it is seen from above.
fn area_from_above([a, b, c]: &[[f64; 3]; 3]) -> f64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
}

/// The heights of the facets on the vertical line at `at`: those under `z`, and those over it.
/// A line through the common edge of two facets meets one of them.
fn faces_at(facets: &[[[f64; 3]; 3]], at: [f64; 2], z: f64) -> (Vec<f64>, Vec<f64>) {
    let meets = |f: &&[[f64; 3]; 3]| {
        let right = |a: usize, b: usize| {
            // The same order for the two facets of an edge, so that the two agree.
            let (p, q) = if (f[a][1], f[a][0]) <= (f[b][1], f[b][0]) { (f[a], f[b]) } else { (f[b], f[a]) };
            (p[1] > at[1]) != (q[1] > at[1]) && at[0] < p[0] + (q[0] - p[0]) * (at[1] - p[1]) / (q[1] - p[1])
        };
        right(0, 1) ^ right(1, 2) ^ right(2, 0)
    };
    let height = |f: &[[f64; 3]; 3]| {
        let [a, b, c] = *f;
        let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        a[2] - (n[0] * (at[0] - a[0]) + n[1] * (at[1] - a[1])) / n[2]
    };
    facets.iter().filter(meets).map(height).filter(|h| h.is_finite()).partition(|h| *h < z)
}

/// The part of the convex `poly` on the side `sign` of the plane at `bound` on `axis`.
pub(in super::super) fn cut(poly: &[[f64; 3]], axis: usize, bound: f64, sign: f64) -> Vec<[f64; 3]> {
    let off = |q: &[f64; 3]| sign * (q[axis] - bound);
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (da, db) = (off(a), off(b));
        if da >= 0.0 {
            out.push(*a);
        }
        // The ends are on two sides, so `da - db` is not zero.
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push([0, 1, 2].map(|k| a[k] + t * (b[k] - a[k])));
        }
    }
    out
}
