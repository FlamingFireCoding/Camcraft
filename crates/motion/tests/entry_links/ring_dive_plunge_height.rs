//! #8946: the dive of a 2D Contour after a ring-to-ring traverse keeps its plunge height over material that stands over the
//! retract plane. The traverse was raised over that material (#8810), but the plane of the rapid down was still the retract
//! plane, so the rapid ended on the material and the plunge height was lost. With no material over the retract plane the rapid
//! ends where it ended before.
//!
//! Provenance: our own inputs; the feed plane over the work before a descent is general machining practice (the R plane of the
//! public RS-274 / ISO 6983 canned cycles).
//!
//! Gate map: covers camcraft_motion::machining2d (contour_ring_link).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

/// The Top of the cut; the retract plane; the material that stands over both; the plunge height.
const TOP: f64 = 0.0;
const RETRACT: f64 = 2.0;
const CARRIED: f64 = 10.0;
const PLUNGE: f64 = 0.5;

/// Who states the material that stands over the Top: nobody, the application (an upright frame), or the stock cap of a tilted
/// frame (#9114).
#[derive(Clone, Copy, Debug)]
enum Over {
    None,
    Carried,
    Cap,
}

fn squares() -> Region {
    let sq = |x: f64| Loop::new([(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)].map(|(a, b)| Point2::new(x + a, b)).to_vec()).expect("loop");
    Region::new(vec![sq(0.0), sq(50.0)]).expect("region")
}

fn path(over: Over, pass: Link, clearance: f64) -> Toolpath {
    let approach = Approach {
        stock_top: matches!(over, Over::Carried | Over::Cap).then_some(CARRIED),
        material_top: matches!(over, Over::Carried).then_some(CARRIED),
        rapid_at_stock_cap: matches!(over, Over::Cap),
        plunge_height: PLUNGE,
        center_cutting: true,
        ..Approach::DEFAULT
    };
    let p = ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: clearance,
        retract_z: RETRACT,
        top_z: TOP,
        bottom_z: -6.0,
        stepdown: 3.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 1.5 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links { level: pass, pass, transition: None, approach, ..Links::PLANAR },
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    };
    contour(&squares(), &p).expect("contour")
}

/// The Z where each rapid straight down ends: the tool starts each plunge there, or goes on down by feed.
fn stops(t: &Toolpath) -> Vec<f64> {
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Rapid && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
        .map(|m| m.to.z)
        .collect()
}

/// The Z where each plunge starts.
fn plunges_from(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.from.z).collect()
}

/// No rapid down ends, and no plunge starts, on the material or less than `height` over it; one plunge starts `height` over it.
fn assert_keeps(t: &Toolpath, height: f64, what: &str) {
    let (low, from) = (stops(t), plunges_from(t));
    let short = |z: &&f64| **z > CARRIED - 1e-9 && **z < CARRIED + height - 1e-9;
    assert!(!low.iter().any(|z| short(&z)), "{what}: a rapid ends at {low:?}");
    assert!(!from.iter().any(|z| short(&z)), "{what}: a plunge starts at {from:?}");
    assert!(from.iter().any(|z| (z - (CARRIED + height)).abs() < 1e-9), "{what}: no plunge starts over the material: {from:?}");
}

#[test]
fn a_dive_after_a_traverse_keeps_its_plunge_height_over_material_over_the_retract_plane() {
    for over in [Over::Carried, Over::Cap] {
        for pass in [Link::Retract, Link::KeepDown, Link::Clearance] {
            assert_keeps(&path(over, pass, 25.0), PLUNGE, &format!("{over:?}/{pass:?}"));
        }
    }
}

#[test]
fn a_clearance_plane_inside_the_plunge_height_caps_the_stop_there() {
    for over in [Over::Carried, Over::Cap] {
        assert_keeps(&path(over, Link::Retract, CARRIED + 0.2), 0.2, &format!("{over:?}"));
    }
}

#[test]
fn with_no_material_over_the_retract_plane_the_stop_does_not_move() {
    for pass in [Link::Retract, Link::KeepDown, Link::Clearance] {
        let low = stops(&path(Over::None, pass, 25.0));
        assert!(!low.is_empty() && low.iter().all(|z| (*z - (TOP + PLUNGE)).abs() < 1e-9), "{pass:?}: {low:?}");
    }
}
