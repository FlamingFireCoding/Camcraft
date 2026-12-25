//! #8647 beside a "Do not touch" item (#8529): a ring or a helix that the
//! item moved to a new start is crossed to at the level link's plane. On
//! the bore side that traverse crosses the core, which stands at the top of
//! the stock that the earlier work carried in. It rises to that top plus
//! the plunge height, for every arm and every pass link. `main` crossed at
//! the retract plane, through the core.
//!
//! The app's salt reads these rows (`stamp_8647::beside_an_item`): a class
//! whose program changes here must read Stale there.
//!
//! Gate map (#8647): covers camcraft_motion::machining2d
//! (contour_avoid_start, contour_avoid_emit, contour_step).
//! Provenance: the pocket and the item of issue #8529, our own test; no
//! vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, contour_avoid};

use super::contour_avoid_ring_start::{LEAD, issue_item, params, square};

/// The top of the carried stock. The retract plane of `params` stands at
/// Z 5, 4 mm under it, and clearance at Z 15.
const MATERIAL: f64 = 9.0;
const OVER_CORE: f64 = MATERIAL + 1.0;

fn carried(entry: Entry3D, transition: Entry3D, pass: Link, level: Link) -> ContourParams {
    let mut p = params(entry, LEAD, level);
    (p.links.transition, p.links.pass) = (Some(transition), pass);
    p.links.approach.material_top = Some(MATERIAL);
    p
}

/// The planes under clearance that the tool crosses at.
fn planes(t: &Toolpath, p: &ContourParams) -> Vec<f64> {
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && (m.to.z - m.from.z).abs() < 1e-9 && m.to.z < p.clearance_z - 1e-9)
        .filter(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6)
        .map(|m| m.to.z)
        .collect()
}

fn planned(p: &ContourParams) -> Toolpath {
    contour_avoid(&square(20.0), p, &issue_item()).expect("the pocket and the item of issue #8529")
}

/// The rows that the counted review of #8710 named: a Clearance pass link
/// under any arm, and Plunge under Plunge.
#[test]
fn a_ring_that_an_item_moved_is_crossed_to_over_the_carried_core() {
    let arms = [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc];
    for entry in arms {
        for transition in arms {
            for pass in [Link::Clearance, Link::Retract, Link::KeepDown] {
                let p = carried(entry, transition, pass, Link::Retract);
                let at = planes(&planned(&p), &p);
                assert!(at.iter().any(|z| (z - OVER_CORE).abs() < 1e-9), "{entry:?} / {transition:?} / {pass:?}: no traverse rises over the core: {at:?}");
            }
        }
    }
}

/// The scope's edge: where the level link is not Retract the traverse runs
/// at clearance, and nothing crosses at the raised plane.
#[test]
fn a_ring_that_an_item_moved_is_crossed_to_at_clearance_under_the_other_level_links() {
    for transition in [Entry3D::Plunge, Entry3D::Ramp, Entry3D::Helix, Entry3D::Arc] {
        for level in [Link::Clearance, Link::KeepDown] {
            let p = carried(transition, transition, Link::Clearance, level);
            let at = planes(&planned(&p), &p);
            assert!(at.is_empty(), "{transition:?} / {level:?}: {at:?}");
        }
    }
}
