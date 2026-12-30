//! The bed of a vise is asked for the shape of a piece as it is drawn, not for its sizes
//! (#10164): a block or parallels with an imported shape, a soft jaw, a step block, and a
//! fixture that is a file from the start.
//! Provenance: our own fixtures over plain vise practice; the job is the one of the issue.

use camcraft_app::accessory::Accessory;
use camcraft_app::accessory::jaw::JawSpec;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportFixture, ImportModel, InsertVise, SetStock, UpdateModel, VisePlacement};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube, quat_from_axis_angle, transform_point};
use camcraft_app::mcp::Server;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::seat_check::{Finding, Level};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::vise;
use camcraft_app::world::new_world;
use camcraft_app::{posting, project};
use serde_json::{Value, json};

use super::{CENTRED, FIXED, Job};

const LOW: f64 = 8.0;
const TOP: f64 = 23.0;
/// Over the piece, and away from it.
const NEAR: (f64, f64) = (63.5, 17.0);
const AWAY: (f64, f64) = (-40.0, 0.0);
/// The middle of the second vise.
const SECOND: f64 = 128.5;

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Default::default() }
}

/// The job of the issue: the first vise holds the stock on a block. The second one, `size` at
/// `place`, is empty.
fn two_vises(size: &str, place: Location) -> Job {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 130.0, dy: 44.0, dz: TOP - LOW }, at(0.0, 0.0, LOW)).expect("stock"));
    let sized = |size: &str| vise::size(size).expect(size).half_open().with_opening(44.0);
    let first = InsertVise::new(&world, &sized(CENTRED), None, VisePlacement::At(Location::default())).expect("the first vise");
    h.execute(&world, first);
    let p = sized(size);
    let second = InsertVise::new(&world, &p, None, VisePlacement::At(place)).expect("the second vise");
    let vise = second.name().to_owned();
    h.execute(&world, second);
    let mut j = Job { world, h, vise, p };
    j.block([40.0, 40.0, LOW], Location::default());
    j
}

fn box_of(lo: [f64; 3], hi: [f64; 3]) -> Mesh {
    cube(Point3::new(lo[0], lo[1], lo[2]), Point3::new(hi[0], hi[1], hi[2]))
}

/// The bodies as one mesh.
fn joined(bodies: &[Mesh]) -> Mesh {
    Mesh::from_facets(bodies.iter().flat_map(|b| b.facets.iter().copied()).collect::<Vec<Triangle>>())
}

/// `m`, moved down by `deep` in its own frame.
fn lower(m: &Mesh, deep: f64) -> Mesh {
    let down = |q: Point3| Point3::new(q.x, q.y, q.z - deep);
    Mesh::from_facets(m.facets.iter().map(|t| Triangle::new(down(t.a), down(t.b), down(t.c))).collect::<Vec<_>>())
}

impl Job {
    /// Import `m` over the piece `name`: its record keeps the old sizes.
    fn import_over(&mut self, name: &str, m: Mesh) {
        self.h.execute(&self.world, UpdateModel::new(&self.world, name, m).expect("an import"));
    }

    /// A fixture that is a file from the start.
    fn file(&mut self, name: &str, m: Mesh) -> String {
        let cmd = ImportFixture::new(&self.world, ImportModel::from_mesh(name, m), None).expect("a fixture");
        let name = cmd.name().to_owned();
        self.h.execute(&self.world, cmd);
        name
    }

    fn holds(&self) -> Vec<Finding> {
        self.found().into_iter().filter(|f| f.level == Level::Hold).collect()
    }

