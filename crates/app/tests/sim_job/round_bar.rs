//! `examples/round-bar-4axis.camproj` and the program it posts: a 40 mm round bar, 60 mm
//! long, along X on the A axis of a Tormach 770MX with microARC 4, and one Rotary Parallel
//! pass with a 6 mm ball that turns a 38 mm journal into its middle. The stock of the
//! setup is a cylinder, so the sim job states it as one along X.
//! Provenance: our own example, built through our own commands.
//!
//! Regenerate the project and the program after an intentional change:
//! `WRITE_GOLDEN=1 cargo test -p camcraft-app --test files_s -- sim_job::round_bar`

use std::path::PathBuf;

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SelectPost,
    SetSetupWcsFromPivot, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cylinder};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{posting, project};
use camcraft_sim::sim_bundle::{AnalyticStockShape, BundleRotary, LoadedStock};

use super::{Tmp, export};

/// The radius of the bar and of the journal, and the bar's length.
const R: f64 = 20.0;
const JOURNAL_R: f64 = 19.0;
const BAR: f64 = 60.0;
/// A quarter turn about Y: an upright cylinder then runs along +X.
const ALONG_X: [f64; 4] = [0.0, std::f64::consts::FRAC_1_SQRT_2, 0.0, std::f64::consts::FRAC_1_SQRT_2];

fn repo(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel)
}

fn build() -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tormach 770MX + microARC 4").expect("machine"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Tormach PathPilot".into())).expect("post"));
    // The journal: X-45 to X-15, on the Y0 Z0 line.
    let turned = cylinder(2.0 * JOURNAL_R, 30.0, 96);
    let along = |p: Point3| Point3::new(p.z - 45.0, p.y, -p.x);
    let facets = turned.facets.iter().map(|t| Triangle::new(along(t.a), along(t.b), along(t.c))).collect();
    h.execute(&world, ImportModel::from_mesh("journal", Mesh::from_facets(facets)));
    let bar = StockShape::Cylinder { diameter: 2.0 * R, height: BAR };
    let at = Location { pos: Point3::new(-BAR, 0.0, 0.0), rot: ALONG_X };
    h.execute(&world, SetStock::new(&world, bar, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", ball).expect("T1"));
    let wrap = OpParams::RotaryParallel {
        pass_lead: Default::default(),
        tolerance: 0.05,
        chord_tolerance: None,
        stepover: Some(2.0),
        clearance_z: Height::fixed(R + 12.0),
        retract_z: None,
        top_z: Height::fixed(R),
        bottom_z: Height::fixed(-R),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        stated_axis: None,
        picks: Default::default(),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    };
    let op = CreateOperation::new(&world, "Journal", "BN-0600", SrcRef::Entity("journal".into()), wrap).expect("op");
    h.execute(&world, op);
    h.execute(&world, GenerateOperation::new(&world, "Journal").expect("generates"));
    world
}

#[test]
fn the_round_bar_example_posts_and_states_its_stock_as_a_cylinder_along_x() {
    let (project_file, program_file) = (repo("examples/round-bar-4axis.camproj"), repo("examples/round-bar-4axis.nc"));
    let tmp = Tmp::new("round-bar");
    let posted = |world: &World| {
        posting::post_setup(world, &tmp.join("p.nc")).unwrap_or_else(|e| panic!("the round bar must post: {e}")).program
    };
    let load = || {
        let world = camcraft_app::world::new_world();
        let notes = project::load_noted(&world, &project_file).expect("load the example");
        assert!(notes.is_empty(), "{notes:?}");
        world
    };
    if std::env::var_os("WRITE_GOLDEN").is_some() {
        project::save(&build(), &project_file).expect("write the example project");
        std::fs::write(&program_file, posted(&load())).expect("write the example program");
    }
    let world = load();
    assert!(posting::verification_gate(&world).is_empty(), "{:?}", posting::verification_gate(&world));
    // The committed program is what the committed project posts.
    let want = std::fs::read_to_string(&program_file).expect("the example program");
    assert_eq!(posted(&world), want);
    assert!(want.lines().any(|l| l.contains("G93")), "the pass turns A on its feeds");

    let job = export(&world, &tmp.join("job"));
    let LoadedStock::Analytic(stock) = &job.stock else { panic!("a cylinder along X is analytic") };
    assert_eq!(stock.shape, AnalyticStockShape::Cylindrical);
    let e = stock.extents_mm.expect("extents");
    for (got, want) in e.min.into_iter().chain(e.max).zip([-BAR, -R, -R, 0.0, R, R]) {
        assert!((got - want).abs() < 1e-9, "{e:?}");
    }
    assert_eq!(job.rotary, Some(BundleRotary { reversed: false, continuous: true }));
}
