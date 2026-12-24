//! #8172: an undersize on picked walls removes only material whose nearest
//! wall is the picked wall. A thin wall between the pick and a feature that
//! was not picked (a blind hole `t` mm behind A's east wall) lies inside
//! the picked wall's skin, so the path law alone let an undersize past `t`
//! cut through into the hole and post clean. Now any other wall within
//! twice the undersize (plus 0.02 mm) of a picked wall, and any second pick
//! that near, is refused by name at Generate; main refused every negative
//! stock on a model source at the door. A whole-model Contour whose
//! Boundary includes another model's face is refused by name too. The
//! plain pick far from any other wall still cuts and posts.
//!
//! Gate map (#8172): covers camcraft_app::operation (contour_sketch_open,
//! generate) and camcraft_motion::machining2d (contour_undersize_isolation,
//! contour_undersize_reach).
//!
//! Provenance: our own plate-with-a-hole fixture (a reviewer's probe rows);
//! a negative wall allowance of published CAM practice. No vendor material
//! consulted.

use camcraft_app::commands::{EditOperationParams, SetStock};
use camcraft_app::operation::{AreaControls, BoundaryMode, BoundaryShape, ExtraBoundary};
use camcraft_app::stock::StockShape;

use super::wall_stock_deep::world_of;
use super::*;

/// A blind feature behind A's east wall: (width in X, half length in Y,
/// floor Z).
type Feature = (f64, f64, f64);
const HOLE: Feature = (2.0, 5.0, 4.0);
const SLOT: Feature = (1.0, 15.0, 6.0);
const POCKET: Feature = (8.0, 10.0, 3.0);

/// A x [-20, 0] to Z 10 with the blind feature `k`, its east wall `t`
/// behind A's east wall.
fn holed_by(t: f64, (w, h, floor): Feature) -> Vec<Triangle> {
    let mut f = Vec::new();
    plate(&rect(-20.0, -20.0, 0.0, 20.0), Some((&rect(-t - w, -h, -t, h), floor)), 0.0, 10.0, &mut f);
    f
}

/// [`holed_by`] with the reviewer's 2 x 10 hole from Z 4 up.
fn holed(t: f64) -> Vec<Triangle> {
    holed_by(t, HOLE)
}

/// The outer rim of A at Z 10 (the hole's rim not among them).
fn rim(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let on = |q: &[f64; 3]| (q[2] - 10.0).abs() < 1e-9 && ((q[0] + 20.0).abs() < 1e-9 || q[0].abs() < 1e-9 || (q[1].abs() - 20.0).abs() < 1e-9);
    let v: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(on))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!v.is_empty(), "the rim chains");
    v
}

/// A source pick: the selection to contour.
type Picks = fn(&World) -> Vec<GeoSel>;

/// A's east edge at Z 10 (its chains), alone.
fn east(w: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(w, "part").expect("part");
    let f = model::features_of(w, &e).expect("features");
    let v: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| !c.closed && feature::chain_points(&f, c).iter().all(|q| q[0].abs() < 1e-9 && (q[2] - 10.0).abs() < 1e-9))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!v.is_empty(), "the east edge");
    v
}

fn leave_at(leave: f64) -> OpParams {
    let mut p = auto();
    if let OpParams::Contour { stock_to_leave, stepdown, .. } = &mut p {
        (*stock_to_leave, *stepdown) = (leave, 2.5);
    }
    p
}

/// "C" on `src(world)` of [`holed`] at `leave`, generated: the refusal, or
/// the path and whether it posts.
fn generated(tool: &str, t: f64, leave: f64, src: fn(&World) -> Vec<GeoSel>) -> Result<(Toolpath, bool), String> {
    generated_on(holed(t), tool, leave, src)
}

fn generated_on(part: Vec<Triangle>, tool: &str, leave: f64, src: fn(&World) -> Vec<GeoSel>) -> Result<(Toolpath, bool), String> {
    let (world, mut h) = world_of(part, tool);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 12.0 }, Default::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "C", tool, SrcRef::Selection(src(&world)), leave_at(leave)).expect("the door takes it"));
    h.execute(&world, GenerateOperation::new(&world, "C").map_err(|e| e.to_string())?);
    let e = model::find_by_name(&world, "C").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok);
    let tp = model::toolpath_of(&world, &e).expect("path");
    Ok((tp.path, camcraft_app::posting::post_setup_unwritten(&world).is_ok()))
}

