//! #8281 round 3: the drain's one before/after check names every
//! anchored origin a command carries with the stock, whatever path wrote
//! the stock (Fit stock, an XY-only face to size, a part alignment, a part
//! move of a cylinder stock, an undo). Each pin moves the origin and asks
//! the status line for its posted word.
//! Provenance: our own tests over our own page logic; no vendor material.

use camcraft_app::model;
use camcraft_app::stock::StockShape;

use crate::interact;
use crate::state::{CommandKind, State};
use crate::wcs_anchor_z::place_cell;

const SW: usize = 6;

fn origin(state: &State) -> [f64; 3] {
    let e = model::find_by_name(&state.world, "G54").expect("the placed WCS");
    let loc = model::transform_of(&state.world, &e).expect("its location");
    [loc.pos.x, loc.pos.y, loc.pos.z]
}

fn settle(state: &mut State) {
    state.drain_actions();
    state.sync_setup_ui();
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-6)
}

/// G54 on the SW top cell of the active stock.
fn anchor_sw_top(st: &mut State) -> [f64; 3] {
    st.wcs_ui.anchor_z = 2;
    let corner = interact::anchor_points(st)[SW].0;
    place_cell(st, SW, corner);
    settle(st);
    assert!(camcraft_app::wcs_stock_anchor::of_setup(&st.world, None).is_some(), "anchored: {}", st.status);
    corner
}

/// A 60 x 40 x 30 block in a 64 x 44 x 34 box, G54 on its SW top cell.
fn one_part(shape: StockShape, pos: [f64; 3]) -> State {
    let mut st = State::new();
    let block = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(60.0, 40.0, 30.0));
    st.history.execute(&st.world, camcraft_app::commands::ImportModel::from_mesh("Block", block));
    st.pending.push_back(CommandKind::SetStock { shape, pos, yaw_deg: 0.0 });
    settle(&mut st);
    anchor_sw_top(&mut st);
    st
}

fn boxed() -> State {
    one_part(StockShape::Box { dx: 64.0, dy: 44.0, dz: 34.0 }, [30.0, 20.0, -2.0])
}

/// P1: the Stock page's Fit stock (margin 5) grows the 2 mm box by 3 mm
/// on each side, so G54 moves 3 mm in X, Y and Z; the status names it,
/// and the undo that takes it back names it too.
#[test]
fn fit_stock_names_the_origin_it_carried() {
    let mut st = boxed();
    let was = origin(&st);
    st.pending.push_back(CommandKind::StockFit { margin: 5.0, shape: 0 });
    settle(&mut st);
    assert!(near(origin(&st), [was[0] - 3.0, was[1] - 3.0, was[2] + 3.0]), "{:?} -> {:?}: {}", was, origin(&st), st.status);
    assert!(st.status.starts_with("stock fitted"), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock from X-2.000 Y-2.000 Z32.000 to X-5.000 Y-5.000 Z35.000"), "{}", st.status);
    st.pending.push_back(CommandKind::Undo);
    settle(&mut st);
    assert!(near(origin(&st), was), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "the undo names it: {}", st.status);
}

/// P3: a face to size that only widens the box (top and height as they
/// are) moves G54 5 mm in X, holds program Z, and the status names it.
#[test]
fn an_xy_only_face_to_size_names_the_origin_it_carried() {
    let mut st = State::new();
    st.pending.push_back(CommandKind::SetStock { shape: StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    settle(&mut st);
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    st.history.execute(&st.world, camcraft_app::commands::AddTool::new(&st.world, "EM-1000-4FL", t).expect("add tool"));
    let corner = anchor_sw_top(&mut st);
    let spec = camcraft_app::commands::FaceToSizeSpec::new(
        Some("FTS".into()), "EM-1000-4FL".into(), Some([50.0, 30.0, 20.0]), 0.0, -1.0, 0.5, 6.0, true, 900.0, 250.0,
    );
    st.pending.push_back(CommandKind::FaceToSize(spec));
    settle(&mut st);
    assert!(near(origin(&st), [corner[0] - 5.0, corner[1], corner[2]]), "{corner:?} -> {:?}: {}", origin(&st), st.status);
    assert!(st.status.starts_with("FTS: faces"), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
    assert!(!st.status.contains("kept where it is"), "nothing held: {}", st.status);
}

/// The Model page's Apply alignment (`AlignModelToZPlane` over a
/// `MoveModel`) carries the stock and G54; the status names it.
#[test]
fn a_model_alignment_names_the_origin_it_carried() {
    let mut st = boxed();
    let was = origin(&st);
    let e = model::find_by_name(&st.world, "Block").expect("Block");
    let features = model::features_of(&st.world, &e).expect("features");
    let side = features
        .faces
        .iter()
        .find(|f| f.kind == camcraft_app::geometry::feature::FaceKind::Planar && f.normal[0] > 0.999)
        .map(|f| f.id)
        .expect("the +X side");
    let pick = camcraft_app::operation::GeoSel { entity: "Block".into(), feature: camcraft_app::operation::FeatureSel::Face(side) };
    let lay = camcraft_app::pick::ModelLay { dir: camcraft_app::pick::FaceDir::Down, place: true };
    st.pending.push_back(CommandKind::AlignModelToZ { model: "Block".into(), picks: vec![pick], lay });
    settle(&mut st);
    assert!(!near(origin(&st), was), "the alignment carried G54 (precondition): {}", st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
}

/// NIT 2: a part move that carries a cylinder stock calls a corner anchor
/// the corner of the cylinder's bounds, as the Stock page does.
#[test]
fn a_part_move_of_a_cylinder_stock_says_bounds() {
    let mut st = one_part(StockShape::Cylinder { diameter: 80.0, height: 34.0 }, [30.0, 20.0, -2.0]);
    let was = origin(&st);
    st.pending.push_back(CommandKind::MoveModel { name: "Block".into(), pos: [10.0, 0.0, 0.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    settle(&mut st);
    assert!(near(origin(&st), [was[0] + 10.0, was[1], was[2]]), "{}", st.status);
    assert!(st.status.contains("G54 moved with the stock") && st.status.contains("(the corner of the cylinder's bounds)"), "{}", st.status);
}

/// A re-import that lands from the import worker (outside the command
/// queue) and rewrites a from-model stock names the origin it carried.
#[test]
fn a_worker_reimport_names_the_origin_it_carried() {
    let cube = |x: f64| camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(x, 30.0, 10.0));
    let mut st = State::new();
    st.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", cube(50.0)));
    let stock = camcraft_app::commands::SetStock::new(&st.world, StockShape::FromModel { source: "part".into() }, Default::default());
    st.history.execute(&st.world, stock.expect("stock from part"));
    let at = camcraft_app::commands::SetWcsOrigin::on_stock_point(&st.world, None, [2, 2, 2], camcraft_app::geometry::IDENTITY_Q);
    st.history.execute(&st.world, at.expect("max corner"));
    let was = origin(&st);
    st.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", cube(80.0)));
    assert!(st.status.starts_with("updated part"), "{}", st.status);
    assert!(near(origin(&st), [was[0] + 30.0, was[1], was[2]]), "{was:?} -> {:?}: {}", origin(&st), st.status);
    assert!(st.status.contains("G54 moved with the stock"), "{}", st.status);
}