    /// A 6 mm hole through the stock.
    fn drill(&mut self, (x, y): (f64, f64)) {
        let tool = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog");
        self.h.execute(&self.world, AddTool::new(&self.world, "DR", tool).expect("tool"));
        let params = OpParams::Drill {
            break_through: Some(0.5),
            break_through_from: Default::default(),
            clearance_z: Height::fixed(TOP + 60.0),
            retract_z: Some(Height::fixed(TOP + 4.0)),
            top_z: Height::fixed(TOP),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 180.0,
            plunge_feed: 180.0,
            holes: vec![Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: TOP, floor_z: LOW, through: true, stepped: false }],
            cross: Vec::new(),
            picks: Default::default(),
            deep_peck: None,
        };
        self.h.execute(&self.world, CreateOperation::new(&self.world, "Drill1", "DR", SrcRef::Stock, params).expect("drill"));
        self.h.execute(&self.world, GenerateOperation::new(&self.world, "Drill1").expect("path"));
    }

    fn post_at(&mut self, hole: (f64, f64)) -> Result<String, String> {
        self.drill(hole);
        posting::post_setup_unwritten(&self.world).map(|p| p.program)
    }

    /// `Some`: one hold, on the vise `vise`, with these words, and the post says them.
    /// `None`: no hold, and the job posts.
    fn answers(&mut self, vise: &str, hole: (f64, f64), words: Option<&str>, case: &str) {
        let holds = self.holds();
        let Some(words) = words else {
            assert!(holds.is_empty(), "{case}: {holds:?}");
            let program = self.post_at(hole).unwrap_or_else(|why| panic!("{case}: refused: {why}"));
            assert!(program.contains("M30"), "{case}");
            return;
        };
        assert!(holds.len() == 1 && holds[0].fixture == vise && holds[0].what.contains(words), "{case}: {words}: {holds:?}");
        let why = self.post_at(hole).expect_err(case);
        assert!(why.contains(words), "{case}: {why}");
    }
}

/// The pieces of the issue: what each is, what it is called, its place on the floor, and its
/// shape in its own frame.
fn pieces() -> [(Accessory, &'static str, Location, Mesh); 4] {
    [
        (
            Accessory::Block { length: 20.0, width: 10.0, height: 7.0 },
            "the block",
            at(75.5, 17.0, 0.0),
            box_of([-10.0, -5.0, 0.0], [10.0, 5.0, 7.0]),
        ),
        (
            Accessory::Parallels { height: 7.0, thickness: 10.0, length: 20.0, spacing: 24.0 },
            "the parallels",
            at(75.5, 0.0, 0.0),
            joined(&[box_of([-10.0, 12.0, 0.0], [10.0, 22.0, 7.0]), box_of([-10.0, -22.0, 0.0], [10.0, -12.0, 7.0])]),
        ),
        (
            Accessory::SoftJaw { width: 120.0, height: 10.0, thickness: 7.0, spec: JawSpec::default() },
            "the soft jaw",
            at(125.5, 12.0, 0.0),
            box_of([-60.0, 0.0, 0.0], [60.0, 7.0, 10.0]),
        ),
        (
            Accessory::StepBlock { steps: 2, rise: 5.0, run: 10.0, width: 10.0 },
            "the step block",
            at(75.5, 0.0, 0.0),
            box_of([-10.0, -5.0, 0.0], [10.0, 5.0, 10.0]),
        ),
    ]
}

fn words(noun: &str, name: &str, deep: f64) -> String {
    let stand = if noun == "the parallels" { "stand" } else { "stands" };
    format!("{noun} '{name}' {stand} {deep:.3} mm in the bed of the vise")
}

/// The dangerous job. The drill strikes the imported block where it stands on the machine.
/// Drawn 5 mm in the bed, the block is under the drill in the model only.
#[test]
fn an_imported_block_in_the_bed_does_not_post() {
    let (what, noun, place, shape) = pieces()[0].clone();
    let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
    let name = j.insert(&what, place);
    j.import_over(&name, shape.clone());
    assert!(j.holds().is_empty(), "{:?}", j.holds());
    let why = j.post_at(NEAR).expect_err("on the floor");
    assert!(why.contains("strikes a fixture"), "{why}");

    let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
    let name = j.insert(&what, place);
    j.import_over(&name, lower(&shape, 5.0));
    let f = j.holds().remove(0);
    assert_eq!(f.refusal.as_deref(), Some("lift the block out of the bed of the vise"));
    assert!(!f.seats() && f.hang.is_none(), "{f:?}");
    let vise = j.vise.clone();
    j.answers(&vise, NEAR, Some(&words(noun, &name, 5.0)), "5 mm in the bed");
}

/// Each row of the issue, with the hole away from the piece: only the seat check can refuse.
#[test]
fn each_piece_is_held_by_its_depth_with_and_without_an_import() {
    for (what, noun, place, shape) in pieces() {
        for import in [false, true] {
            for (deep, held) in [(0.0, false), (0.01, false), (0.05, true), (1.0, true), (5.0, true)] {
                let case = format!("{noun}, import {import}, {deep} in the bed");
                let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
                let mut to = place;
                if !import {
                    to.pos.z -= deep;
                }
                let name = j.insert(&what, to);
                if import {
                    j.import_over(&name, lower(&shape, deep));
                }
                let (vise, text) = (j.vise.clone(), words(noun, &name, deep));
                j.answers(&vise, AWAY, held.then_some(text.as_str()), &case);
            }
        }
    }
}

/// The same imported block in the bed of a vise with a fixed jaw, of a tilted vise and of the
/// vise that holds the stock.
#[test]
fn an_imported_block_is_held_in_the_bed_of_each_vise() {
    let shape = box_of([-10.0, -5.0, 0.0], [10.0, 5.0, 7.0]);
    let block = Accessory::Block { length: 20.0, width: 10.0, height: 7.0 };
    let tilted = Location { pos: Point3::new(400.0, 0.0, 0.0), rot: quat_from_axis_angle(0, 20.0_f64.to_radians()) };
    for (case, size, second, first, spot) in [
        ("a fixed jaw", FIXED, at(400.0, 22.0, 0.0), false, Point3::new(-50.0, -22.0, 0.0)),
        ("tilted", CENTRED, tilted, false, Point3::new(-50.0, 0.0, 0.0)),
        ("with the stock", CENTRED, at(400.0, 0.0, 0.0), true, Point3::new(45.0, 0.0, 0.0)),
    ] {
        for deep in [0.0, 5.0] {
            let mut j = two_vises(size, second);
            let on = if first { Location::default() } else { second };
            let name = j.insert(&block, Location { pos: transform_point(spot, on.pos, on.rot), rot: on.rot });
            j.import_over(&name, lower(&shape, deep));
            let holds = j.holds();
            if deep == 0.0 {
                assert!(holds.is_empty(), "{case}: {holds:?}");
                continue;
            }
            let text = words("the block", &name, deep);
            assert!(holds.len() == 1 && holds[0].what.contains(&text), "{case}: {holds:?}");
            assert_eq!(holds[0].fixture == j.vise, !first, "{case}: {holds:?}");
            assert!(j.post_at(AWAY).expect_err(case).contains(&text), "{case}");
        }
    }
}

/// A file is read by its own faces: where it is over the bed, and not by the box round it.
#[test]
fn a_fixture_from_a_file_is_read_by_its_own_shape() {
    // The bed of the second vise is X66 to X191. The leg stands beside it, the arm on it.
    let hook = |deep: f64| joined(&[box_of([195.0, -5.0, -20.0], [200.0, 5.0, 7.0]), box_of([180.0, -5.0, -deep], [200.0, 5.0, 7.0])]);
    for (case, m, deep) in [
        ("a stop on the floor", box_of([65.5, 12.0, 0.0], [85.5, 22.0, 7.0]), None),
        ("a stop in the bed", box_of([65.5, 12.0, -5.0], [85.5, 22.0, 2.0]), Some(5.0)),
        ("a leg beside the bed", hook(0.0), None),
        ("a leg beside the bed and an arm in it", hook(3.0), Some(3.0)),
    ] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let name = j.file("Stop", m);
        let (vise, text) = (j.vise.clone(), words("the fixture", &name, deep.unwrap_or_default()));
        j.answers(&vise, AWAY, deep.map(|_| text.as_str()), case);
    }
}

