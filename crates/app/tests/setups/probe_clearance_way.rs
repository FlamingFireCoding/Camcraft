//! #8908: the way that the setup probe really goes at its clearance. A post that
//! goes down where the operation before the probe ended, and then across, is held
//! when that way is in the simulated stock and the Z stroke has no room over it. A
//! way that is clear posts the block that it posted before. So does Haas, which
//! goes across at the top of the machine, and Tormach PathPilot, whose tool change
//! goes to a position that the program does not state.
//! Gate map: covers app::operation::job, app::rest::standing_stock and app::posting.
//! Provenance: our own blocks, our own numbers.

use super::*;

/// Setup1: a block of 80 x 80 x 316 and a hole at (`hole_x`, 0) in its top. Setup2,
/// in the same hold: its own block of 60 x 90 x 290 from X-50 to X10, and the probe
/// at (-20, 0). The stock stands to 316 at X > 10. The stroke of the machine ends
/// at 336.55, so 25 over that stock is past it.
fn beside_a_high_side(hole_x: f64, machine: bool) -> (World, History) {
    beside_a_side_over(290.0, hole_x, machine)
}

/// The same, with a block of the probe that is `own` high.
fn beside_a_side_over(own: f64, hole_x: f64, machine: bool) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    block(&world, &mut h, "Setup1", [80.0, 80.0, 316.0]);
    add_tool(&world, &mut h, "DR-0400");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(hole_x, 0.0), 316.0, 314.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let at = camcraft_app::schema::Location { pos: Point3::new(-20.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 90.0, dz: own }, at).expect("its own block"));
    if machine {
        let text = camcraft_app::posting::builtin_machine_text(LOW_CEILING).expect("the machine");
        let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
        m.spindle_max = None; // the drill of Setup1 is faster
        h.execute(&world, LoadMachine::new(&world, "low.mch".into(), Some(m)).expect("mounts"));
    }
    (world, h)
}

fn post_with(world: &World, post: &str) -> Result<String, String> {
    let file = std::env::temp_dir().join(format!("camcraft-8908-way-{}-{post}.nc", std::process::id()));
    let out = posting::post_script(world, &file, builtin_post_text(post).expect("the post")).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&file);
    out.map(|p| p.program)
}

/// The hole before the probe is at the probe point, so the probe never goes over
/// the high side. The clearance of 315 is under that side, and it posts as before.
#[test]
fn a_way_that_is_clear_posts_the_block_of_before() {
    let (world, mut h) = beside_a_high_side(-20.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 315.0)));
    assert_eq!(posted_way(&world), ["G00 G43 H01 Z315.", "G00 X-20. Y0. Z315."]);
}

/// The hole before the probe is over the high side, so the probe goes down into
/// that side, 1 mm deep. There is no stroke for 25 over it: the program is held by
/// name, on each post that goes this way. A clearance of the user in the stroke
/// posts.
#[test]
fn a_way_in_the_stock_with_no_room_over_it_is_held_by_name() {
    let (world, mut h) = beside_a_high_side(30.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 315.0)), "no room: the clearance of before");
    let reason = "ProbeWCS1: the probe goes down to Z315.000 where Drill1 ends and across to its point, and the stock on that way stands to Z316.000 - the Z stroke ends at 336.550: set its clearance over that stock and in the stroke";
    for post in DOWN_THEN_ACROSS {
        let why = post_with(&world, post).expect_err("the way is in the stock");
        assert!(why.contains(reason), "{post}: {why}");
    }
    clearance(&world, &mut h, 330.0);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 330.0)));
    assert_eq!(posted_way(&world), ["G00 G43 H01 Z330.", "G00 X-20. Y0. Z330."]);
}

/// The posts that go down to the clearance where the operation before the probe
/// ended, and then across.
const DOWN_THEN_ACROSS: [&str; 6] = ["Fanuc", "Doosan DNM", "Siemens 840D", "Mazak", "Mach4", "LinuxCNC"];

