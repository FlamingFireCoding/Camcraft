//! #9248: the machine of the 3D pane where less than all of it is stated: a
//! machine with no work position has the stock on the middle of its table, and
//! the generic mill takes the place of one that is not stated or has no model.
//! No check reads that place or the generic mill.
//!
//! Gate map: covers camcraft-simview src/generic.rs, src/play_seed.rs and
//! src/playback/machine.rs.
//!
//! Provenance: our own tests; `vmc-tree.mch` (our own invented mill) stands
//! in for the shipped file where a place is measured.

use std::path::{Path, PathBuf};

use camcraft_sim::geometry::Point3;
use camcraft_simview::check::args::{parse, Args, Parsed};
use camcraft_simview::check::inputs::read_machine;
use camcraft_simview::check::{judge, read_inputs};
use camcraft_simview::generic::{self, FOUR_AXIS, THREE_AXIS};
use camcraft_simview::play_seed::{seed, seed_from};
use camcraft_simview::playback::{Place, Playback, Rig, Side};

use super::urdf_mill::Mill;
use super::{at, program, tmp, tree_mch, TOOLS};

/// The stock from X-40 to 40, Y-20 to 60 and Z-10 to 0: its bottom is at Z-10,
/// and its middle at X0 Y20.
const STOCK: &str = "-40,-20,-10,40,60,0";
const BOX: [f64; 6] = [-40.0, -20.0, -10.0, 40.0, 60.0, 0.0];

/// A folder of machine files with the mill `from` as the generic one.
pub fn machines(name: &str, from: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-generic-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the folder");
    std::fs::copy(from, dir.join(THREE_AXIS)).expect("the machine file");
    dir
}

fn args(name: &str, extra: &[&str]) -> Args {
    let (nc, post) = (tmp(name, &program("")), at("assets/posts/fanuc.cps"));
    let raw: Vec<String> = [nc.as_str(), "--post", &post, "--stock", STOCK, "--tools", TOOLS].iter().chain(extra).map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse") };
    *a
}

fn played(a: &Args, machines: Result<&Path, String>) -> Playback {
    Playback::new(seed_from(a, read_inputs(a).expect("reads"), machines).expect("the stock plays"))
}

/// The middle of the top of the table with the nose at `nose`, in the frame of
/// the stock: the work-side body that stands still.
fn table(rig: &Rig, nose: Point3) -> [f64; 3] {
    let faces = rig.faces_at(nose).expect("the machine poses");
    let last = faces.iter().filter(|f| f.side == Side::Work).map(|f| f.body).max().expect("a work body");
    let none = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let [x0, y0, x1, y1, top] = faces.iter().filter(|f| f.body == last).flat_map(|f| f.corners).fold(none, |b, p| {
        [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y), b[4].max(p.z)]
    });
    [0.5 * (x0 + x1), 0.5 * (y0 + y1), top]
}

fn on_the_middle(rig: &Rig, what: &str) {
    for nose in [Point3::ZERO, Point3::new(-30.0, 12.0, 60.0)] {
        let got = table(rig, nose);
        assert!(got.iter().zip([0.0, 20.0, -10.0]).all(|(a, b)| (a - b).abs() < 1e-6), "{what} at {nose:?}: {got:?}");
    }
}

#[test]
fn with_no_machine_file_the_stock_is_on_the_middle_of_the_generic_table() {
    let dir = machines("table", &tree_mch());
    // The work position of the user is of the user's machine: it does not move this one.
    for (name, extra) in [("generic-none.nc", &[][..]), ("generic-wcs.nc", &["--wcs", "G54=100,20,-300"][..])] {
        let p = played(&args(name, extra), Ok(&dir));
        let rig = p.machine().expect("a machine");
        assert_eq!(rig.place(), &Place::Generic("no machine file is given (--machine)".to_owned()));
        on_the_middle(rig, name);
    }
}

#[test]
fn a_stated_machine_with_no_work_position_has_the_stock_on_the_middle_of_its_own_table() {
    let mch = tree_mch();
    let none = || Err("not read".to_owned());
    let p = played(&args("own-table.nc", &["--machine", &mch]), none());
    let rig = p.machine().expect("a machine");
    assert_eq!((rig.name(), rig.place()), ("vmc-tree.mch", &Place::Assumed));
    on_the_middle(rig, "generated");
    let mill = Mill::new("own-urdf");
    let p = played(&args("own-urdf.nc", &["--machine", &mill.path("mill.mch")]), none());
    let rig = p.machine().expect("a machine");
    assert_eq!(rig.place(), &Place::Assumed);
    assert!((table(rig, Point3::ZERO)[2] + 10.0).abs() < 1e-6, "by the table link");
    // A stated position is used as it is stated.
    let p = played(&args("own-wcs.nc", &["--machine", &mch, "--wcs", "G54=0,0,50"]), none());
    assert_eq!(p.machine().expect("a machine").place(), &Place::Stated);
}