/// A body that is wider than the bed has no wall in it: only a face, or nothing at all.
#[test]
fn a_body_wider_than_the_bed_is_held_with_its_true_depth() {
    let base = vise::size(CENTRED).expect(CENTRED).base_height;
    for (case, z, deep) in [
        ("on the floor", (0.0, 7.0), None),
        ("under the vise", (-base - 10.0, -base), None),
        ("from the floor down", (-3.0, 7.0), Some(3.0)),
        ("from the underside up", (-base - 10.0, -2.0), Some(base - 2.0)),
        ("all round the bed", (-base - 10.0, 7.0), Some(base)),
    ] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let name = j.file("Plate", box_of([450.0, -200.0, z.0], [750.0, 200.0, z.1]));
        let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
        match deep {
            None => assert!(holds.is_empty(), "{case}: {holds:?}"),
            Some(deep) => assert!(holds.len() == 1 && holds[0].contains(&words("the fixture", &name, deep)), "{case}: {deep}: {holds:?}"),
        }
    }
}

/// A sheet that is thinner than a touch, and a plate whose top is missing in the file: each has
/// one height only in the bed. It is said, and never passed over.
#[test]
fn a_sheet_and_an_open_mesh_in_the_bed_are_held() {
    let plate = |z: (f64, f64)| box_of([450.0, -200.0, z.0], [750.0, 200.0, z.1]);
    let open = |z: (f64, f64)| {
        let whole = plate(z);
        let under = |t: &&Triangle| [t.a, t.b, t.c].iter().any(|q| q.z < z.1 - 1e-6);
        Mesh::from_facets(whole.facets.iter().filter(under).copied().collect::<Vec<_>>())
    };
    for (case, m, held) in [
        ("a sheet in the bed", plate((-5.0, -4.99)), true),
        ("a sheet on the floor", plate((0.0, 0.01)), false),
        ("an open plate in the bed", open((-5.0, 7.0)), true),
        ("an open plate on the floor", open((0.0, 7.0)), false),
    ] {
        let mut j = two_vises(CENTRED, at(600.0, 0.0, 0.0));
        let name = j.file("Plate", m);
        let holds: Vec<String> = j.holds().into_iter().map(|f| f.what).collect();
        let right = if held { holds.len() == 1 && holds[0].contains(&words("the fixture", &name, 5.0)) } else { holds.is_empty() };
        assert!(right, "{case}: {holds:?}");
    }
}

