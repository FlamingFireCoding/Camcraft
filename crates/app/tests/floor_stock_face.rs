//! #4718: unstaged Face uses the material top for a signed floor allowance.
//! Gate map (#4718): covers camcraft_app::commands and camcraft_app::operation.
//! Provenance: synthetic solids made by these tests.

use camcraft_app::cl::{MoveKind, TiltedFrame};
use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, CreateSetup, DeleteEntity, EditOperationParams, GenerateOperation,
    History, ImportModel, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::schema::{Location, STOCK_NAME};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-0400-2FL";
const CUT_AT_TOP: &str = "Floor stock puts the last cut at or above Top Z";

fn document(part: Mesh) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("part", part));
    let (_, tool) = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool");
    history.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    (world, history)
}

fn face(cut: f64, floor_stock: f64, tilt: Option<Tilt>) -> OpParams {
    OpParams::Face {
        floor_stock,
        holes: Default::default(),
        tilt,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn assert_named_refusal<T>(result: Result<T, CommandError>, context: &str) {
    let text = result.err().map_or_else(String::new, |error| error.to_string());
    assert!(text.contains(CUT_AT_TOP), "{context}: expected the material-top refusal, got {text:?}");
}

fn generate_at(world: &World, history: &mut History, name: &str, frame: Option<&TiltedFrame>, expected: f64) {
    history.execute(world, GenerateOperation::new(world, name).expect("generate the Face"));
    let entity = model::find_by_name(world, name).expect("Face");
    let cached = model::toolpath_of(world, &entity).expect("cached Face");
    let height = |p: Point3| frame.map_or(p.z, |f| f.z_local(p));
    let passes = cached
        .path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (height(m.from) - height(m.to)).abs() < 1e-8);
    let mut count = 0;
    for pass in passes {
        let level = height(pass.to);
        assert!((level - expected).abs() < 1e-8, "{name}: cut at {level}, expected {expected}");
        count += 1;
    }
    assert!(count > 0, "{name}: no planar feed passes");
}

#[test]
fn tilted_unstaged_face_uses_the_real_material_top() {
    // X + Z <= 10 throughout the prism. At B45 the highest material is
    // 10/sqrt(2), although the bounding box reaches 20/sqrt(2).
    let a = Point3::ZERO;
    let b = Point3::new(10.0, 0.0, 0.0);
    let c = Point3::new(0.0, 0.0, 10.0);
    let d = Point3::new(0.0, 40.0, 0.0);
    let e = Point3::new(10.0, 40.0, 0.0);
    let f = Point3::new(0.0, 40.0, 10.0);
    let part = Mesh::from_facets(
        [(a, b, c), (d, f, e), (a, d, b), (b, d, e), (b, e, c), (c, e, f), (a, c, d), (c, f, d)]
            .map(|(p, q, r)| Triangle::new(p, q, r))
            .to_vec(),
    );
    let (world, mut history) = document(part);
    let src = SrcRef::Entity("part".into());
    let tilt = Tilt { basis_version: 1, a_deg: 0.0, b_deg: 45.0, origin: [0.0; 3] };
    let frame = TiltedFrame::from_angles(Point3::ZERO, 0.0, 45.0).expect("tilted frame");
    let below = face(6.5, 0.571, Some(tilt));
    let above = face(6.5, 1.5, Some(tilt));
    history.execute(
        &world,
        CreateOperation::new(&world, "Tilted", TOOL, src.clone(), below).expect("cut below real top"),
    );
    generate_at(&world, &mut history, "Tilted", Some(&frame), 7.071);
    assert_named_refusal(
        CreateOperation::new(&world, "Air", TOOL, src.clone(), above.clone()),
        "tilted create at 8 mm",
    );
    assert_named_refusal(EditOperationParams::new(&world, "Tilted", above.clone()), "tilted edit to 8 mm");

    // An upright tool still cuts at 8 mm, below the prism's 10 mm top.
    history.execute(
        &world,
        CreateOperation::new(&world, "Upright", TOOL, src.clone(), face(6.5, 1.5, None)).expect("upright cut"),
    );
    generate_at(&world, &mut history, "Upright", None, 8.0);
    let upright = Tilt { a_deg: 0.0, b_deg: 0.0, origin: [0.0, 0.0, 3.0], ..tilt };
    history.execute(
        &world,
        CreateOperation::new(&world, "Upright frame", TOOL, src, face(6.5, 1.5, Some(upright)))
            .expect("upright cut with a shifted frame"),
    );
    generate_at(&world, &mut history, "Upright frame", upright.frame().as_ref(), 5.0);

    // Save the higher cut with stock above it, then remove that stock.
    // Regeneration must re-read the real ceiling independently of editing.
    let stock = StockShape::Box { dx: 40.0, dy: 100.0, dz: 20.0 };
    history.execute(&world, SetStock::new(&world, stock, Location::default()).expect("temporary stock"));
    history.execute(&world, EditOperationParams::new(&world, "Tilted", above).expect("cut within temporary stock"));
    history.execute(&world, DeleteEntity::new(&world, STOCK_NAME).expect("remove temporary stock"));
    assert_named_refusal(GenerateOperation::new(&world, "Tilted"), "tilted generation at 8 mm");
}

#[test]
fn unstaged_face_accepts_carried_stock_above_the_part() {
    let part = cube(Point3::new(-10.0, -10.0, -4.0), Point3::new(10.0, 10.0, 0.0));
    let (world, mut history) = document(part);
    let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 6.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -4.0), ..Default::default() };
    history.execute(&world, SetStock::new(&world, stock, at).expect("first setup stock"));
    history.execute(&world, CreateSetup::new(&world, Some("First"), None).expect("first setup"));
    history.execute(
        &world,
        CreateOperation::new(&world, "First Face", TOOL, SrcRef::Stock, face(2.0, 0.0, None)).expect("first Face"),
    );
    generate_at(&world, &mut history, "First Face", None, 2.0);

    history.execute(&world, CreateSetup::new(&world, Some("Second"), None).expect("second setup with no stock"));
    history.execute(
        &world,
        SetSetupStockSource::new(&world, "Second", StockSource::FromPrevious).expect("carry stock"),
    );
    assert!(camcraft_app::setup::stock_entity(&world, Some("Second")).is_none());
    let src = SrcRef::Entity("part".into());
    let create = CreateOperation::new(&world, "Skim", TOOL, src, face(-0.5, 1.0, None));
    assert!(create.is_ok(), "create inside the carried stock: {:?}", create.as_ref().err());
    history.execute(&world, create.expect("create inside the carried stock"));
    generate_at(&world, &mut history, "Skim", None, 0.5);

    let edit = EditOperationParams::new(&world, "Skim", face(-0.75, 1.25, None));
    assert!(edit.is_ok(), "edit inside the carried stock: {:?}", edit.as_ref().err());
    history.execute(&world, edit.expect("edit inside the carried stock"));
    generate_at(&world, &mut history, "Skim", None, 0.5);

    for allowance in [2.5, 3.0] {
        let edit = EditOperationParams::new(&world, "Skim", face(-0.5, allowance, None)).expect("defer carried top");
        history.execute(&world, edit);
        assert_named_refusal(GenerateOperation::new(&world, "Skim"), "generation at or above the carried top");
    }
}
