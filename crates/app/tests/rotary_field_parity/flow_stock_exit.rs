//! #6323 follow-up: the operation layer states the setup's stock to the
//! Rotary Flow kernel, so the exit feeds out only to the stock's
//! enclosing radius about the op's rotary line plus one tool diameter,
//! then rapids to clearance. A cylinder stock coaxial with the line
//! reads its own radius; a box (here also off the line) reads the
//! smallest coaxial cylinder that holds it, its farthest corner; no
//! stock keeps the feed all the way to clearance. Every rapid starts
//! clear of the stock and verify convicts none.
//!
//! Provenance: our own fixture (the rotary suite's laid bar,
//! `common::rotary_bar`) over our own machine file and commands;
//! nothing of vendor binaries.
//!
//! Gate map (M4.4): covers app::operation (the RotaryFlow arm's stock),
//! camcraft-motion (rotary_flow_over, rotary_flow_emit), app::verify.

use flecs_ecs::prelude::World;

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLinkStyle;
use camcraft_app::operation::{self, OpParams, OpStatus};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;

use crate::common::rotary_bar::{band_picks, laid_at, params, Kind, HALF_L, R};

/// The clearance cylinder's radius (`params(Kind::Flow)`).
const CLEAR: f64 = 25.0;
/// The proud cylinder stock's radius over the r5/r6 bar.
const CYL_R: f64 = 12.0;
/// The box stock's half section, and its offset off the line (world +Y).
const BOX_HALF: f64 = 12.0;
const BOX_DY: f64 = 1.0;

/// The laid bar on the microARC's stated A (world X), under `stock`
/// placed along +X from x = -HALF_L, the flow op over the neck band
/// with `style`, generated.
fn world_with(stock: Option<(StockShape, f64)>, style: RotaryLinkStyle) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX + microARC 4").expect("machine"));
    if let Some((shape, dy)) = stock {
        // The stock's own +Z laid onto world +X.
        let loc = Location { pos: Point3::new(-HALF_L, dy, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
        h.execute(&world, SetStock::new(&world, shape, loc).expect("stock"));
    }
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    let mut p = params(Kind::Flow);
    if let OpParams::RotaryFlow { link_style, .. } = &mut p {
        *link_style = style;
    }
    let op = CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world), p);
    h.execute(&world, op.expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    world
}

/// The ball centre's radius about the laid bar's axis (world X).
fn centre_r(m: &Move) -> f64 {
    let a = m.axis.unwrap_or([0.0, 0.0, 0.0]);
    (m.to.y + a[1] * R).hypot(m.to.z + a[2] * R)
}

/// Generates and checks the exit: with `stock_r` stated, the program
/// ends on a feed out to `stock_r + 2R` and one rapid to clearance;
/// with none, it ends on the feed to clearance. No rapid starts inside
/// the material, and verify convicts no rapid.
fn check(stock: Option<(StockShape, f64)>, stock_r: Option<f64>, style: RotaryLinkStyle) {
    let world = world_with(stock, style);
    let e = model::find_by_name(&world, "OP").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok, "{style:?}: the band generates");
    let cached = model::toolpath_of(&world, &e).expect("a cached path");
    let ms = &cached.path.moves;
    let n = ms.len();
    let (last, feed) = (&ms[n - 1], &ms[n - 2]);
    let tail: Vec<(MoveKind, f64)> = ms[n.saturating_sub(4)..].iter().map(|m| (m.kind, centre_r(m))).collect();
    assert!((centre_r(last) - CLEAR).abs() < 1e-6, "{style:?}: the program ends on clearance, tail {tail:?}");
    match stock_r {
        Some(s) => {
            assert_eq!(last.kind, MoveKind::Rapid, "{style:?}: once clear of the stock the exit rapids, tail {tail:?}");
            assert_eq!(feed.kind, MoveKind::Feed, "{style:?}: the exit leaves the stock at feed, tail {tail:?}");
            assert!(
                (centre_r(feed) - (s + 2.0 * R)).abs() < 1e-3,
                "{style:?}: the exit feed stops at stock {s:.3} + one tool diameter, tail {tail:?}"
            );
        }
        None => assert_eq!(last.kind, MoveKind::Feed, "{style:?}: no stock stated feeds to clearance, tail {tail:?}"),
    }
    let floor = stock_r.unwrap_or(CYL_R) + R;
    for (i, m) in ms.iter().enumerate().skip(1) {
        if m.kind == MoveKind::Rapid {
            let from = centre_r(&ms[i - 1]);
            assert!(from >= floor - 1e-6, "{style:?}: rapid {i} starts at ball-centre radius {from:.3}, inside {floor:.3}");
        }
    }
    let convicted: Vec<&Warning> = cached.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).collect();
    assert!(convicted.is_empty(), "{style:?}: verify convicts a rapid: {convicted:?}");
}

fn cylinder() -> Option<(StockShape, f64)> {
    Some((StockShape::Cylinder { diameter: 2.0 * CYL_R, height: 2.0 * HALF_L }, 0.0))
}

#[test]
fn a_cylinder_stock_exit_feeds_to_its_radius_plus_a_diameter_then_rapids() {
    check(cylinder(), Some(CYL_R), RotaryLinkStyle::Lift);
}

#[test]
fn a_cylinder_stock_spiral_exit_feeds_to_its_radius_plus_a_diameter_then_rapids() {
    check(cylinder(), Some(CYL_R), RotaryLinkStyle::Spiral);
}

#[test]
fn an_offset_box_stock_exit_feeds_past_its_farthest_corner_then_rapids() {
    let side = 2.0 * BOX_HALF;
    let shape = StockShape::Box { dx: side, dy: side, dz: 2.0 * HALF_L };
    check(Some((shape, BOX_DY)), Some((BOX_HALF + BOX_DY).hypot(BOX_HALF)), RotaryLinkStyle::Lift);
}

#[test]
fn with_no_stock_the_exit_still_feeds_to_clearance() {
    check(None, None, RotaryLinkStyle::Lift);
}
