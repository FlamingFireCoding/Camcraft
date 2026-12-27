//! #8911: a setup probe in a file that was saved before the walk started on the
//! block of a setup with no operation.
//! Provenance: our own blocks, our own numbers.

use super::*;
use crate::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupProbeWorkOffset, SetSetupStockSource, SetSetupWorkOffset, SetStock,
};
use crate::drilling::{CycleChoice, Hole};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::model;
use crate::operation::{Height, HeightReference, OpParams, OpStatus, SrcRef, status_of};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;

fn block(world: &World, h: &mut History, setup: &str, dz: f64) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 60.0, dy: 60.0, dz }, Default::default()).expect("a block"));
}

fn drill() -> OpParams {
    let above = |dz| Height::of(HeightReference::TopOfStock, dz);
    let hole = Hole { xy: Point2::new(-15.0, 0.0), radius: 2.0, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None, break_through_from: Default::default(), clearance_z: above(10.0), retract_z: Some(above(4.0)),
        top_z: above(0.0), bottom_z: None, cycle: CycleChoice::Peck, peck: 2.0, dwell: 0.0, feed: 180.0, plunge_feed: 180.0,
        holes: vec![hole], cross: Vec::new(), picks: Default::default(), deep_peck: None,
    }
}

/// Setup1 (a Drill), Setup2 (turned, no operation), Setup3 (a Drill) and Setup4
/// (the probe). Each has its own block of 20, and the last three are one hold.
fn job() -> (World, History) {
    let (world, mut h) = (crate::world::new_world(), History::default());
    for name in ["PRB-0400", "DR-0400"] {
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    block(&world, &mut h, "Setup1", 20.0);
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 5.0))));
    for (from, name) in [("Setup1", "Setup2"), ("Setup2", "Setup3"), ("Setup3", "Setup4")] {
        h.execute(&world, CreateSetup::new(&world, None, Some(from)).expect("the next setup"));
        if name == "Setup2" {
            h.execute(&world, AlignPartToSetup::angles(&world, name, [0.0, 0.0, 90.0]).expect("turn"));
        }
        if crate::setup_stock::effective(&world, name) != Some(StockSource::Own) {
            h.execute(&world, SetSetupStockSource::new(&world, name, StockSource::Own).expect("its own stock"));
        }
        block(&world, &mut h, name, 20.0);
    }
    for (setup, name) in [("Setup1", "Drill1"), ("Setup3", "Drill3")] {
        h.execute(&world, ActivateSetup::new(&world, Some(setup)).expect("activate"));
        h.execute(&world, CreateOperation::new(&world, name, "DR-0400", SrcRef::Stock, drill()).expect("drill"));
    }
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup4", Some(1)).expect("G55"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup4"), true).expect("the probe"));
    for name in ["Drill1", "Drill3", "ProbeWCS1"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generates"));
    }
    (world, h)
}

/// The path touches at 20 and 15 is real: the block of Setup2 is lower, and the
/// version before #8911 did not read it. Its file must not post that height.
#[test]
fn a_height_from_before_the_empty_setup_was_read_is_stale_and_does_not_post() {
    let (world, mut h) = job();
    block(&world, &mut h, "Setup2", 15.0);
    let e = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let mut op = model::operation_of(&world, &e).expect("op");
    BEFORE_8911.set(true);
    op.stamp = crate::operation::current_stamp(&world, &op.tool, &op.src, &op.params, "ProbeWCS1", op.setup.as_deref());
    e.entity_view(&world).set(op);
    let before = status_of(&world, &e);
    BEFORE_8911.set(false);
    assert_eq!(before, OpStatus::Ok, "the version before #8911 takes its own height as current");

    let path = std::env::temp_dir().join(format!("camcraft-8911-{}.camproj", std::process::id()));
    crate::project::save(&world, &path).expect("save");
    let back = crate::world::new_world();
    let loaded = crate::project::load(&back, &path);
    let _ = std::fs::remove_file(&path);
    loaded.expect("load");
    let e = model::find_by_name(&back, "ProbeWCS1").expect("the probe loads");
    let old = model::toolpath_of(&back, &e).expect("the old path is in the file");
    let touch = old.path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((touch - 20.0).abs() < 1e-6, "the old height: {touch}");
    assert_eq!(status_of(&back, &e), OpStatus::Stale);
    let why = crate::posting::post_setup_unwritten(&back).map(|_| ()).expect_err("the old height is not posted");
    assert!(why.contains("ProbeWCS1: inputs moved since generation"), "{why}");
}