/// The old size is in the bed, and the shape that is drawn stands on the floor: no hold. Undo
/// brings the old shape and its hold back.
#[test]
fn the_old_size_in_the_bed_is_no_steel() {
    let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
    let name = j.block([20.0, 10.0, 7.0], at(75.5, 17.0, -5.0));
    let text = words("the block", &name, 5.0);
    assert!(j.holds().len() == 1 && j.holds()[0].what.contains(&text), "{:?}", j.holds());
    j.import_over(&name, box_of([-10.0, -5.0, 5.0], [10.0, 5.0, 12.0]));
    assert!(j.holds().is_empty(), "{:?}", j.holds());
    assert!(j.h.undo(&j.world));
    assert!(j.holds().len() == 1 && j.holds()[0].what.contains(&text), "{:?}", j.holds());
    j.h.redo(&j.world);
    let vise = j.vise.clone();
    j.answers(&vise, AWAY, None, "the shape on the floor");
}

/// The real shape of the second vise in its own frame: a body from Y-130 to `end`, with its top
/// at `top`.
fn other_body(end: f64, top: f64) -> Mesh {
    box_of([-62.5, -130.0, -69.0], [62.5, end, top])
}

/// The hold of the old sizes goes away only where the real shape is in no other steel: here it is
/// clear of the bed and 5 mm in the jaw. The jaw face is at Y22, and the jaw is 20 high.
#[test]
fn a_shape_that_left_the_bed_for_a_jaw_stays_held() {
    for (y, held) in [(27.0, true), (22.0, false)] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let name = j.block([20.0, 10.0, 7.0], at(75.5, 0.0, -5.0));
        j.import_over(&name, box_of([-10.0, y - 10.0, 5.0], [10.0, y, 12.0]));
        let (vise, text) = (j.vise.clone(), format!("the block '{name}' stands 5.000 mm in a jaw"));
        j.answers(&vise, AWAY, held.then_some(text.as_str()), &format!("the shape ends at Y{y}"));
    }
}

/// The old size is in the jaw and the real shape is in the bed. The box rule and the bed rule both
/// see it, and the hold says it one time.
#[test]
fn a_piece_in_the_bed_is_named_one_time() {
    let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
    let name = j.block([20.0, 20.0, 20.0], at(75.5, 23.0, 0.0));
    j.import_over(&name, box_of([-10.0, -15.0, -5.0], [10.0, -5.0, 2.0]));
    let holds = j.holds();
    assert!(holds.len() == 1 && holds[0].what.contains(&words("the block", &name, 5.0)), "{holds:?}");
    assert_eq!(holds[0].what.matches("in the bed of the vise").count(), 1, "{holds:?}");
}

/// A vise with an imported shape has no known bed. A piece in the old bed is held where it is in
/// the real steel, and it posts where the real shape ends before it.
#[test]
fn the_old_bed_of_an_imported_vise_is_no_steel() {
    for plain in [true, false] {
        for (end, held) in [(130.0, true), (11.0, false)] {
            let case = format!("a plain fixture {plain}, the vise ends at Y{end}");
            let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
            // From Y12 to Y22, and 5 mm in the old bed.
            let name = if plain { j.file("Stop", box_of([65.5, 12.0, -5.0], [85.5, 22.0, 2.0])) } else { j.block([20.0, 10.0, 7.0], at(75.5, 17.0, -5.0)) };
            let vise = j.vise.clone();
            j.import_over(&vise, other_body(end, 0.0));
            let noun = if plain { "fixture" } else { "block" };
            let text = format!("the {noun} '{name}' stands in the steel of the vise, which has an imported shape");
            j.answers(&vise, AWAY, held.then_some(text.as_str()), &case);
        }
    }
}

