//! Pin of the margin for a wide tool (#8738): beside a holder of R64 the
//! keep-out polygon (63 sides a circle) reaches up to 0.08 mm past the
//! true one over its flat sides, and almost not at all in the middle of a
//! facet. A fixed margin of 0.05 mm let an arc over a facet's middle stay
//! nearer to the item than the piece's nearest chord over a flat side.
//! The gaps here are true ones: to the item less the holder's reach,
//! sampled, independent of the keep-out polygon.
//! Provenance: our own test geometry; no vendor material.

use super::super::contour_avoid_clip::safe_walk;
use super::super::fillet::Legal;
use super::super::{ContourParams, Lead, Side};
use super::*;
use crate::tools::ToolGeom;
use camcraft_sim::verify::{AvoidItem, Cutter};

/// The arc fit's tolerance: the bump's chords sag [`SAG`] under it.
const TOL: f64 = 0.05;
/// The bump's chords sag this far under its arc, 0.1 µm short of [`TOL`]:
/// a chord whose gap is under the margin plus the tolerance goes to
/// chords unfitted, so only a sag this near the tolerance (on a bump this
/// small, so the flat facet does not eat it) lets a margin just short of
/// the bound fit the bump's arc at all.
const SAG: f64 = 0.0499;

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
    // The holder carries the reach: R64 with no standoff.
    wide_case(64.0, 0.0);
}

#[test]
fn with_a_wide_standoff_a_kept_arc_is_no_nearer_to_the_item_than_the_nearest_chord() {
    // The standoff carries most of the same reach: holder R24 plus a
    // clearance of 40, so the bound must count the clearance too.
    wide_case(24.0, 40.0);
}

/// An item, a flat triangle at Z 55 under the top side (-30, 0)..(0, 0);
/// the tool's holder (R `holder`, Z 45..65 over the tip) reaches it beside
/// `clearance`, and the flute and shank stay inside its keep-out. The
/// true keep-out at Z 0 is the triangle grown by `holder + clearance +
/// pad`, 64.02 in both cases. The corner at the origin turns 1e-4 rad
/// short of 21 of the polygon's 63 steps, so its cap's facets are as long
/// as the circle's and exact in their middles.
fn wide_case(holder: f64, clearance: f64) {
    let pad = 0.02;
    let reach = holder + clearance + pad;
    let tilt = std::f64::consts::FRAC_PI_3 + 1e-4;
    let corners = [Point2::new(0.0, 0.0), Point2::new(-30.0, 0.0), Point2::new(-30.0 * tilt.cos(), -30.0 * tilt.sin())];
    let p3 = |q: Point2| crate::geometry::Point3::new(q.x, q.y, 55.0);
    let avoid = AvoidSpec {
        items: vec![AvoidItem {
            label: "T".into(),
            tris: vec![crate::geometry::Triangle::new(p3(corners[0]), p3(corners[1]), p3(corners[2]))],
            edges: vec![],
        }],
        cutter: Cutter::flat(&ToolGeom {
            radius: 3.0,
            nose_radius: 0.0,
            flute_len: 15.0,
            shank_radius: 3.0,
            shank_len: 30.0,
            holder_radius: holder,
            holder_len: 20.0,
        }),
        clearance,
    };
    let sides = [(corners[0], corners[1]), (corners[1], corners[2]), (corners[2], corners[0])];
    let true_gap = |q: Point2| sides.iter().map(|&(a, b)| pt_seg(q, a, b)).fold(f64::INFINITY, f64::min) - reach;
    let ko = avoid.keepout_region(0.0, 0.0, pad).expect("the keep-out builds");
    // The flat side over the top side, and the middle of the corner cap's
    // facet nearest +x: the polygon is exact there, 0.08 mm out on the
    // side.
    let side = edges(&ko).filter(|(c, d)| c.y > 1.0 && (c.y - d.y).abs() < 1e-9).map(|(c, _)| c.y).next();
    let side = side.expect("a flat side over the edge");
    assert!(side - reach > 0.07, "the flat side is {} mm out", side - reach);
    let mid = edges(&ko)
        .filter(|(c, d)| c.x > 1.0 && d.x > 1.0)
        .map(|(c, d)| ((c.y + d.y) * 0.5).atan2((c.x + d.x) * 0.5))
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .expect("a facet facing +x");
    // The piece: a run 0.1 µm inside the flat side (true gap 0.0796),
    // then round, far out, to a bump (R0.5) that faces the facet's middle
    // with its apex 0.079 mm (true) from the item, under the run by
    // 0.6 µm, and its chords SAG further, then away. Main posts chords:
    // its least true gap is the run. A margin under the bound (0.0801)
    // by about 1.6 µm or more fits and keeps the bump's arc.
    let mut poly: Vec<Point2> = (0..=20).map(|k| Point2::new(-25.0 + k as f64, side - 1e-4)).collect();
    poly.extend([Point2::new(0.0, reach + 40.0), Point2::new(reach + 40.0, reach + 40.0)]);
    let (rho, apex) = (0.5_f64, 0.079);
    let half = (1.0 - SAG / rho).acos();
    let c = Point2::new((reach + apex + rho) * mid.cos(), (reach + apex + rho) * mid.sin());
    poly.extend([-3.0, -1.0, 1.0, 3.0].map(|k: f64| {
        let a = mid + std::f64::consts::PI - k * half;
        Point2::new(c.x + rho * a.cos(), c.y + rho * a.sin())
    }));
    poly.extend([Point2::new(reach + 40.0, -reach - 40.0), Point2::new(0.0, -reach - 40.0)]);
    let main = poly
        .windows(2)
        .flat_map(|w| sides.map(|(a, b)| seg_seg(w[0], w[1], a, b) - reach))
        .fold(f64::INFINITY, f64::min);
    assert!((main - (side - reach - 1e-4)).abs() < 1e-6, "main's least true gap is the run's, got {main}");
    assert!(apex < main && main - apex < 1e-3, "the bump's apex {apex} sits just under main's least {main}");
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
