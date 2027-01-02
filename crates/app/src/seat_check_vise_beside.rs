//! The plain vise that stands beside the stock at the right height and is the only
//! workholding (#8305): the hold on it, and where it goes. Moved out of
//! `seat_check_vise` so that the file stays within the 400-line law.
//! Provenance: our own geometry over `vise_grip` and `held_stock`.

use std::f64::consts::FRAC_PI_2;

use super::SPARE;
use super::super::contact::{Face, SQUARE, on_edges};
use super::super::{Finding, Scene, Steel, Step};
use crate::geometry::{Point3, quat_from_axis_angle, quat_rotate_point};
use crate::held_stock::{Plan, TOL};
use crate::schema::Location;
use crate::vise::ViseParams;
use crate::vise_grip::{self, around};

/// The hold on vise `v` that stands beside the stock at the right height, when it is
/// the only workholding: it goes under the middle of the stock and closes on it.
pub(super) fn beside(s: &Scene, v: &Steel) -> Option<Finding> {
    let p = v.def.vise.as_ref()?;
    let mut f = s.hold(&v.name);
    (f.kind, f.what) = (super::super::HOLDS_NOTHING, format!("{SPARE}, and nothing else holds the part"));
    if !s.held.exact() {
        f.what.push_str(&format!(" for sure: the side faces of that stock are read to {:.3} mm only", s.held.cell()));
    }
    if super::super::alone::soft_jaws_at_it(s) {
        f.refusal = Some("soft jaws stand at the stock, and they need the vise round them".into());
        return Some(f);
    }
    let v_at = along_the_stock(s, p, v.at).unwrap_or(v.at);
    let plan = Plan::of(&v_at)?;
    let mid = middle(s, &plan);
    let floor = v.at.pos.z;
    match s.held.faces(&plan, (floor, floor + vise_grip::jaw_reach(p)), around(mid.0, p.jaw_width)) {
        Ok(Some(on)) => {
            let (closed, mut at) = vise_grip::closed_on(p, &plan, &v_at, on);
            let (dx, dy) = (plan.world(mid.0, 0.0), plan.world(0.0, 0.0));
            (at.pos.x, at.pos.y) = (at.pos.x + dx.0 - dy.0, at.pos.y + dx.1 - dy.1);
            if (closed.opening - p.opening).abs() > TOL {
                f.opening = Some((p.opening, closed.opening));
            }
            let face = Face { z: (floor, floor + vise_grip::jaw_reach(p)), wide: around(mid.0, p.jaw_width) };
            f.refusal = match on_edges(&s.held, &plan, [face; 2]) {
                Ok(edges) => edges.map(|why| format!("{why}: {SQUARE}")).or_else(|| closed.check().err()),
                Err(why) => Some(why),
            };
            f.steps = vec![Step::Vise(v.name.clone(), Box::new(closed)), Step::Move(v.name.clone(), at)];
        }
        Ok(None) => f.refusal = Some("its jaws do not reach the stock at this height".into()),
        Err(why) => f.refusal = Some(why),
    }
    Some(f)
}

/// The middle of the stock, in the frame of `plan`.
fn middle(s: &Scene, plan: &Plan) -> (f64, f64) {
    plan.local(0.5 * (s.all.min.x + s.all.max.x), 0.5 * (s.all.min.y + s.all.max.y))
}

/// `at`, turned to the nearest quarter turn when the stock has no side along the jaws
/// as they are: a corner of it would stand in them.
fn along_the_stock(s: &Scene, p: &ViseParams, at: Location) -> Option<Location> {
    let plan = Plan::of(&at)?;
    let x = quat_rotate_point(at.rot, Point3::new(1.0, 0.0, 0.0));
    let quarter = (x.y.atan2(x.x) / FRAC_PI_2).round() * FRAC_PI_2;
    let z = (at.pos.z, at.pos.z + vise_grip::jaw_reach(p));
    let side = s.held.outline(&plan, z, around(middle(s, &plan).0, p.jaw_width)).ok()?;
    let (lo, hi) = side.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o, f| (o.0.min(f.1), o.1.max(f.1)));
    if hi - lo <= s.held.tol {
        return Some(at);
    }
    Some(Location { rot: quat_from_axis_angle(2, quarter), ..at })
}
