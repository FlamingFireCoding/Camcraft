//! #8946: the ladder dive of a rings Bore and of a Trace keeps its plunge height over stock that stands over the retract plane.
//! A Bore reads the stock over the mouth of a hole, and a Trace cuts its levels from the top of the stock. Neither of them states a
//! carried top as the 2D Pocket family does.
//!
//! Provenance: our own inputs; the feed plane over the work before a descent is general machining practice.
//!
//! Gate map: covers camcraft_motion::machining2d (descent_dive, bore, slots).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{BoreHole, BoreParams, PassStart, TraceParams, bore_carried, trace};

/// The top of the hole; the retract plane; the stock that stands over both.
const TOP: f64 = 0.0;
const RETRACT: f64 = 2.0;
const STOCK: f64 = 10.0;

/// Where each plunge starts.
fn plunges_from(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.from.z).collect()
}

fn links(plunge: f64) -> Links {
    Links { approach: Approach { plunge_height: plunge, center_cutting: true, ..Approach::DEFAULT }, ..Links::PLANAR }
}

#[test]
fn a_rings_bore_under_stock_over_the_retract_plane_keeps_its_plunge_height() {
    let hole = BoreHole { xy: Point2::new(0.0, 0.0), radius: 8.0, top_z: TOP, floor_z: -6.0, through: false, stepped: false };
    let p = BoreParams {
        holes: vec![hole],
        tool_diameter: 6.0,
        corner_radius: 0.0,
        stock_to_leave: 0.0,
        stepdown: 3.0,
        through_allowance: 0.0,
        clearance_z: 25.0,
        retract_z: Some(RETRACT),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        tolerance: 0.01,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        strategy: Default::default(),
        links: links(0.5),
    };
    let t = bore_carried(&p, PassStart::Auto, &[Some(STOCK)]).expect("bore");
    let from = plunges_from(&t);
    assert_eq!(from.first(), Some(&(STOCK + 0.5)), "{from:?}");
}

#[test]
fn a_trace_under_stock_over_the_retract_plane_keeps_its_plunge_height() {
    let square = Loop::new([(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("loop");
    let region = Region::new(vec![square]).expect("region");
    let p = TraceParams {
        clearance_z: 25.0,
        retract_z: Some(RETRACT),
        top_z: TOP,
        bottom_z: -2.0,
        stepdown: 3.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        stock_top: Some(STOCK),
    };
    let t = trace(&region, &p).expect("trace");
    // The levels are Z 7, 4, 1, 0 and -2: the dive onto each level after the first starts over the level before it.
    let from = plunges_from(&t);
    let ph = Approach::DEFAULT.plunge_height;
    assert!(from.iter().any(|z| (z - (7.0 + ph)).abs() < 1e-9), "{from:?}");
}