#[test]
fn the_generic_machine_takes_the_place_of_one_with_no_model_and_says_why() {
    let dir = machines("stands-in", &tree_mch());
    let bare = at("assets/machines/3axis-vmc.mch");
    for (name, extra) in [("bare.nc", &["--machine", bare.as_str()][..]), ("bare-wcs.nc", &["--machine", bare.as_str(), "--wcs", "G54=0,0,50"][..])] {
        let p = played(&args(name, extra), Ok(&dir));
        let rig = p.machine().expect("a machine");
        let why = "3axis-vmc.mch states no part tree (kinematics.default.parts): no model is generated";
        assert_eq!((rig.name(), rig.place()), (THREE_AXIS, &Place::Generic(why.to_owned())));
        on_the_middle(rig, name);
    }
}

#[test]
fn the_generic_machine_takes_the_place_of_boxes_where_no_position_is_stated() {
    let mill = Mill::new("before-boxes");
    let dir = machines("before-boxes", &tree_mch());
    let boxes = args("boxes.nc", &["--machine", &tree_mch()]);
    let p = played(&boxes, Ok(&dir));
    assert_eq!(p.machine().expect("a machine").place(), &Place::Generic("vmc-tree.mch states no 3D model (urdf)".to_owned()));
    // A model of its own stays, and so do the boxes that the check judges.
    let p = played(&args("model.nc", &["--machine", &mill.path("mill.mch")]), Ok(&dir));
    assert_eq!(p.machine().expect("a machine").place(), &Place::Assumed);
    let p = played(&args("judged.nc", &["--machine", &tree_mch(), "--wcs", "G54=0,0,50"]), Ok(&dir));
    assert_eq!(p.machine().expect("a machine").place(), &Place::Stated);
}

#[test]
fn why_there_is_no_generic_machine_is_named_and_the_program_plays() {
    let a = args("generic-gone.nc", &[]);
    let empty = std::env::temp_dir().join(format!("camcraft-generic-empty-{}", std::process::id()));
    std::fs::create_dir_all(&empty).expect("the folder");
    for (dir, want) in [(Ok(empty.as_path()), THREE_AXIS), (Err("no folder".to_owned()), "no folder")] {
        let p = played(&a, dir);
        let why = p.machine().expect_err("no machine");
        assert!(why.starts_with("no machine file is given (--machine); the generic machine is not shown: ") && why.contains(want), "{why}");
    }
    // The part turns about a line of the machine: a mill with no A axis is not taken for one.
    let dir = machines("turns", &tree_mch());
    std::fs::copy(tree_mch(), dir.join(FOUR_AXIS)).expect("the machine file");
    for (name, extra) in [("generic-a.nc", &[][..]), ("own-a.nc", &["--machine", tree_mch().as_str()][..])] {
        let p = played(&args(name, &[&["--indexed-a", "+X"], extra].concat()), Ok(&dir));
        assert!(p.machine().is_err_and(|why| why.contains("has no A axis that turns the part")), "{name}: {:?}", p.machine().err());
    }
}

/// The work-side corners of the shipped 4-axis mill that A moves, with the nose at `nose`: each at
/// A0 and at `a`.
fn platter(rig: &Rig, nose: Point3, a: f64) -> Vec<(Point3, Point3)> {
    let (rest, turned) = (rig.faces_at(nose).expect("poses"), rig.faces_turned(nose, a).expect("turns"));
    let corners = |faces: Vec<camcraft_simview::playback::Face>| faces.into_iter().filter(|f| f.side == Side::Work).flat_map(|f| f.corners).collect::<Vec<_>>();
    let far = |(p, q): &(Point3, Point3)| (p.x - q.x).hypot(p.y - q.y).hypot(p.z - q.z) > 1e-6;
    corners(rest).into_iter().zip(corners(turned)).filter(far).collect()
}

#[test]
fn a_part_that_a_turns_is_on_the_line_of_the_a_axis_of_the_generic_mill_and_turns_with_it() {
    let dir = generic::folder().expect("the shipped machines");
    let four = dir.join(FOUR_AXIS).to_str().expect("text").to_owned();
    let bare = at("assets/machines/tormach-770mx-microarc4.mch");
    for (name, extra, place) in [
        ("a-none.nc", &[][..], "no machine file is given (--machine)"),
        ("a-bare.nc", &["--machine", bare.as_str()][..], "tormach-770mx-microarc4.mch: the model has no spindle body: the machine is not placed at the tool"),
        ("a-own.nc", &["--machine", four.as_str()][..], ""),
    ] {
        {
            let p = played(&args(name, &[&["--continuous-a", "+X"], extra].concat()), Ok(&dir));
            let rig = p.machine().unwrap_or_else(|why| panic!("{name}: {why}"));
            assert_eq!((rig.name(), rig.on_axis()), (FOUR_AXIS, true), "{name}");
            assert_eq!(rig.place(), &if place.is_empty() { Place::Assumed } else { Place::Generic(place.to_owned()) });
            for (nose, a) in [(Point3::ZERO, 90.0), (Point3::new(-30.0, 12.0, 160.0), 30.0), (Point3::ZERO, -750.0)] {
                let turned = platter(rig, nose, a);
                assert!(!turned.is_empty(), "{name}: A turns the platter");
                // The part point p stands at (y cos A + z sin A, z cos A - y sin A), as the picture of the stock.
                let (s, c) = a.to_radians().sin_cos();
                for (p, q) in &turned {
                    let want = Point3::new(p.x, p.y * c + p.z * s, p.z * c - p.y * s);
                    assert!((q.x - want.x).hypot(q.y - want.y).hypot(q.z - want.z) < 1e-6, "{name} A{a}: {p:?} to {q:?}, not {want:?}");
                }
                let face = turned.iter().map(|(p, _)| p.x).fold(f64::NEG_INFINITY, f64::max);
                assert!((face - BOX[0]).abs() < 1e-6, "{name}: the stock is against the platter: {face}");
            }
        }
    }
}