/// #8908: the uncut top of a block over a point, for a tilted face.
#[test]
fn the_uncut_top_is_the_one_of_the_face_over_the_point() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    // A roof: the ridge is at x = 0, 10 high, and it falls to 0 at x = -10 and 10.
    let roof = [[p(-10.0, 0.0, 0.0), p(0.0, 0.0, 10.0), p(0.0, 10.0, 10.0)], [p(-10.0, 0.0, 0.0), p(0.0, 10.0, 10.0), p(-10.0, 10.0, 0.0)], [p(10.0, 0.0, 0.0), p(0.0, 10.0, 10.0), p(0.0, 0.0, 10.0)], [p(10.0, 0.0, 0.0), p(10.0, 10.0, 0.0), p(0.0, 10.0, 10.0)]];
    for (x, z) in [(-5.0, Some(5.0)), (0.0, Some(10.0)), (2.5, Some(7.5)), (10.5, None)] {
        let got = uncut_over(&roof, x, 5.0);
        assert!(match (got, z) { (Some(a), Some(b)) => (a - b).abs() < 1e-9, (None, None) => true, _ => false }, "x {x}: {got:?}, not {z:?}");
    }
    assert_eq!(top_of(&roof), Some(10.0));
}

/// #8908: only the probe of a setup states the start of its path as its clearance.
/// A probe that the user made states the clearance of its operation, as it did.
#[test]
fn only_the_probe_of_a_setup_states_the_start_of_its_path() {
    use crate::commands::setup_probe::posted_heights;
    let (world, mut h) = job();
    let probe = model::find_by_name(&world, "ProbeWCS1").expect("the probe");
    let op = model::operation_of(&world, &probe).expect("its operation");
    h.execute(&world, CreateOperation::new(&world, "Probe2", &op.tool, SrcRef::Stock, op.params.clone()).expect("a probe of the user"));
    let own = model::find_by_name(&world, "Probe2").expect("the second probe");
    let own_op = model::operation_of(&world, &own).expect("its operation");
    let mut path = model::toolpath_of(&world, &probe).expect("a path").path.clone();
    path.moves[0].from.z = 999.0;
    let asked = crate::operation::resolve_params(&world, own_op.setup.as_deref(), Some(&own_op.src), &own_op.params).expect("heights").clearance;
    assert_eq!(posted_heights(&world, &probe, &op, &path).expect("heights").clearance, 999.0);
    assert_eq!(posted_heights(&world, &own, &own_op, &path).expect("heights").clearance, asked);
    assert!(asked < 999.0);
    // A start under the clearance of the operation states that clearance.
    path.moves[0].from.z = -5.0;
    let stated = crate::operation::resolve_params(&world, op.setup.as_deref(), Some(&op.src), &op.params).expect("heights").clearance;
    assert_eq!(posted_heights(&world, &probe, &op, &path).expect("heights").clearance, stated);
}