/// What `post` writes from the start of the setup of the probe to its first touch,
/// with no comment and no block number.
fn approach(world: &World, post: &str) -> Vec<String> {
    let text = post_with(world, post).unwrap_or_else(|e| panic!("{post}: {e}"));
    let at = text.to_uppercase().find("SETUP: SETUP2").unwrap_or_else(|| panic!("{post}: no second setup"));
    let lines = text[at..].lines().skip(1).take_while(|l| !l.contains("G31") && !l.contains("G38") && !l.contains("MEAS"));
    let code = lines.filter(|l| !l.starts_with('(') && !l.starts_with(';')).map(|l| l.split(" (").next().unwrap_or(l));
    code.map(|l| l.split(' ').filter(|w| !(w.starts_with('N') && w[1..].chars().all(|c| c.is_ascii_digit()))).collect::<Vec<_>>().join(" ")).collect()
}

/// Whether the line states an X or a Y, or goes to a stored position in each axis.
fn moves_x_or_y(line: &str) -> bool {
    let word = |w: &str| (w.starts_with('X') || w.starts_with('Y')) && w[1..].starts_with(|c: char| c.is_ascii_digit() || c == '-');
    line.split(' ').any(word) || (line.split(' ').any(|w| w == "G28" || w == "G30") && !line.contains('Z'))
}

/// What `way::held` judges is the motion that each post really writes. Six posts
/// state the clearance with no X and Y first, and nothing before it moves X or Y:
/// down where the operation before the probe ended. Then they go across. Tormach
/// PathPilot goes to a stored position at its tool change, so its start is not
/// known. Haas states X and Y first, at the top of the machine.
#[test]
fn each_post_goes_the_way_that_it_is_judged_by() {
    let (world, mut h) = beside_a_high_side(30.0, true);
    clearance(&world, &mut h, 330.0);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 330.0)));
    let mut bad = Vec::new();
    for post in DOWN_THEN_ACROSS {
        let way = approach(&world, post);
        let down = way.iter().position(|l| l.contains("Z330"));
        let ok = down.is_some_and(|at| !way[..=at].iter().any(|l| moves_x_or_y(l)) && way[at + 1..].iter().all(|l| l.contains("X-20")) && at + 1 < way.len());
        if !ok {
            bad.push(format!("{post}: {way:?}"));
        }
    }
    let tormach = approach(&world, "Tormach PathPilot");
    if !tormach.iter().take_while(|l| !l.contains("Z330")).any(|l| l == "G30") {
        bad.push(format!("Tormach PathPilot: {tormach:?}"));
    }
    let haas = approach(&world, "Haas");
    if !haas.ends_with(&["G53 G0 Z0.".to_owned(), "G0 X-20. Y0.".to_owned(), "G0 X-20. Y0. Z330.".to_owned()]) {
        bad.push(format!("Haas: {haas:?}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Haas goes across at the top of the machine and down at the probe point. The
/// stock beside the probe point is not on that way: the same job posts on it as it
/// did, with the block of before. So it does on Tormach PathPilot, where nothing
/// proves where the probe starts.
#[test]
fn a_post_that_is_not_known_to_go_this_way_is_not_held() {
    let (world, mut h) = beside_a_high_side(30.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 315.0)));
    let text = post_with(&world, "Haas").expect("Haas posts");
    let probe = text.split("(OPERATION: ProbeWCS1").nth(1).expect("the probe is posted");
    let rapids: Vec<&str> = probe.lines().filter(|l| l.contains("G0 ")).take(3).collect();
    assert_eq!(rapids, ["G53 G0 Z0.", "G0 X-20. Y0.", "G0 X-20. Y0. Z315."]);
    assert!(post_with(&world, "Tormach PathPilot").expect("Tormach posts").contains("G0 Z315\n"));
}

/// With no machine there is room, so the probe goes 25 over the high side.
#[test]
fn with_room_the_probe_goes_over_the_stock_beside_its_way() {
    for hole_x in [-20.0, 30.0] {
        let (world, mut h) = beside_a_high_side(hole_x, false);
        assert_eq!(path_of(&world, &mut h), Ok((290.0, 316.0 + OVER)), "hole at {hole_x}");
        assert_eq!(posted_way(&world), ["G00 G43 H01 Z341.", "G00 X-20. Y0. Z341."]);
    }
}

/// A path from before #8908 has the clearance of 315, and it is not stale. With
/// room over the stock, the post that goes this way says to generate it again.
#[test]
fn a_path_of_before_in_the_stock_on_its_way_is_held_until_it_is_generated_again() {
    let (world, mut h) = beside_a_high_side(30.0, true);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 315.0)));
    // A machine with more stroke: the path keeps its clearance and its stamp.
    let text = camcraft_app::posting::builtin_machine_text(LOW_CEILING).expect("the machine");
    let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
    m.spindle_max = None;
    for z in m.axes.iter_mut().filter(|a| a.name == "Z") {
        (z.travel, z.stroke) = (Some((-400.0, 400.0)), None);
    }
    h.execute(&world, LoadMachine::new(&world, "high.mch".into(), Some(m)).expect("mounts"));
    assert_eq!(status(&world, "ProbeWCS1"), OpStatus::Ok);
    let why = post_with(&world, "Fanuc").expect_err("the way is in the stock");
    assert!(why.contains("the stock on that way stands to Z316.000 - generate ProbeWCS1 again and it goes 25 over the stock"), "{why}");
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 341.0)));
    assert_eq!(posted_way(&world), ["G00 G43 H01 Z341.", "G00 X-20. Y0. Z341."]);
}

