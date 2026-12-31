//! A B table that stands while the head tilts on A (#10156): a post that writes A alone never turns it, so a clamp
//! beside it is where it was drawn on the whole path, also past A 90, where the letters say B 180.
//! Provenance: the rows of the issue; the machines of the parent module.

use super::*;
use crate::schema::PostRef;

/// Steel on the shank, 15 mm from the tip, with the head at `a` and the table at zero.
fn on_the_shank(a: f64) -> FixtureBox {
    on_the_tool(15.0, a, 0.0)
}

/// `steel` moved along X, out of the plane that the head turns in.
fn aside(mut steel: FixtureBox, by: f64) -> FixtureBox {
    (steel.min.x, steel.max.x) = (steel.min.x + by, steel.max.x + by);
    steel
}

/// The moves that strike steel that stands still, for a post that writes A alone.
fn struck_a_alone(m: &Machine, path: &Toolpath, steel: FixtureBox) -> Vec<usize> {
    struck_as(m, path, steel, (true, 3.0), false)
}

/// The rows of the issue on the law alone: a pose that is held at A 120, a turn from A 120 to A 110, and the same
/// rows on this side of A 90. The clamp 20 mm to the side is clear.
#[test]
fn a_clamp_beside_a_standing_table_is_struck_on_each_side_of_a_90() {
    let m = endless_b_table();
    for kind in KINDS {
        for (from, to) in [(60.0, 60.0), (120.0, 120.0), (120.0, 110.0), (60.0, 50.0), (-120.0, -120.0), (170.0, 160.0)] {
            let path = swing(kind, &[[from, 0.0], [to, 0.0]]);
            let hits = struck_a_alone(&m, &path, on_the_shank(from));
            assert_eq!(hits, vec![0, 1], "{kind:?} A{from} to A{to}");
            assert_eq!(struck_a_alone(&m, &path, on_the_shank(to)).last(), Some(&1), "{kind:?} A{from} to A{to}: at the end");
            assert_eq!(struck_a_alone(&m, &path, aside(on_the_shank(from), 20.0)), Vec::<usize>::new(), "{kind:?} A{from} to A{to}: 20 mm away");
        }
    }
}

/// A script as a user saved it before #9901: it does not ask whether the head makes the tilt.
fn saved_before_9901(post: &str) -> String {
    let text = crate::posting::builtin_post_text(post).expect("built in");
    format!("{text}\nfunction headTilt() {{ return \"\"; }}\nfunction turnUnstated() {{ return \"\"; }}\n")
}

#[path = "fixture_table_stands_random_tests.rs"]
mod random;

