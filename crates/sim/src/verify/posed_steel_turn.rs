//! The rotary-axis geometry of the posed steel sweep (`posed_steel`): the
//! turn that stands a pose upright, the #8085 A-rotary test, and the
//! point turns about an axis line. Moved out of `posed_steel.rs` for the
//! 400-line law (#5013 merge); the code is unchanged.

use crate::geometry::Point3;

use super::super::rotary::RotaryAxis;

/// Pose and rotary within this of the rotary's plane / of horizontal:
/// the rotary alone stands the pose upright.
const PLANE_TOL: f64 = 1e-6;

/// The signed turn about `ax` carrying the unit pose `a` onto machine
/// +Z - unique, both lying in the plane normal to the axis, so it is
/// the turn any controller makes whatever its sign convention. None
/// when the rotary alone cannot stand the pose upright (the pose out
/// of the plane, a non-horizontal or degenerate axis): the sample's
/// machine frame is unknown.
pub(in crate::verify) fn upright_turn(ax: &RotaryAxis, a: [f64; 3]) -> Option<f64> {
    let d = unit3(ax.dir)?;
    if d[2].abs() > PLANE_TOL || dot3(a, d).abs() > PLANE_TOL {
        return None;
    }
    let z = [0.0, 0.0, 1.0];
    let t = dot3(d, cross3(a, z)).atan2(dot3(a, z));
    t.is_finite().then_some(t)
}

/// #8085: is this move's turn one that a rotary along X (or -X) makes -
/// both poses in its plane, so the rotary alone stands each upright?
/// Only such a move may walk the [`super::midpose::short_letters`] (and only
/// on a machine that posts the turn the short way, [`super::sweep_on`]).
pub(in crate::verify) fn a_rotary_turns(ax: &RotaryAxis, a: [f64; 3], b: [f64; 3]) -> bool {
    unit3(ax.dir).is_some_and(|d| d[0].abs() >= 1.0 - PLANE_TOL) && upright_turn(ax, a).is_some() && upright_turn(ax, b).is_some()
}

/// `t` folded into (-pi, pi].
pub(in crate::verify) fn wrap(t: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    let w = t.rem_euclid(TAU);
    if w > PI { w - TAU } else { w }
}

/// Distance of `p` from the axis line; a degenerate axis reads as
/// unbounded, which the capsule test fails closed on.
pub(in crate::verify) fn off_axis(ax: &RotaryAxis, p: Point3) -> f64 {
    let Some(d) = unit3(ax.dir) else { return f64::INFINITY };
    let w = [p.x - ax.origin.x, p.y - ax.origin.y, p.z - ax.origin.z];
    let c = cross3(w, d);
    dot3(c, c).sqrt()
}

/// `p` turned by `t` about the axis line (Rodrigues' formula).
pub(in crate::verify) fn turn_about(ax: &RotaryAxis, p: Point3, t: f64) -> Point3 {
    let Some(d) = unit3(ax.dir) else { return Point3::new(f64::NAN, f64::NAN, f64::NAN) };
    let w = [p.x - ax.origin.x, p.y - ax.origin.y, p.z - ax.origin.z];
    let (s, c) = t.sin_cos();
    let k = cross3(d, w);
    let e = dot3(d, w) * (1.0 - c);
    Point3::new(
        ax.origin.x + w[0] * c + k[0] * s + d[0] * e,
        ax.origin.y + w[1] * c + k[1] * s + d[1] * e,
        ax.origin.z + w[2] * c + k[2] * s + d[2] * e,
    )
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(super) fn unit3(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = dot3(a, a).sqrt();
    (l.is_finite() && l > 1e-12).then(|| [a[0] / l, a[1] / l, a[2] / l])
}

pub(super) fn add(p: Point3, a: [f64; 3], s: f64) -> Point3 {
    Point3::new(p.x + a[0] * s, p.y + a[1] * s, p.z + a[2] * s)
}

pub(super) fn dist(a: Point3, b: Point3) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}