/// A soft jaw belongs in the vise, and nobody knows the jaws of an imported one: it is said and
/// not held. The same for a fixture on the old floor, where the real one is 2 mm higher. Clear of
/// the real steel nothing is said.
#[test]
fn steel_in_an_imported_vise_away_from_its_old_bed_is_said() {
    for (plain, top, said) in [(false, 0.0, true), (false, -10.0, false), (true, 2.0, true), (true, 0.0, false)] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let (what, _, mut place, _) = pieces()[2].clone();
        place.pos.z = -5.0;
        let name = if plain { j.file("Stop", box_of([65.5, 12.0, 0.0], [85.5, 22.0, 7.0])) } else { j.insert(&what, place) };
        let vise = j.vise.clone();
        j.import_over(&vise, other_body(130.0, top));
        assert!(j.holds().is_empty(), "{top}: {:?}", j.holds());
        let words = format!("it is drawn in the steel of the vise '{vise}', which has an imported shape");
        let found = j.found();
        assert_eq!(found.iter().any(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains(&words)), said, "{top}: {found:?}");
    }
}

/// An open mesh round the edge of the vise has no inside to compare, and no face of it is in the
/// steel: the post says that nothing checked the two.
#[test]
fn an_open_mesh_at_an_imported_vise_is_said() {
    let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
    // The vise ends at X191. The far side at X200 is missing.
    let hook = joined(&[box_of([195.0, -5.0, -20.0], [200.0, 5.0, 7.0]), box_of([180.0, -5.0, 1.0], [200.0, 5.0, 7.0])]);
    let open = hook.facets.iter().filter(|t| [t.a, t.b, t.c].iter().any(|q| q.x < 199.0)).copied().collect::<Vec<_>>();
    let name = j.file("Stop", Mesh::from_facets(open));
    let vise = j.vise.clone();
    j.import_over(&vise, other_body(130.0, 0.0));
    let words = format!("it stands at the vise '{vise}', and '{vise}' has an imported shape: nothing checked");
    let found = j.found();
    assert!(j.holds().is_empty() && found.iter().any(|f| f.fixture == name && f.what.contains(&words)), "{found:?}");
}

/// The dangerous job from its file, through MCP and through the command line: no file is
/// written.
#[test]
fn mcp_and_the_command_line_do_not_post_it() {
    let dir = std::env::temp_dir().join(format!("bed-10164-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    for deep in [5.0, 0.0] {
        let mut j = two_vises(CENTRED, at(SECOND, 0.0, 0.0));
        let name = j.block([20.0, 10.0, 7.0], at(75.5, 17.0, 0.0));
        j.import_over(&name, lower(&box_of([-10.0, -5.0, 0.0], [10.0, 5.0, 7.0]), deep));
        // On the floor, away from the block, the same two ways write the program.
        j.drill(if deep > 0.0 { NEAR } else { AWAY });
        let (job, nc) = (dir.join("job.camproj"), dir.join("out.nc"));
        project::save(&j.world, &job).expect("save");
        let (job, out) = (job.display().to_string(), nc.display().to_string());

        let mut server = Server::new();
        let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
        server.handle(&init).expect("the server answers");
        let mut call = |tool: &str, args: Value| {
            let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": args } });
            server.handle(&msg).expect("a reply")["result"].clone()
        };
        let opened = call("open_project", json!({ "path": job }));
        assert_ne!(opened["isError"], json!(true), "{opened}");
        let posted = call("post", json!({ "output": out }));
        assert_eq!(posted["isError"] == json!(true), deep > 0.0, "{deep}: {posted}");
        assert_eq!(posted.to_string().contains("5.000 mm in the bed of the vise"), deep > 0.0, "{posted}");
        assert_eq!(nc.exists(), deep == 0.0, "MCP, {deep}");
        let _ = std::fs::remove_file(&nc);

        let code = camcraft_app::cli::run(&["process".into(), job, "-o".into(), out]);
        assert_eq!((code == 0, nc.exists()), (deep == 0.0, deep == 0.0), "the command line, {deep}");
        let _ = std::fs::remove_file(&nc);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