/// How far the tool edge (radius `r`) goes past the hole's east wall
/// x = -t, beside the hole and below A's top.
fn into_hole(t: &Toolpath, r: f64, wall: f64) -> f64 {
    let mut worst = f64::NEG_INFINITY;
    for m in &t.moves {
        for (a, b) in m.segments3(0.002) {
            for k in 0..=50 {
                let s = f64::from(k) / 50.0;
                let (x, y, z) = (a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s);
                if z < 10.0 - 1e-6 && z > 4.0 && y.abs() <= 5.0 && x > -wall {
                    worst = worst.max(-wall - (x - r));
                }
            }
        }
    }
    worst
}

#[test]
fn an_undersize_through_a_thin_wall_into_a_feature_not_picked_is_refused_by_name() {
    // The reviewer's rows: each cut 0.03 to 0.28 mm into the hole and posted.
    for (tool, t, leave) in [("BB-1000-R1", 0.25, -0.3), ("BB-1000-R1", 0.1, -0.3), ("BB-1000-R1", 0.02, -0.3), ("BB-1000-R1", 0.02, -0.05), ("EM-0600-4FL", 0.02, -0.05)] {
        let tag = format!("{tool} t {t} leave {leave}");
        match generated(tool, t, leave, rim) {
            Err(e) => assert!(e.contains("undersize wall") && e.contains("a wall that was not picked") && e.contains("nearest wall is the picked wall"), "{tag}: {e}"),
            Ok((tp, posts)) => panic!("{tag}: generated (posts {posts}), {:.3} mm into the hole", into_hole(&tp, radius_of(tool), t)),
        }
    }
}

#[test]
fn an_undersize_through_a_thin_wall_into_a_slot_or_pocket_behind_an_edge_is_refused_by_name() {
    // The fix probe's posted rows on the previous head: 0.02 mm behind the
    // wall, A's rim or its east edge alone picked.
    let rows: [(&str, Feature, Picks, f64); 4] =
        [("EM-0600-4FL", POCKET, rim, -0.05), ("BB-1000-R1", SLOT, east, -0.05), ("BB-1000-R1", HOLE, east, -0.3), ("EM-0600-4FL", SLOT, east, -0.1)];
    for (tool, k, src, leave) in rows {
        let tag = format!("{tool} {k:?} leave {leave}");
        match generated_on(holed_by(0.02, k), tool, leave, src) {
            Err(e) => assert!(e.contains("undersize wall") && e.contains("a wall that was not picked"), "{tag}: {e}"),
            Ok((tp, posts)) => panic!("{tag}: generated (posts {posts}), {:.3} mm past the feature's wall", into_hole(&tp, radius_of(tool), 0.02)),
        }
    }
}

#[test]
fn an_undersize_between_two_picked_walls_closer_than_twice_it_is_refused_by_name() {
    // A's top face holds the hole's ring as well; the tool (Ø10) has no
    // room in the 2 mm hole, so the outer pass would cut through the wall.
    let face: fn(&World) -> Vec<GeoSel> = |w| top_face(w, 10.0);
    match generated("BB-1000-R1", 0.25, -0.3, face) {
        Err(e) => assert!(e.contains("undersize wall") && e.contains("another picked wall"), "{e}"),
        Ok((tp, posts)) => panic!("generated (posts {posts}), {:.3} mm into the hole", into_hole(&tp, 5.0, 0.25)),
    }
}

