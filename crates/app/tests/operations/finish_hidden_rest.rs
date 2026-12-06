//! #5617: 3D Finish envelope hidden-rest check against the setup stock solid.
//! A finished surface hidden under an overhang with no stock standing over it
//! is not residual stock of a top-down finish pass, while actual residual stock
//! standing in the recess still raises a blocking `Warning::Envelope`.
//!
//! Provenance: our own I-section bar fixtures derived from #5617; no vendor
//! material.
//!
//! Gate map: covers sim::stock_sim (scan, scan_hidden), sim::verify (finish,
//! types), app::operation (generate).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, History, ImportModel, SetStock};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "T3 BALL D12";

fn mesh_from_boxes(boxes: &[(Point3, Point3)]) -> Mesh {
    let mut tris: Vec<Triangle> = Vec::new();
    for &(lo, hi) in boxes {
        tris.extend(cube(lo, hi).facets.iter().copied());
    }
    Mesh::from_facets(tris)
}

/// I-section bar from #5617: base Z 0..5, web X -10..10 Z 5..30, top flange Z 30..40.
fn ibar_part() -> Mesh {
    mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
    ])
}

/// I-section bar plus a 0.3 mm slab on the top flange (no stock under overhangs).
fn ibar_top_slab_stock() -> Mesh {
    mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-40.0, -20.0, 39.9), Point3::new(40.0, 20.0, 40.3)),
    ])
}

/// I-section bar plus 0.3 mm on top AND 0.5 mm residual stock on the base under overhangs.
fn ibar_base_residual_stock() -> Mesh {
    mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-40.0, -20.0, 4.9), Point3::new(40.0, 20.0, 5.5)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-40.0, -20.0, 39.9), Point3::new(40.0, 20.0, 40.3)),
    ])
}

/// Full rectangular block enclosing the I-section bar up to Z 40.3.
fn ibar_block_stock() -> Mesh {
    cube(Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 40.3))
}

fn setup_world(stock_mesh: Mesh) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", ibar_part()));
    h.execute(&world, ImportModel::from_mesh("STK", stock_mesh));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::FromModel { source: "STK".into() },
            Location::default(),
        )
        .expect("stock from model"),
    );
    let base = catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-1200-2FL")
        .or_else(|| catalog().into_iter().next())
        .map(|(_, t)| t)
        .expect("catalog tool");
    let ball = Tool {
        kind: ToolKind::BallNose,
        diameter: 11.96,
        flutes: Some(2),
        flute_len: 9.0,
        shank_d: 12.0,
        shank_len: 36.0,
        holder_d: 44.0,
        holder_len: 35.0,
        corner_r: 0.0,
        nose_radius: 0.0,
        tip_angle: 0.0,
        ..base
    };
    h.execute(&world, AddTool::new(&world, TOOL, ball).expect("ball tool"));
    (world, h)
}

fn finish_top_op() -> Operation {
    let params = OpParams::Finish3D {
        pattern: FinishPattern::Parallel,
        direction_angle: 90.0,
        stepover: Some(1.2),
        tolerance: 0.01,
        chord_tolerance: None,
        clearance_z: Height::fixed(65.0),
        retract_z: Some(Height::fixed(45.0)),
        top_z: Height::fixed(41.3),
        bottom_z: Height::fixed(37.0),
        feed: 2800.0,
        plunge_feed: 600.0,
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
        pass_start: Default::default(),
        picks: Default::default(),
    };
    Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("PART".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
    }
}

fn run_finish(stock_mesh: Mesh) -> Vec<Warning> {
    let (world, _h) = setup_world(stock_mesh);
    let op = finish_top_op();
    let (_path, warns) = operation::generate(&world, &op, "Top finish").expect("generate 3D Finish");
    warns
}

#[test]
fn finish3d_overhang_without_stock_under_flange_does_not_block_post() {
    let warns = run_finish(ibar_top_slab_stock());
    let blocking: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(
        blocking.is_empty(),
        "no stock stands under the top flange overhang; expected no blocking warnings, got: {blocking:?}"
    );
}

#[test]
fn finish3d_overhang_with_block_stock_under_flange_still_blocks_post() {
    let warns = run_finish(ibar_block_stock());
    let env = warns
        .iter()
        .find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 10.0));
    assert!(
        env.is_some(),
        "uncut block stock under the overhang must still trigger a blocking Envelope warning, got: {warns:?}"
    );
    assert!(env.unwrap().blocks_post());
}

#[test]
fn finish3d_overhang_with_thin_residual_stock_on_base_still_blocks_post() {
    let warns = run_finish(ibar_base_residual_stock());
    let env = warns
        .iter()
        .find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 0.3));
    assert!(
        env.is_some(),
        "0.5 mm residual stock on the base under the overhang must still trigger a blocking Envelope warning, got: {warns:?}"
    );
    assert!(env.unwrap().blocks_post());
}
