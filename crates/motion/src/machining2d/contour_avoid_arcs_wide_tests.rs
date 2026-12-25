//! Pin of the margin for a wide tool (#8738): beside a holder of R64 the
//! keep-out polygon (63 sides a circle) reaches up to 0.08 mm past the
//! true one over its flat sides, and almost not at all in the middle of a
//! facet. A fixed margin of 0.05 mm let an arc over a facet's middle stay
//! nearer to the item than the piece's nearest chord over a flat side.
//! The gaps here are true ones: to the item's edge less the holder's
//! reach, sampled, independent of the keep-out polygon.
//! Provenance: our own test geometry; no vendor material.

use super::super::contour_avoid_clip::safe_walk;
use super::super::fillet::Legal;
use super::super::{ContourParams, Lead, Side};
use super::*;
use crate::tools::ToolGeom;
use camcraft_sim::verify::{AvoidItem, Cutter};

/// The arc fit's tolerance: the bump's chords sag 0.045 mm under it.
const TOL: f64 = 0.05;

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 80.0,
        retract_z: 75.0,
        top_z: 0.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: TOL,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: crate::entry::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: crate::path_picks::PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The least true gap of each arc of `walk` from `from`, sampled at 1 µm.
fn true_arc_gaps(from: Point2, walk: &[Seg], gap: impl Fn(Point2) -> f64) -> Vec<f64> {
    let mut at = from;
    let mut out = Vec::new();
    for s in walk {
        match s {
            Seg::Line(qs) => at = *qs.last().expect("a line has points"),
            Seg::Arc { center, ccw, to } => {
                let rad = dist(at, *center);
                let a0 = (at.y - center.y).atan2(at.x - center.x);
                let a1 = (to.y - center.y).atan2(to.x - center.x);
                let dir = if *ccw { 1.0 } else { -1.0 };
                let sweep = (dir * (a1 - a0)).rem_euclid(TAU);
                let n = ((sweep * rad / 1e-3).ceil() as usize).max(8);
                out.push(
                    (0..=n)
                        .map(|k| a0 + dir * sweep * k as f64 / n as f64)
                        .map(|a| gap(Point2::new(center.x + rad * a.cos(), center.y + rad * a.sin())))
                        .fold(f64::INFINITY, f64::min),
                );
                at = *to;
            }
        }
    }
    out
}

#[test]
fn beside_a_wide_holder_a_kept_arc_is_no_nearer_to_the_item_than_the_nearest_chord() {
    // An item edge at Z 55 from (-30, 0) to (0, 0); the tool's holder (R64,
    // Z 45..65 over the tip) reaches it, the flute and shank do not. The
    // true keep-out at Z 0 is the edge grown by 64.02 (holder + pad).
    let (pad, reach) = (0.02, 64.02);
    let avoid = AvoidSpec {
        items: vec![AvoidItem {
            label: "E".into(),
            tris: vec![],
            edges: vec![([-30.0, 0.0, 55.0], [0.0, 0.0, 55.0])],
        }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 15.0,
            shank_radius: 3.0,
            shank_len: 30.0,
            holder_radius: 64.0,
            holder_len: 20.0,
        }),
        clearance: 0.0,
    };
    let (e0, e1) = (Point2::new(-30.0, 0.0), Point2::new(0.0, 0.0));
    let true_gap = |q: Point2| pt_seg(q, e0, e1) - reach;
    let ko = avoid.keepout_region(0.0, 0.0, pad).expect("the keep-out builds");
    // The flat side over the edge, and the middle of the end cap's facet
    // that faces +x: the polygon is exact there, 0.08 mm out on the side.
    let side = edges(&ko).filter(|(c, d)| c.y > 1.0 && (c.y - d.y).abs() < 1e-9).map(|(c, _)| c.y).next();
    let side = side.expect("a flat side over the edge");
    assert!(side - reach > 0.07, "the flat side is {} mm out", side - reach);
    let mid = edges(&ko)
        .filter(|(c, d)| c.x > 1.0 && d.x > 1.0)
        .map(|(c, d)| ((c.y + d.y) * 0.5).atan2((c.x + d.x) * 0.5))
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .expect("a facet facing +x");
    // The piece: a run 0.1 µm inside the flat side (true gap 0.0797),
    // then round, far out, to a bump that faces the facet's middle with
    // its apex 0.065 mm (true) from the item and its chords 0.045 mm
    // further, then away. Main posts chords: its least true gap is the run.
    let mut poly: Vec<Point2> = (0..=20).map(|k| Point2::new(-25.0 + k as f64, side - 1e-4)).collect();
    poly.extend([Point2::new(0.0, reach + 40.0), Point2::new(reach + 40.0, reach + 40.0)]);
    let (rho, apex) = (20.0_f64, 0.065);
    let half = (1.0 - 0.045 / rho).acos();
    let c = Point2::new((reach + apex + rho) * mid.cos(), (reach + apex + rho) * mid.sin());
    poly.extend([-5.0, -3.0, -1.0, 1.0, 3.0, 5.0].map(|k: f64| {
        let a = mid + std::f64::consts::PI - k * half;
        Point2::new(c.x + rho * a.cos(), c.y + rho * a.sin())
    }));
    poly.extend([Point2::new(reach + 40.0, -reach - 40.0), Point2::new(0.0, -reach - 40.0)]);
    let main = poly.windows(2).map(|w| seg_seg(w[0], w[1], e0, e1) - reach).fold(f64::INFINITY, f64::min);
    assert!((main - (side - reach - 1e-4)).abs() < 1e-6, "main's least true gap is the run's, got {main}");
    let mut items = ItemKeepouts::default();
    items.at(0.0, pad);
    for air_left in [Some(true), Some(false), None] {
        let legal = Legal { region: &ko, inside: false, air_left };
        let walk = safe_walk(&poly, &params(), &legal, &ko, (&avoid, &mut items));
        for g in true_arc_gaps(poly[0], &walk, true_gap) {
            assert!(g >= main - 1e-9, "{air_left:?}: a kept arc {g} mm (true) from the item, main's least {main}");
        }
    }
}