/// #8908: a block round a model is in no simulation. It counts for the clearance
/// when the path is made.
#[test]
fn the_block_round_a_model_counts_over_the_stock_of_the_simulation() {
    let (world, _h) = job();
    let mut stands = standing_stock(&world, "ProbeWCS1", Some("Setup4")).expect("stands");
    let grid = stands.grid.clone().expect("the stock of the simulation");
    let all = stands.highest(&world, Some("Setup4"), Some((&grid, None))).expect("reads").expect("stock");
    stands.round_top = Some(all + 100.0);
    assert_eq!(stands.highest(&world, Some("Setup4"), Some((&grid, None))), Ok(Some(all + 100.0)));
    stands.round_top = Some(all - 1.0);
    assert_eq!(stands.highest(&world, Some("Setup4"), Some((&grid, None))), Ok(Some(all)));
    assert_eq!(stands.highest(&world, Some("Setup4"), None), Ok(Some(all - 1.0)), "with no grid, the block alone");
}

/// #8908: a setup that the stock is carried into has no block of its own on the
/// machine, so no ridge of such a block is read.
#[test]
fn a_setup_with_carried_stock_gives_no_block() {
    let (world, mut h) = job();
    let blocks = |world: &World| standing_stock(world, "ProbeWCS1", Some("Setup4")).map(|s| s.blocks);
    assert_eq!(blocks(&world), Ok(vec![Some("Setup3".to_owned()), Some("Setup4".to_owned())]));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("carried"));
    assert_eq!(blocks(&world), Ok(vec![Some("Setup2".to_owned()), Some("Setup4".to_owned())]));
}

/// #8908: an edge at the top stands where one cell along it stands, not only where
/// its two ends do. The roof has its ridge at x = 0 from y = 0 to y = 40. A cut
/// took both ends of the ridge down to 2, and the middle is whole.
#[test]
fn a_ridge_stands_where_a_cell_between_its_ends_stands() {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let roof = [[p(-10.0, 0.0, 0.0), p(0.0, 0.0, 10.0), p(0.0, 40.0, 10.0)], [p(-10.0, 0.0, 0.0), p(0.0, 40.0, 10.0), p(-10.0, 40.0, 0.0)], [p(10.0, 0.0, 0.0), p(0.0, 40.0, 10.0), p(0.0, 0.0, 10.0)], [p(10.0, 0.0, 0.0), p(10.0, 40.0, 0.0), p(0.0, 40.0, 10.0)]];
    let whole = Dexel::block(-10.0, 0.0, 10.0, 40.0, 10.0, 1.0).expect("a grid");
    assert_eq!(standing_ridge(&roof, &Columns::of_grid(&whole)), Some(10.0), "nothing is cut");
    let mut ends = whole.clone();
    for y in [0.0, 40.0] {
        ends.cut_chord(p(0.0, y, 2.0), p(0.0, y, 2.0), 4.0);
    }
    assert_eq!(standing_ridge(&roof, &Columns::of_grid(&ends)), Some(10.0), "the ends are cut, the middle stands");
    let mut all = ends.clone();
    all.cut_chord(p(0.0, 0.0, 2.0), p(0.0, 40.0, 2.0), 4.0);
    assert_eq!(standing_ridge(&roof, &Columns::of_grid(&all)), None, "all of the ridge is cut");
}

/// #8908: the ridge of each block of the grid is read, not only the one of the
/// first. Setup3 has a block of 20 and Setup4 one of 30. A grid reads 29.999 over
/// all of it, which is the block of Setup4 uncut: the stock stands to 30.
#[test]
fn the_ridge_of_each_block_of_the_grid_is_read() {
    let (world, mut h) = job();
    block(&world, &mut h, "Setup4", 30.0);
    let stands = standing_stock(&world, "ProbeWCS1", Some("Setup4")).expect("stands");
    assert_eq!(stands.blocks, vec![Some("Setup3".to_owned()), Some("Setup4".to_owned())]);
    let grid = Dexel::block(-31.0, -31.0, 31.0, 31.0, 29.999, 1.0).expect("a grid");
    assert_eq!(stands.highest(&world, Some("Setup4"), Some((&grid, None))), Ok(Some(30.0)));
}
