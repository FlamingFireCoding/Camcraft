//! #8908: the height that each post states for the setup probe. The path starts
//! over all the stock of its setup, and each of the eight posts that write this
//! probe goes down to that height and across at it: none states a lower Z first.
//! Haas goes across at the top of the machine, but not on a machine that states no
//! safe retract: there it goes down and then across, as Fanuc does.
//! Gate map: covers app::operation::job, app::rest::standing_stock and app::posting.
//! Provenance: our own blocks, our own numbers.

use super::*;

/// Setup1: a block of 80 x 80 x 316 and a hole at (`hole_x`, 0) in its top. Setup2,
/// in the same hold: its own block of 60 x 90 x 290 from X-50 to X10, and the probe
/// at (-20, 0). The stock stands to 316 at X > 10. The stroke of the machine ends
/// at 336.55, so 25 over that stock is past it.
fn beside_a_high_side(hole_x: f64, machine: bool) -> (World, History) {
    beside_a_side([316.0, 290.0], hole_x, machine.then_some(LOW_CEILING))
}

/// The same with a side that is `side` high and a block of the probe that is `own`
/// high, on `machine`.
fn beside_a_side([side, own]: [f64; 2], hole_x: f64, machine: Option<&str>) -> (World, History) {
    let (world, mut h) = two(None, StockSource::Own);
    block(&world, &mut h, "Setup1", [80.0, 80.0, side]);
    add_tool(&world, &mut h, "DR-0400");
    let mut hole = one_hole();
    if let OpParams::Drill { holes, .. } = &mut hole {
        (holes[0].xy, holes[0].entry_z, holes[0].floor_z) = (Point2::new(hole_x, 0.0), side, side - 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, hole).expect("drill"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    let at = camcraft_app::schema::Location { pos: Point3::new(-20.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 90.0, dz: own }, at).expect("its own block"));
    if let Some(name) = machine {
        let text = camcraft_app::posting::builtin_machine_text(name).expect("the machine");
        let mut m = camcraft_app::machine::parse_mch(text).expect("reads");
        m.spindle_max = None; // the drill of Setup1 is faster
        h.execute(&world, LoadMachine::new(&world, "its.mch".into(), Some(m)).expect("mounts"));
    }
    (world, h)
}

fn post_with(world: &World, post: &str) -> Result<String, String> {
    let file = std::env::temp_dir().join(format!("camcraft-8908-way-{}-{post}.nc", std::process::id()));
    let out = posting::post_script(world, &file, builtin_post_text(post).expect("the post")).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&file);
    out.map(|p| p.program)
}

/// The eight posts that write this probe.
const EACH_POST: [&str; 8] = ["Fanuc", "Doosan DNM", "Siemens 840D", "Mazak", "Mach4", "LinuxCNC", "Tormach PathPilot", "Haas"];

/// What `post` writes from the start of the setup of the probe to its first touch,
/// with no comment and no block number.
fn approach(world: &World, post: &str) -> Vec<String> {
    let text = post_with(world, post).unwrap_or_else(|e| panic!("{post}: {e}"));
    let at = text.to_uppercase().find("SETUP: SETUP2").unwrap_or_else(|| panic!("{post}: no second setup"));
    let lines = text[at..].lines().skip(1).take_while(|l| !l.contains("G31") && !l.contains("G38") && !l.contains("MEAS"));
    let code = lines.filter(|l| !l.starts_with('(') && !l.starts_with(';')).map(|l| l.split(" (").next().unwrap_or(l));
    code.map(|l| l.split(' ').filter(|w| !(w.starts_with('N') && w[1..].chars().all(|c| c.is_ascii_digit()))).collect::<Vec<_>>().join(" ")).collect()
}

/// Each Z that the lines state in the work offset: a line that goes to a position
/// of the machine (`G53`, `G28`, `G30`) is the lift to the top, and is left out.
fn stated_z(lines: &[String]) -> Vec<f64> {
    let of_work = lines.iter().filter(|l| !l.split(' ').any(|w| matches!(w, "G53" | "G28" | "G30")));
    of_work.flat_map(|l| l.split(' ')).filter_map(|w| w.strip_prefix('Z')).filter_map(|z| z.parse().ok()).collect()
}

/// With no machine there is room, so the probe goes 25 over the high side, from a
/// hole at the probe point and from one over that side.
#[test]
fn with_room_the_probe_goes_over_the_stock_beside_its_way() {
    for hole_x in [-20.0, 30.0] {
        let (world, mut h) = beside_a_high_side(hole_x, false);
        assert_eq!(path_of(&world, &mut h), Ok((290.0, 316.0 + OVER)), "hole at {hole_x}");
        assert_eq!(posted_way(&world), ["G00 G43 H01 Z341.", "G00 X-20. Y0. Z341."]);
    }
}

/// The clearance of the operation is 315, and its path starts at 341, over the side
/// of 316. Before the first touch, no post states a height under the start of the
/// path: `G43 H.. Z315.` was the first block of Fanuc and Doosan DNM.
#[test]
fn no_post_states_a_height_under_the_start_of_the_path() {
    let (world, mut h) = beside_a_high_side(30.0, false);
    assert_eq!(path_of(&world, &mut h), Ok((290.0, 341.0)));
    let mut bad = Vec::new();
    for post in EACH_POST {
        let way = approach(&world, post);
        let zs = stated_z(&way);
        if zs.is_empty() || zs.iter().any(|z| *z != 341.0) {
            bad.push(format!("{post}: {zs:?} in {way:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Haas goes across at the top of the machine, with no machine and where the
/// machine states its safe retract. On a machine that states none (its Z stroke
/// ends at 100) it goes down to the clearance where the tool is and then across,
/// as Fanuc does.
#[test]
fn haas_goes_down_then_across_on_a_machine_that_states_no_safe_retract() {
    for machine in [false, true] {
        let (world, mut h) = beside_a_high_side(30.0, machine);
        clearance(&world, &mut h, 330.0);
        assert_eq!(path_of(&world, &mut h), Ok((290.0, 330.0)));
        let top = approach(&world, "Haas");
        assert!(top.ends_with(&["G53 G0 Z0.".to_owned(), "G0 X-20. Y0.".to_owned(), "G0 X-20. Y0. Z330.".to_owned()]), "machine {machine}: {top:?}");
    }
    let (world, mut h) = beside_a_side([80.0, 54.0], 30.0, Some("LinuxCNC 3-axis"));
    clearance(&world, &mut h, 90.0);
    assert_eq!(path_of(&world, &mut h), Ok((54.0, 90.0)));
    let down = approach(&world, "Haas");
    assert!(down.ends_with(&["G0 Z90.".to_owned(), "G0 X-20. Y0. Z90.".to_owned()]) && !down.iter().any(|l| l.contains("G53")), "{down:?}");
}
