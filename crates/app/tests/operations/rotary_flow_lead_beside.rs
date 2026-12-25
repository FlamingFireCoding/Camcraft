//! #8079 round 6 (mkinney's pre-read of round 4): Rotary Flow hands its
//! kernel the setup's workholding, as Rotary Guided does. The twisted bar
//! on world X with a round stub past each end, the band between two of
//! its corner helices, so each pass starts and ends 10 mm inside the
//! model: a tangent line there carries the BN-0600's holder (R 22) toward
//! the end. A fixed block above the axis past the low end stands clear of
//! the lead-off program's holder but in the way of the lead's. Before,
//! the lead was written and the post gate refused the whole op; now it is
//! not written, by name, no fixture problem is left and the op posts as
//! lead-off does. Without the block the leads are written. On the same
//! machine stating its spindle body (80 x 60 mm), a block out of the
//! holder's reach but in the way of the housing's holds them the same.
//!
//! Provenance: our own fixtures over our own commands and machine files.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetFixtureFixed, SetStock, TagFixture};
use camcraft_app::geometry::{Mesh, Point3, Triangle, quat_from_axis_angle};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::common::rotary_bar::{Kind, params};
use crate::common::twisted_bar::{self, HALF_L, corner_picks, hand_change};

/// The stubs' length past the bar's ends and their radius, mm.
const STUB: (f64, f64) = (10.0, 3.0);

/// The bar with a closed 24-sided stub past each end.
fn stubbed() -> Vec<Triangle> {
    let mut f = twisted_bar::bar(0, hand_change);
    let at = |x: f64, k: usize| {
        let (s, c) = (std::f64::consts::TAU * (k % 24) as f64 / 24.0).sin_cos();
        Point3::new(x, STUB.1 * c, STUB.1 * s)
    };
    for (a, b) in [(-HALF_L - STUB.0, -HALF_L), (HALF_L, HALF_L + STUB.0)] {
        for k in 0..24 {
            f.push(Triangle::new(at(a, k), at(a, k + 1), at(b, k + 1)));
            f.push(Triangle::new(at(a, k), at(b, k + 1), at(b, k)));
            f.push(Triangle::new(Point3::new(a, 0.0, 0.0), at(a, k + 1), at(a, k)));
            f.push(Triangle::new(Point3::new(b, 0.0, 0.0), at(b, k), at(b, k + 1)));
        }
    }
    f
}

fn cube(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: u8| Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
    let q = |a: u8, b: u8, cc: u8, d: u8| [Triangle::new(c(a), c(b), c(cc)), Triangle::new(c(a), c(cc), c(d))];
    [q(0, 2, 3, 1), q(4, 5, 7, 6), q(0, 1, 5, 4), q(2, 6, 7, 3), q(0, 4, 6, 2), q(1, 3, 7, 5)].concat()
}

/// The program's notes, the fixture problems the post gate reads, and
/// whether the setup posts; `block`: the high face of a fixed block past
/// the low end; `body`: the machine states its spindle body.
fn run(lead: RotaryLead, block: Option<f64>, body: bool) -> (Vec<String>, usize, Result<(), String>) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let text = posting::builtin_machine_text("Tormach 770MX + microARC 4").expect("the shipped machine");
    let stated = text.replacen("\"rigid_tapping\": true", "\"rigid_tapping\": true, \"body_diameter\": 3.1496, \"body_length\": 2.3622", 1);
    assert_ne!(stated, text, "the spindle body is stated");
    let m = camcraft_app::machine::parse_mch(if body { &stated } else { text }).expect("the machine parses");
    h.execute(&world, LoadMachine::new(&world, "microarc-beside.mch".into(), Some(m)).expect("machine"));
    let long = HALF_L + STUB.0;
    let loc = Location { pos: Point3::new(-long, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 12.4, height: 2.0 * long }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(stubbed())));
    let picks = [corner_picks(&world, 0, hand_change, 0), corner_picks(&world, 0, hand_change, 1)].concat();
    let mut p = params(Kind::Flow);
    if let OpParams::RotaryFlow { pass_lead, clearance_z, retract_z, .. } = &mut p {
        (*pass_lead, *clearance_z, *retract_z) = (lead, Height::fixed(130.0), Some(Height::fixed(15.0)));
    }
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", SrcRef::Selection(picks), p).expect("create"));
    twisted_bar::state_pivot(&world);
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    if let Some(face) = block {
        h.execute(&world, ImportModel::from_mesh("block", Mesh::from_facets(cube(Point3::new(-300.0, -200.0, 60.0), Point3::new(face, 200.0, 105.0)))));
        h.execute(&world, TagFixture::new(&world, "block", None).expect("tag the block"));
        h.execute(&world, SetFixtureFixed::new(&world, "block", true).expect("the block stands still"));
    }
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = model::find_by_name(&world, "OP").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let struck = posting::verification_report(&world).problems.iter().map(ToString::to_string).filter(|p| p.contains("fixture")).count();
    let out = std::env::temp_dir().join(format!("camcraft_flow_beside_8079_{}_{}_{body}.nc", std::process::id(), block.is_some()));
    let posted = posting::post_setup(&world, &out).map(|_| ()).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    (path.notes, struck, posted)
}

#[test]
fn a_flow_lead_that_would_bring_the_holder_into_a_block_lead_off_clears_is_not_written_and_the_op_posts() {
    let beside = |notes: &[String]| notes.iter().filter(|n| n.contains("is not written") && n.contains("farther than at its join with the pass - beside workholding")).count();
    let lead = RotaryLead::TangentLine { length: 6.0 };
    // The holder (R 22) and the housing (R 40) of a pass start at X -16.
    for (face, body) in [(-39.0, false), (-58.5, true)] {
        let (_, struck, posted) = run(RotaryLead::None, Some(face), body);
        assert_eq!(struck, 0, "X {face}: lead-off: the block is clear");
        posted.unwrap_or_else(|e| panic!("X {face}: lead-off posts: {e}"));
        let (notes, struck, posted) = run(lead, Some(face), body);
        assert!(beside(&notes) > 0, "X {face}: the leads toward the block are refused by name: {notes:#?}");
        assert_eq!(struck, 0, "X {face}: no lead brings the stack into the block");
        posted.unwrap_or_else(|e| panic!("X {face}: the op posts, as lead-off does: {e}"));
    }
    let (notes, _, posted) = run(lead, None, false);
    assert_eq!(beside(&notes), 0, "without the block nothing is held: {notes:#?}");
    assert!(notes.iter().any(|n| n.contains("tangent line leads of 6.000 mm") && !n.contains("- 0 lead-ins")), "{notes:#?}");
    posted.unwrap_or_else(|e| panic!("the op posts without the block: {e}"));
}
