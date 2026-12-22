//! #7859: the heights of a `FromPrevious` setup stand on the carried
//! origin box, not on an unused saved stock block of the same setup.
//! Split out of the roots file to keep it under the 400-line law.
//! Provenance: our own fixtures (a faced block) over plain re-clamp
//! practice; no vendor material consulted.

use super::*;

/// #7859: the same class one hop earlier - a `FromPrevious` setup that still
/// holds an unused saved stock block must not read its own block for its
/// heights: the sim ignores that block, so the carried origin box is the
/// truth. A `BottomOfStock` height on Setup2 stands on the carried bottom,
/// as the incoming body does.
#[test]
fn from_previous_setup_with_unused_saved_stock_reads_the_carried_origin_box() {
    use camcraft_app::cl::MoveKind;
    use camcraft_app::operation::HeightReference;

    let (world, mut h) = document(17.5);
    // Setup2 carries from Setup1 (Z -2..18) but keeps an unused saved block Z -1..18.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let unused = Location { pos: Point3::new(0.0, 0.0, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 19.0 }, unused).expect("Setup2 stock"));
    pick(&world, &mut h, StockSource::FromPrevious);
    assert!(camcraft_app::model::stock_world_aabb_for(&world, Some("Setup2")).is_some());

    // The effective box is the carried origin box (bottom -2.0), not the
    // unused own block (bottom -1.0).
    let eff = setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("carried bounds");
    assert!(near(eff.min.z, -2.0, 1e-6), "must read Setup1 bottom -2.0, not Setup2 unused -1.0: {eff:?}");

    // A BottomOfStock height stands on the carried bottom: -2 + 18.5 = 16.5.
    let mut op2 = face(0.0);
    if let OpParams::Face { cut_z, .. } = &mut op2 {
        *cut_z = Height { reference: HeightReference::BottomOfStock, offset: 18.5 };
    }
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, op2).expect("create Face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate Face2"));
    let op_e = camcraft_app::model::find_by_name(&world, "Face2").expect("Face2 entity");
    let tp = camcraft_app::model::toolpath_of(&world, &op_e).expect("Face2 toolpath");
    let cut_z = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(near(cut_z, 16.5, 1e-6), "expected cut at Z 16.5 (-2 + 18.5), got {cut_z}");
    let body = incoming_body(&world, "Setup2").expect("incoming body");
    let (lo, _) = body.bounds().expect("material");
    assert!(near(lo.z, -2.0, 1e-6), "simulator incoming bottom is -2.0: {lo:?}");
}