#[test]
fn an_undersize_with_every_other_wall_clear_cuts_the_pick_and_posts() {
    // 1 mm behind the wall: 2u + 0.02 < 1. A's rim, and A's east edge
    // alone (its ends meet square outside corners).
    // (A flat end mill at -0.3 is held by the post's stock check, not by #8172.)
    for (tool, src, leave) in [("BB-1000-R1", rim as fn(&World) -> Vec<GeoSel>, -0.3), ("EM-0600-4FL", rim, -0.05), ("BB-1000-R1", east as fn(&World) -> Vec<GeoSel>, -0.3)] {
        let (tp, posts) = generated(tool, 1.0, leave, src).unwrap_or_else(|e| panic!("{tool} {leave}: {e}"));
        assert!(posts, "{tool} {leave}: the clear pick posts");
        let hole = into_hole(&tp, radius_of(tool), 1.0);
        assert!(hole <= -1.0 - leave + 0.01, "{tool} {leave}: the hole wall keeps 1 - u mm, got {hole}");
    }
}

fn radius_of(tool: &str) -> f64 {
    if tool.starts_with("BB-1000") { 5.0 } else { 3.0 }
}

#[test]
fn a_whole_model_undersize_whose_boundary_includes_another_model_is_refused_by_name() {
    // A whole; B, a model of its own, 15 mm off, its face included.
    let mut a = Vec::new();
    plate(&rect(-20.0, -20.0, 0.0, 20.0), None, 0.0, 10.0, &mut a);
    let mut b = Vec::new();
    plate(&rect(15.0, -20.0, 35.0, 20.0), None, 0.0, 6.0, &mut b);
    for leave in [-0.3, 0.0] {
        let (world, mut h) = world_of(a.clone(), TOOL);
        h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(b.clone())));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 12.0 }, Default::default()).expect("stock"));
        let e = model::find_by_name(&world, "other").expect("other");
        let f = model::features_of(&world, &e).expect("features");
        let id = f.faces.iter().find(|fa| fa.normal[2] > 0.99).map(|fa| fa.id).expect("B's top");
        let shape = BoundaryShape::Picks(vec![GeoSel { entity: "other".into(), feature: FeatureSel::Face(id) }]);
        let area = AreaControls { extra: vec![ExtraBoundary { mode: BoundaryMode::Include, shape }], ..Default::default() };
        h.execute(&world, CreateOperation::new(&world, "C", TOOL, SrcRef::Entity("part".into()), leave_at(leave)).expect("create"));
        h.execute(&world, EditOperationParams::with_area(&world, "C", leave_at(leave), area).expect("the Include is taken"));
        let made = GenerateOperation::new(&world, "C");
        if leave < 0.0 {
            let e = made.err().map(|e| e.to_string()).expect("refused at -0.3");
            assert!(e.contains("undersize wall") && e.contains("would cut another part"), "{e}");
        } else {
            h.execute(&world, made.expect("generated at 0"));
            let op = model::find_by_name(&world, "C").expect("op");
            assert_eq!(camcraft_app::operation::status_of(&world, &op), OpStatus::Ok);
        }
    }
}

#[test]
fn an_undersize_near_another_models_wall_inside_the_part_is_refused_by_name() {
    // B, a model of its own, overlaps A: its east wall stands 0.4 mm behind
    // A's picked east wall. The tool never touches B, but at -0.3 the
    // material it removes lies nearer B's wall than the pick
    // (0.4 < 2 x 0.3 + 0.02); at -0.15 it does not.
    let mut a = Vec::new();
    plate(&rect(-20.0, -20.0, 0.0, 20.0), None, 0.0, 10.0, &mut a);
    let mut b = Vec::new();
    plate(&rect(-2.4, -5.0, -0.4, 5.0), None, 0.0, 10.0, &mut b);
    for leave in [-0.3, -0.15] {
        let (world, mut h) = world_of(a.clone(), "BB-1000-R1");
        h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(b.clone())));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 12.0 }, Default::default()).expect("stock"));
        h.execute(&world, CreateOperation::new(&world, "C", "BB-1000-R1", SrcRef::Selection(rim(&world)), leave_at(leave)).expect("the door takes it"));
        let made = GenerateOperation::new(&world, "C").map_err(|e| e.to_string());
        if leave < -0.2 {
            let e = made.err().expect("refused at -0.3");
            assert!(e.contains("undersize wall") && e.contains("a wall that was not picked"), "{e}");
        } else {
            assert!(made.is_ok(), "-0.15 is clear of B: {:?}", made.err());
        }
    }
}