/// The stylus of the probe is 2 wide to each side, and a column of the simulation
/// counts where the body goes over its middle. The high side starts at X10. From a
/// hole at X7.5 the stylus starts 0.5 beside it and goes away from it: posted, with
/// the block of before. The shank is 10 wide to each side, but it is 30 over the
/// tip, and so over the side.
#[test]
fn the_stylus_of_the_probe_is_no_wider_than_it_is() {
    let (world, mut h) = beside_a_high_side(7.5, true);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 315.0)));
    assert_eq!(posted_way(&world), ["G00 G43 H01 Z315.", "G00 X-20. Y0. Z315."]);
}

/// A block of the probe that is 250 high puts its shank, 30 over the tip at 275,
/// under the top of the high side. The shank is 10 wide to each side. From a hole
/// at X7.5 it goes into that side, though the stylus is beside it: held. From
/// X-0.5 it starts 0.5 beside the side: posted.
#[test]
fn the_shank_of_the_probe_counts_at_its_own_height() {
    let (world, mut h) = beside_a_side_over(250.0, 7.5, true);
    assert_eq!(path_of(&world, &mut h), Ok((250.0, 275.0)));
    let why = post_with(&world, "Fanuc").expect_err("the shank is in the side");
    assert!(why.contains("goes down to Z275.000 where Drill1 ends") && why.contains("the stock on that way stands to Z316.000"), "{why}");
    let (world, mut h) = beside_a_side_over(250.0, -0.5, true);
    assert_eq!(path_of(&world, &mut h), Ok((250.0, 275.0)));
    assert_eq!(posted_way(&world), ["G00 G43 H01 Z275.", "G00 X-20. Y0. Z275."]);
}

/// A program that is written as one file for each machine is judged for each of
/// its posts too: here the Fanuc file of the first two setups.
#[test]
fn a_program_over_two_machines_is_judged_on_the_post_of_each() {
    use camcraft_app::commands::{SetSetupMachine, SetSetupPost};
    let (world, mut h) = beside_a_high_side(30.0, true);
    next(&world, &mut h, "Setup2", "Setup3", Some(StockSource::Own));
    block(&world, &mut h, "Setup3", [40.0, 40.0, 15.0]);
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(0.0, 0.0), 15.0, 13.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill3", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill3").expect("generates"));
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup3", "Haas Mini Mill").expect("its own machine"));
    h.execute(&world, SetSetupPost::new(&world, "Setup3", Some(camcraft_app::post_source::PostRef::Named("Haas".into()))).expect("its own post"));
    for setup in ["Setup1", "Setup2"] {
        h.execute(&world, SetSetupPost::new(&world, setup, Some(camcraft_app::post_source::PostRef::Named("Fanuc".into()))).expect("Fanuc"));
    }
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 315.0)));
    let file = std::env::temp_dir().join(format!("camcraft-8908-mounts-{}.nc", std::process::id()));
    let why = posting::post_mounts(&world, &file).map(|files| files.len()).expect_err("the way is in the stock");
    assert!(why.contains("ProbeWCS1: the probe goes down to Z315.000 where Drill1 ends"), "{why}");
}