#[test]
fn a_program_that_goes_home_plays_with_the_home_of_the_machine_in_the_picture() {
    // Each post of ours goes home at the end: with no work position the check
    // does not know where that is, and the picture had no playback at all.
    let mch = tree_mch();
    let dir = machines("home", &mch);
    let text = program("").replacen("M30", "G53 G0 Z0.\nM30", 1);
    assert!(text.contains("G53 G0 Z0."), "{text}");
    for (name, extra) in [("home-none.nc", &[][..]), ("home-own.nc", &["--machine", mch.as_str()][..])] {
        let a = Args { program: tmp(&format!("text-{name}"), &text), ..args(name, extra) };
        let p = played(&a, Ok(&dir));
        let rig = p.machine().expect("a machine");
        on_the_middle(rig, name);
        let nose = p.tool_at(p.transport.total() - 1, 1.0).and_then(|t| t.nose()).expect("a tool with a length");
        assert!((nose.z + rig.origin()[2]).abs() < 1e-6, "{name}: the spindle ends at machine Z0: {nose:?}");
        // The check does not take the place of the picture for its own.
        let report = judge(&a).expect("judges").text();
        assert!(report.contains("NOT JUDGED  reference moves: ") && report.contains("result: NOT JUDGED"), "{report}");
        // With no table to put the stock on, home stays unknown.
        let bare = Args { machine: None, ..a };
        let why = seed_from(&bare, read_inputs(&bare).expect("reads"), Err("no folder".to_owned())).err();
        assert!(why.as_ref().is_some_and(|w| w.contains("does not guess one")), "{why:?}");
    }
}

#[test]
fn no_check_reads_the_generic_machine_or_the_place_on_the_table() {
    let mch = tree_mch();
    for (name, extra, unread) in [
        ("judge-none.nc", &["--wcs", "G54=0,0,0"][..], &["machine limits", "machine model"][..]),
        ("judge-table.nc", &["--machine", mch.as_str()][..], &["machine model"][..]),
    ] {
        let report = judge(&args(name, extra)).expect("judges").text();
        assert!(report.contains("result: NOT JUDGED"), "{report}");
        for check in unread {
            assert!(report.contains(&format!("NOT JUDGED  {check}: ")), "{check}:\n{report}");
            assert!(!report.contains(&format!("PASS        {check}")) && !report.contains(&format!("FAIL        {check}")), "{check}:\n{report}");
        }
        assert!(!report.contains(THREE_AXIS), "{report}");
    }
}

#[test]
fn each_shipped_mill_gives_a_picture_with_the_stock_on_a_table() {
    let dir = generic::folder().expect("the shipped machines");
    let p = Playback::new(seed(&args("shipped-none.nc", &[])).expect("plays"));
    assert_eq!(p.machine().expect("the shipped generic mill").name(), THREE_AXIS);
    let (mut own, mut generic_ones) = (Vec::new(), Vec::new());
    for entry in std::fs::read_dir(&dir).expect("lists").map(|e| e.expect("an entry").path()) {
        // Not a mill: `check` refuses it before any picture.
        let Some(m) = entry.to_str().filter(|p| p.ends_with(".mch")).and_then(|p| read_machine(p).ok()) else { continue };
        let rig = generic::rig(Some(&m), None, false, BOX, Ok(&dir)).unwrap_or_else(|why| panic!("{}: {why}", m.name));
        assert!(rig.faces_at(Point3::ZERO).is_ok_and(|f| !f.is_empty()), "{}", m.name);
        match rig.place() {
            Place::Assumed => own.push(m.name),
            Place::Generic(why) => generic_ones.push(format!("{}: {why}", m.name)),
            Place::Stated => panic!("{}: no position is stated", m.name),
        }
    }
    println!("own model: {own:?}\ngeneric in its place: {generic_ones:#?}");
    assert!(own.iter().any(|n| n == THREE_AXIS), "{own:?}");
}
