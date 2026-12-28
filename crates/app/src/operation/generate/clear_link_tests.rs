//! #8650: when a second plan is made ([`crossed_arcs`]) and when it is
//! taken ([`better`]), each condition alone, on made-up paths: a level at
//! Z -2 with an arc pass, a dive and the link from it to the pass start.

use super::*;
use crate::cl::PathBuilder;
use crate::tools::catalog;

const Z: f64 = -2.0;

fn tool(d: f64) -> Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog end mill");
    (t.kind, t.diameter, t.corner_r) = (ToolKind::EndMill, d, 0.0);
    t
}

fn at(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// Dive at `dive`, link to (0, 0), the half circle to (10, 0) that bows to
/// Y 5, then back along Y 0 on a straight feed. Move 1 is the dive, move 2
/// the link and move 3 the arc.
fn level(dive: (f64, f64)) -> Toolpath {
    let mut b = PathBuilder::new(at(dive.0, dive.1, 5.0));
    b.push(MoveKind::Rapid, at(dive.0, dive.1, 1.0), None);
    b.push(MoveKind::Plunge, at(dive.0, dive.1, Z), Some(100.0));
    b.push(MoveKind::Feed, at(0.0, 0.0, Z), Some(500.0));
    b.push_arc(MoveKind::Feed, at(10.0, 0.0, Z), Some(500.0), Point2::new(5.0, 0.0), false);
    b.push(MoveKind::Feed, at(0.0, 0.0, Z), Some(500.0));
    b.push(MoveKind::Rapid, at(0.0, 0.0, 5.0), None);
    b.finish()
}

fn crossing(a: usize, b: usize) -> Warning {
    Warning::Crossing { moves: [a, b] }
}

#[test]
fn a_link_across_an_arc_gives_the_arcs_of_its_plane() {
    let mut path = level((3.0, 1.0));
    let mut below = level((3.0, 1.0));
    for m in &mut below.moves {
        m.from.z -= 1.0;
        m.to.z -= 1.0;
    }
    let arc = path.moves[3];
    assert!(arc.arc.is_some() && path.moves[2].arc.is_none());
    path.moves.extend(below.moves);
    assert_eq!(crossed_arcs(&path, &[crossing(2, 3)]), Some(vec![arc]), "the arc of that plane only");
    assert_eq!(crossed_arcs(&path, &[crossing(3, 2)]), Some(vec![arc]), "in either order");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 3), Warning::EntryStandIn { at: 1, entries: 1 }]), Some(vec![arc]), "a finding that does not hold is not in the way");
}

#[test]
fn a_path_that_posts_or_is_held_for_more_is_not_planned_again() {
    let path = level((3.0, 1.0));
    assert_eq!(crossed_arcs(&path, &[]), None, "the post takes it");
    assert_eq!(crossed_arcs(&path, &[Warning::EntryStandIn { at: 1, entries: 1 }]), None, "a finding that does not hold");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 3), Warning::Gouge { at: 3 }]), None, "held for a gouge too");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 4)]), None, "two straight feeds");
    assert_eq!(crossed_arcs(&path, &[crossing(1, 3)]), None, "a dive is no link");
    assert_eq!(crossed_arcs(&path, &[crossing(2, 99)]), None, "no such move");
}

/// [`better`] for the held path of `dive` against `second`.
fn takes(second: Toolpath, warns: Vec<Warning>) -> bool {
    better(&(level((3.0, 1.0)), vec![crossing(2, 3), Warning::EntryStandIn { at: 1, entries: 1 }]), &(second, warns), &tool(6.0))
}

#[test]
fn a_clean_second_path_over_the_same_stock_is_taken() {
    assert!(takes(level((1.0, 0.0)), Vec::new()));
    assert!(takes(level((1.0, 0.0)), vec![Warning::EntryStandIn { at: 1, entries: 1 }]), "a finding that the first path has too");
}

#[test]
fn a_second_path_that_is_held_or_says_more_is_not_taken() {
    let good = || level((1.0, 0.0));
    assert!(!takes(good(), vec![crossing(2, 3)]), "it is held for the same fault");
    assert!(!takes(good(), vec![Warning::EntryStandIn { at: 1, entries: 1 }, Warning::EntryStandIn { at: 9, entries: 1 }]), "one more finding of a kind");
    assert!(!takes(good(), vec![Warning::PlungeIntoStock { at: 1 }]), "a new kind of finding");
    let mut noted = good();
    noted.notes.push("entry: a second dive".into());
    assert!(!takes(noted, Vec::new()), "a new note");
    assert!(!takes(Toolpath::default(), Vec::new()), "no path");
}

#[test]
fn a_note_at_another_spot_is_no_new_note() {
    let with = |x: f64, notes: &[&str]| {
        let mut p = level((x, 0.0));
        p.notes.extend(notes.iter().map(|n| (*n).to_owned()));
        p
    };
    let first = (with(3.0, &["entry: blocked - axial dive at (18.500, -4.000) (once)", "level Z 3.000: 2 lifts"]), vec![crossing(2, 3)]);
    let takes = |notes: &[&str]| better(&first, &(with(1.0, notes), Vec::new()), &tool(6.0));
    assert!(takes(&["entry: blocked - axial dive at (18.000, 4.215) (once)", "level Z 3.000: 2 lifts"]));
    assert!(takes(&["level Z 3.000: 2 lifts"]), "one note less");
    assert!(!takes(&["entry: blocked - axial dive at (18.000, 4.215) (twice)"]), "another word");
    assert!(!takes(&["level Z 3.000: 3 lifts"]), "another number that is no place");
    assert!(!takes(&["entry: blocked - axial dive at (1.0, 2.0) (once)", "entry: blocked - axial dive at (3.0, 4.0) (once)"]), "one more dive");
}

#[test]
fn a_second_path_that_cuts_deeper_or_leaves_more_is_not_taken() {
    // A dive outside the cover of the passes, 0.3 mm of new kerf.
    assert!(!takes(level((-0.3, 0.0)), Vec::new()), "stock that the first path leaves is cut");
    let mut deep = level((1.0, 0.0));
    deep.moves[1].to.z -= 0.05;
    assert!(!takes(deep, Vec::new()), "the dive goes 0.05 deeper");
    let mut short = level((1.0, 0.0));
    short.moves.remove(3);
    assert!(!takes(short, Vec::new()), "the arc pass is not cut");
}

#[test]
fn a_ball_nose_is_compared_with_its_own_shape() {
    let mut ball = tool(6.0);
    ball.kind = ToolKind::BallNose;
    let (off, on) = (level((3.0, 1.0)), level((1.0, 0.0)));
    assert!(same_stock(&off, &on, &tool(6.0)), "a flat tool's link lies in the kerf of the passes");
    assert!(!same_stock(&off, &on, &ball), "a ball's link cuts a groove of its own");
    assert!(same_stock(&level((3.0, 0.0)), &on, &ball));
}

#[test]
fn a_wall_that_moves_less_than_the_tolerance_is_the_same_stock() {
    let on = level((0.0, 0.0));
    for (x, same) in [(-0.005, true), (-0.009, true), (-0.03, false), (-0.1, false)] {
        assert_eq!(same_stock(&on, &level((x, 0.0)), &tool(6.0)), same, "deeper into the wall by {x}");
        assert_eq!(same_stock(&level((x, 0.0)), &on, &tool(6.0)), same, "less off the wall by {x}");
    }
}