/// #7859 review fix (SHOULD-FIX 1, the stamp): the stock-sourced stamp
/// term mirrors the resolution - a resolved carry digests the carried
/// stock, own block or not. Editing the unused own block therefore does
/// not move the stamp: the heights stand on the carried box, and moving
/// the carried stock does move it. Without the mirror the own-block
/// digest moves the stamp and the first assertion reads `!fresh`.
#[test]
fn an_unused_own_block_edit_does_not_move_a_carried_stock_op() {
    let (world, mut h) = document(17.5);
    // Setup2 carries from Setup1 (Z -2..18) but keeps an unused saved block Z -1..18.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let unused = Location { pos: Point3::new(0.0, 0.0, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 19.0 }, unused).expect("Setup2 stock"));
    pick(&world, &mut h, StockSource::FromPrevious);

    let mut op2 = face(0.0);
    if let OpParams::Face { cut_z, .. } = &mut op2 {
        *cut_z = Height { reference: camcraft_app::operation::HeightReference::BottomOfStock, offset: 18.5 };
    }
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, op2).expect("create Face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate Face2"));
    assert!(fresh(&world, "Face2"), "the generated op reads fresh");

    // The unused own block is not an input of the op: editing it must not
    // move the stamp.
    let moved = Location { pos: Point3::new(0.0, 0.0, -3.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 25.0 }, moved).expect("move the unused block"));
    assert!(fresh(&world, "Face2"),
        "an unused own block edit must not move a carried stock op: the heights stand on the carried box");

    // The carried stock is an input: moving Setup1's stock reads Stale.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at1 = Location { pos: Point3::new(0.0, 0.0, -4.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, at1).expect("Setup1 stock"));
    assert!(!fresh(&world, "Face2"), "the carried stock moves the stamp: the op stands on the carried box");
}
/// #8175: a TILTED operation's stock heights read the same carried box.
/// Setup2 carries Setup1's stock (Z -2..18) and keeps an unused own
/// block Z -1..10. Turned 45 degrees about X, `fold_height` and
/// `OpFrame::height_z_local` take Top/Bottom of Stock off the carried
/// box's corners along the tool axis, never off the own block's.
#[test]
fn a_tilted_op_in_a_from_previous_setup_reads_the_carried_stock_heights() {
    use camcraft_app::geometry::Aabb;
    use camcraft_app::operation::{HeightReference, OpFrame, Tilt, fold_height};

    let (world, mut h) = document(17.5);
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let unused = Location { pos: Point3::new(0.0, 0.0, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 11.0 }, unused).expect("Setup2 stock"));
    pick(&world, &mut h, StockSource::FromPrevious);

    let tilt = Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] };
    let frame = tilt.frame().expect("A45 states a direction");
    // The box's extremes along the tool axis are at its corners.
    let span = |b: Aabb| {
        let zs = (0..8usize).map(|i| {
            let p = Point3::new([b.min.x, b.max.x][i >> 2 & 1], [b.min.y, b.max.y][i >> 1 & 1], [b.min.z, b.max.z][i & 1]);
            frame.z_local(p)
        });
        zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)))
    };
    let carried = span(setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("carried box"));
    let own = span(camcraft_app::model::stock_world_aabb_for(&world, Some("Setup2")).expect("own block"));
    assert!((carried.0 - own.0).abs() > 0.5 && (carried.1 - own.1).abs() > 0.5, "the fixture tells the boxes apart: {carried:?} {own:?}");

    let at = |reference| Height { reference, offset: 0.0 };
    let opframe = OpFrame::new(Some("Setup2".into()), Some(tilt));
    for (reference, want) in [(HeightReference::TopOfStock, carried.1), (HeightReference::BottomOfStock, carried.0)] {
        let folded = fold_height(&world, Some("Setup2"), Some(&SrcRef::Stock), Some(&frame), at(reference)).expect("folded");
        assert!(near(folded, want, 1e-9), "{reference:?}: fold {folded} must stand on the carried box {want}, not the own block {own:?}");
        let local = opframe.height_z_local(&world, at(reference)).expect("local");
        assert!(near(local, want, 1e-9), "{reference:?}: OpFrame {local} must stand on the carried box {want}, not the own block {own:?}");
    }
}

/// #8175: a rotary operation's stock radius reads the carried stock too.
/// A bar of radius 5 along X; Setup1's bar stock is d20, Setup2 carries
/// it and keeps an unused own d12 bar. The stock radius about X is 10.
#[test]
fn a_rotary_op_in_a_from_previous_setup_reads_the_carried_stock_radius() {
    use camcraft_app::geometry::{Mesh, Triangle, quat_from_axis_angle};

    let ring = |x: f64, j: usize| {
        let th = std::f64::consts::TAU * j as f64 / 72.0;
        Point3::new(x, 5.0 * th.cos(), 5.0 * th.sin())
    };
    let mut bar = Vec::new();
    for j in 0..72 {
        let k = (j + 1) % 72;
        bar.push(Triangle::new(ring(-16.0, j), ring(16.0, k), ring(16.0, j)));
        bar.push(Triangle::new(ring(-16.0, j), ring(-16.0, k), ring(16.0, k)));
        bar.push(Triangle::new(Point3::new(-16.0, 0.0, 0.0), ring(-16.0, k), ring(-16.0, j)));
        bar.push(Triangle::new(Point3::new(16.0, 0.0, 0.0), ring(16.0, j), ring(16.0, k)));
    }
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(bar)));
    let along_x = Location { pos: Point3::new(-16.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    let rod = |d: f64| StockShape::Cylinder { diameter: d, height: 32.0 };
    h.execute(&world, SetStock::new(&world, rod(20.0), along_x).expect("Setup1 stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, SetStock::new(&world, rod(12.0), along_x).expect("Setup2 stock"));
    pick(&world, &mut h, StockSource::FromPrevious);
    assert!(setup_stock::carried_origin_stock(&world, Some("Setup2")).is_some(), "the carry resolves");

    let src = SrcRef::Entity("bar".into());
    let c = camcraft_app::operation::radial_context_about(&world, Some("Setup2"), &src, Some([1.0, 0.0, 0.0])).expect("radial context");
    assert!(near(c.part_rho, 5.0, 1e-6), "the bar's radius: {}", c.part_rho);
    let rho = c.stock_rho.expect("a stock radius");
    assert!(near(rho, 10.0, 1e-6), "the stock radius must be the carried d20 bar's 10, not the own d12 block's 6: {rho}");
}