/// The job of the issue in a world: `path` with a clamp of the document that stands still, on machine `m`.
fn job(post: &str, m: &Machine, path: Toolpath, steel: FixtureBox) -> flecs_ecs::prelude::World {
    use crate::commands::{CreateSetup, GenerateOperation, ImportModel, SelectPost, SetFixtureFixed, SetSetupNoseToAxis, SetSetupWcsFromPivot, TagFixture};
    let (world, mut h, _) = seam_world();
    machine::set(&world, "m.mch", Some(m));
    h.execute(&world, SelectPost::new(&world, PostRef::Named(post.into())).expect("post"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    h.execute(&world, SetSetupWcsFromPivot::new(&world, "Setup1", Some([0.0; 3])).expect("pivot"));
    h.execute(&world, SetSetupNoseToAxis::new(&world, "Setup1", Some(400.0)).expect("nose"));
    h.execute(&world, ImportModel::from_mesh("clamp", crate::geometry::cube(steel.min, steel.max)));
    h.execute(&world, TagFixture::new(&world, "clamp", None).expect("a fixture"));
    h.execute(&world, SetFixtureFixed::new(&world, "clamp", true).expect("stands still"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    e.entity_view(&world).set(crate::schema::Toolpath::new(path, Vec::new()));
    world
}

/// The second line behind the refusal of #9901: a saved script writes these programs, so the gate itself has to hold
/// them, by the name of the clamp. The clamp 20 mm to the side: the same script posts, with A words and no B.
#[test]
fn a_saved_script_that_writes_a_alone_is_held_for_the_clamp() {
    for (post, kind) in ["Haas", "Tormach PathPilot"].into_iter().flat_map(|p| KINDS.map(|k| (p, k))) {
        for (from, to) in [(60.0, 60.0), (120.0, 120.0), (120.0, 110.0)] {
            let posted = |by: f64, script: &str| {
                let world = job(post, &endless_b_table(), swing(kind, &[[from, 0.0], [to, 0.0]]), aside(on_the_shank(from), by));
                let dir = tempfile::tempdir().expect("a folder");
                crate::posting::post_script(&world, &dir.path().join("post.nc"), script).map(|p| p.program)
            };
            let what = format!("{post} {kind:?} A{from} to A{to}");
            let why = posted(0.0, &saved_before_9901(post)).expect_err(&what);
            assert!(why.contains("at move 1 strikes a fixture (clamp)"), "{what}: {why}");
            let program = posted(20.0, &saved_before_9901(post)).unwrap_or_else(|why| panic!("{what}, 20 mm away: {why}"));
            assert!(program.contains(&format!("G0 A{from}")), "{what}: {program}");
            let words = program.lines().filter(|l| !l.starts_with('(')).flat_map(str::split_whitespace);
            assert!(!words.into_iter().any(|w| w.starts_with('B')), "{what}: {program}");
            // The first line: the script of today refuses the tilt itself.
            let why = posted(20.0, crate::posting::builtin_post_text(post).expect("built in")).expect_err(&what);
            assert!(why.contains("has its A axis in the head"), "{what}: {why}");
        }
    }
}

/// After the last move the program sends Z home with the head still at A 120. The clamp is 30 mm over the shank there:
/// no move of the path comes near it. At A 60 the gate has always read this way.
#[test]
fn a_clamp_over_the_way_out_is_struck_past_a_90_too() {
    for (post, a) in ["Haas", "Tormach PathPilot"].into_iter().flat_map(|p| [60.0, 120.0].map(|a| (p, a))) {
        let posted = |by: f64| {
            let mut steel = aside(on_the_shank(a), by);
            (steel.min.z, steel.max.z) = (steel.min.z + 30.0, steel.max.z + 30.0);
            assert_eq!(struck_a_alone(&endless_b_table(), &swing(MoveKind::Rapid, &[[a, 0.0], [a, 0.0]]), steel), Vec::<usize>::new());
            let world = job(post, &endless_b_table(), swing(MoveKind::Rapid, &[[a, 0.0], [a, 0.0]]), steel);
            let dir = tempfile::tempdir().expect("a folder");
            crate::posting::post_script(&world, &dir.path().join("post.nc"), &saved_before_9901(post)).map(|p| p.program)
        };
        let why = posted(0.0).expect_err("the way out");
        let angle = format!("with the head still at {a:.1} degrees");
        assert!(why.contains("the Z retract after move 1") && why.contains(&angle) && why.contains("strikes a fixture"), "{post} A{a}: {why}");
        // The first rapid can be under the top of this clamp: that is a finding of its own.
        let beside = posted(60.0).err().unwrap_or_default();
        assert!(!beside.contains("the Z retract"), "{post} A{a}, 60 mm to the side: {beside}");
    }
}

/// From A 60 to A 120 the head goes over A 90. The letters turn B from 0 to 180 there, and nothing on the machine
/// does: a clamp on the way of the letters stays clear, and one on the way of A is struck.
#[test]
fn a_clamp_on_the_way_of_the_letters_alone_stays_clear() {
    let m = endless_b_table();
    let path = swing(MoveKind::Rapid, &[[60.0, 0.0], [120.0, 0.0]]);
    assert_eq!(struck_a_alone(&m, &path, on_the_tool(28.0, 60.0, 90.0)), Vec::<usize>::new(), "at B 90");
    assert_eq!(struck_a_alone(&m, &path, on_the_shank(90.0)), vec![1], "at A 90");
}

/// A lean off the YZ plane needs a B word. A post that writes A alone refuses it by name, so there is no program with
/// a standing table to read: the reading stays at the joints. So does each pose where the post writes the joints.
#[test]
fn a_pose_that_a_alone_does_not_reach_keeps_the_reading_by_the_joints() {
    let m = endless_b_table();
    for (pose, joints) in [([30.0, 40.0], false), ([30.0, 40.0], true), ([120.0, 0.0], true)] {
        let path = swing(MoveKind::Rapid, &[pose, pose]);
        let hits = struck_as(&m, &path, on_the_tool(15.0, pose[0], pose[1]), (true, 3.0), joints);
        assert_eq!(hits, Vec::<usize>::new(), "{pose:?}, joints: {joints}");
    }
}

/// An operation with a line of its own about Y, and the tool from below at A 180. About that line the pose is a half
/// turn of the part, but this table stands: the clamp is under the tip.
#[test]
fn a_standing_table_does_not_turn_the_clamp_about_the_line_of_the_operation() {
    let (world, _h, _) = seam_world();
    machine::set(&world, "m.mch", Some(&endless_b_table()));
    let op = crate::model::operation_of(&world, &crate::model::find_by_name(&world, "OP").expect("op")).expect("operation");
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 10.0, holder_radius: 3.0, holder_len: 20.0 };
    let steel = [on_the_shank(180.0)];
    let axis = Some(crate::verify::RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [0.0, 1.0, 0.0] });
    for kind in KINDS {
        let path = swing(kind, &[[0.0, 180.0], [0.0, 180.0]]);
        let wh = Workholding { a_turn_short: false, turning: &[], fixed: &steel, axis, chain: None };
        let (hits, _) = swept_hits(&world, &op, &path, (&tool, &HolderStack::cylinder(&tool)), &wh, (None, &[], 0.0), false).expect("judged");
        assert_eq!(crate::fixture_struck::warned_moves(&hits), vec![0, 1], "{kind:?}");
    }
}
