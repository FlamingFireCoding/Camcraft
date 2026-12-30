//! #9658: a 3D Finish with a ball on a slope, with its retract height under the top of the stock.
//! Beside the ball the part stands over the tip of the ball and under its side. The cut cleared the
//! stock there, so the rapids at the retract height are clear and the program posts.
//!
//! Provenance: our own fixture, from the review of #9739; no vendor material.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rest, rapids, rapids_capsule), app::operation.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};

/// The section `poly` in XZ, counter-clockwise and convex, from Y0 to Y20.
fn extrude(poly: &[(f64, f64)]) -> Vec<Triangle> {
    let p = |(x, z): (f64, f64), y: f64| Point3::new(x, y, z);
    let mut out = Vec::new();
    for w in poly[1..].windows(2) {
        out.push(Triangle::new(p(poly[0], 0.0), p(w[0], 0.0), p(w[1], 0.0)));
        out.push(Triangle::new(p(poly[0], 20.0), p(w[1], 20.0), p(w[0], 20.0)));
    }
    for (k, &a) in poly.iter().enumerate() {
        let b = poly[(k + 1) % poly.len()];
        out.push(Triangle::new(p(a, 0.0), p(a, 20.0), p(b, 20.0)));
        out.push(Triangle::new(p(a, 0.0), p(b, 20.0), p(b, 0.0)));
    }
    out
}

fn parallel(direction_angle: f64, retract: f64) -> OpParams {
    OpParams::Finish3D {
        pattern: FinishPattern::Parallel,
        direction_angle,
        pass_start: Default::default(),
        stepover: Some(1.0),
        tolerance: 0.01,
        chord_tolerance: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(20.0),
        retract_z: Some(Height::fixed(retract)),
        top_z: Height::fixed(8.2),
        bottom_z: Height::fixed(1.0),
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: GapLink::Jump,
        waterlines: true,
        stepdown: None,
        holder_tilt: None,
        picks: Default::default(),
        boundary_pass: false,
        boundary_feed: None,
    }
}

#[test]
fn a_ball_finish_on_a_slope_with_a_retract_under_the_stock_top_posts() {
    let ramp = [(0.0, 0.0), (20.0, 0.0), (20.0, 8.0), (0.0, 4.0)];
    let roof = [(0.0, 0.0), (20.0, 0.0), (20.0, 4.0), (10.0, 8.0), (0.0, 4.0)];
    for (name, section, deg) in [("ramp", &ramp[..], 0.0), ("ramp", &ramp[..], 90.0), ("roof", &roof[..], 90.0)] {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(extrude(section))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: 12.0 }, Location::default()).expect("stock"));
        let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("a ball of 6 mm").1;
        h.execute(&world, AddTool::new(&world, "BN-0600", ball).expect("tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, CreateOperation::new(&world, "F", "BN-0600", SrcRef::Entity("part".into()), parallel(deg, 11.7)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "F").expect("generate"));
        let e = model::find_by_name(&world, "F").expect("op");
        let path = model::toolpath_of(&world, &e).expect("a path");
        let holds: Vec<_> = path.warnings.iter().filter(|w| w.blocks_post()).collect();
        assert!(holds.is_empty(), "{name} at {deg} degrees: {holds:?}");
        posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{name} at {deg} degrees: {e}"));
    }
}
