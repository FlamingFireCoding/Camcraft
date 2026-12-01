//! The tilted probe's geometry (#5120): the disc read square to a
//! move's tool axis, the ring plane that the axis states, and the two
//! closed-form box bounds that keep a station from spending a read
//! where no material can be. The rings, their point counts and the
//! read budget are the upright probe's (`stock::disc_in_material`),
//! turned into the basis.
//! Provenance: the textbook exterior distance of an axis-aligned box
//! and the textbook slab clip of a ray; the ring sampling is the
//! stock check's own.

use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::Stock;

/// [`super::stock::disc_in_material`]'s ring read about `p`, in the
/// plane of the orthonormal basis `(u, v)`: the disc of a tilted probe.
/// The first hit stops the walk.
pub(super) fn disc_in_material_about(
    stock: &Stock, p: Point3, u: [f64; 3], v: [f64; 3], r: f64, thr: f64, reads: &mut usize,
) -> Result<bool, ()> {
    let probe = |w: f64, t: f64| {
        let d = stock.distance(Point3::new(
            p.x + w * u[0] + t * v[0],
            p.y + w * u[1] + t * v[1],
            p.z + w * u[2] + t * v[2],
        ));
        d.is_finite() && d < -thr
    };
    *reads = reads.checked_sub(1).ok_or(())?;
    if probe(0.0, 0.0) {
        return Ok(true);
    }
    let radius_cells = r / stock.cell();
    // The rings need at least π(r / cell)² reads, even before rounding
    // each ring's point count up. Refuse a large disc before iterating.
    if std::f64::consts::PI * radius_cells.powi(2) > *reads as f64 {
        return Err(());
    }
    let rings = radius_cells.ceil() as usize;
    for ring in 1..=rings {
        let radius = r * (ring as f64 / rings as f64);
        let points = (std::f64::consts::TAU * radius / stock.cell()).ceil() as usize;
        *reads = reads.checked_sub(points).ok_or(())?;
        for k in 0..points {
            let a = std::f64::consts::TAU * (k as f64 / points as f64);
            if probe(radius * a.cos(), radius * a.sin()) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Two unit vectors square to the unit `axis`: the ring plane of a
/// tilted probe. `u` crosses `axis` with the world axis it leans away
/// from the most, so the cross product never degenerates (a unit vector
/// keeps a component of at least 1/√3 on some world axis) and `v`
/// closes the right-handed basis.
#[must_use]
pub(super) fn square_basis(axis: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let e = if axis[0].abs() <= axis[1].abs() && axis[0].abs() <= axis[2].abs() {
        [1.0, 0.0, 0.0]
    } else if axis[1].abs() <= axis[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = cross(axis, e);
    let n = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    let u = [u[0] / n, u[1] / n, u[2] / n];
    (u, cross(axis, u))
}

/// Whether the disc of `radius` about `q`, square to `axis`, can meet
/// the box at all. The disc is flat in the plane through `q` along the
/// basis `(u, v)`: its points all lie in that plane, so the read is
/// skipped when the box lies on one side of the plane, or when no box
/// point projects within `radius` of `q` into the plane. Both bounds
/// are closed form over the box's eight corners, and the in-plane one
/// over-approximates the box's projection with its bounding rectangle,
/// so a skip never hides a point that the disc could hold.
#[must_use]
pub(super) fn disc_reaches_box(q: Point3, axis: [f64; 3], u: [f64; 3], v: [f64; 3], radius: f64, lo: Point3, hi: Point3) -> bool {
    let (mut near, mut far) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut pl, mut ph) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for cx in [lo.x, hi.x] {
        for cy in [lo.y, hi.y] {
            for cz in [lo.z, hi.z] {
                let (d, dx, dy, dz) = (
                    (cx - q.x) * axis[0] + (cy - q.y) * axis[1] + (cz - q.z) * axis[2],
                    cx - q.x,
                    cy - q.y,
                    cz - q.z,
                );
                near = near.min(d);
                far = far.max(d);
                let (w, t) = (dx * u[0] + dy * u[1] + dz * u[2], dx * v[0] + dy * v[1] + dz * v[2]);
                pl[0] = pl[0].min(w);
                ph[0] = ph[0].max(w);
                pl[1] = pl[1].min(t);
                ph[1] = ph[1].max(t);
            }
        }
    }
    if near > 0.0 || far < 0.0 {
        return false;
    }
    let (mut gap, mut out2) = ([0.0; 2], 0.0);
    for a in 0..2 {
        gap[a] = if pl[a] > 0.0 {
            pl[a]
        } else if ph[a] < 0.0 {
            -ph[a]
        } else {
            0.0
        };
        out2 += gap[a] * gap[a];
    }
    out2.sqrt() <= radius
}

/// The t interval of the ray `p + t·axis` inside the stock box grown by
/// `radius`: only there can the disc of `radius` about a station of the
/// ray meet material. The textbook slab clip; empty reads `(∞, −∞)`.
#[must_use]
pub(super) fn axis_span(p: Point3, axis: [f64; 3], lo: Point3, hi: Point3, radius: f64) -> (f64, f64) {
    let (lo, hi, q) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z], [p.x, p.y, p.z]);
    let (mut t0, mut t1) = (f64::NEG_INFINITY, f64::INFINITY);
    for a in 0..3 {
        let (l, h, d) = (lo[a] - radius, hi[a] + radius, axis[a]);
        if d == 0.0 {
            if q[a] < l || q[a] > h {
                return (f64::INFINITY, f64::NEG_INFINITY);
            }
        } else {
            let (mut ta, mut tb) = ((l - q[a]) / d, (h - q[a]) / d);
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            t0 = t0.max(ta);
            t1 = t1.min(tb);
        }
    }
    (t0, t1)
}
