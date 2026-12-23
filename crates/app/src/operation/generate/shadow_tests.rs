//! #8351: main's held post, kept on the head's path.

use super::*;
use crate::cl::MoveKind;

fn p(z: f64, r: f64) -> Point3 {
    Point3::new(r, 0.0, z)
}

fn mv(kind: MoveKind, from: Point3, to: Point3) -> crate::cl::Move {
    crate::cl::Move { rotary: None, kind, from, to, feed: (kind != MoveKind::Rapid).then_some(100.0), arc: None, axis: None }
}

fn path(moves: Vec<crate::cl::Move>) -> Toolpath {
    Toolpath { moves, ..Toolpath::default() }
}

/// Main's walk: an approach, a ride up, then the radial retract at Z 40 out through the ring (move 2).
fn main_walk() -> Toolpath {
    path(vec![
        mv(MoveKind::Rapid, p(48.0, 10.85), p(-16.0, 10.85)),
        mv(MoveKind::Feed, p(-16.0, 10.85), p(40.0, 8.8)),
        mv(MoveKind::Rapid, p(40.0, 8.8), p(40.0, 10.85)),
    ])
}

/// The head's walk: an axial rapid at r 10.85 (move 0) passing the retract's outer end, the radial
/// rapid in at Z 40 (move 1), the ride down, the axial retract (move 3).
fn head_walk() -> Toolpath {
    path(vec![
        mv(MoveKind::Rapid, p(48.0, 10.85), p(40.0, 10.85)),
        mv(MoveKind::Rapid, p(40.0, 10.85), p(40.0, 8.8)),
        mv(MoveKind::Feed, p(40.0, 8.8), p(-16.0, 10.85)),
        mv(MoveKind::Rapid, p(-16.0, 10.85), p(48.0, 10.85)),
    ])
}

#[test]
fn main_s_rapid_in_stock_lands_on_the_head_s_rapid_that_retraces_it() {
    let mut warns = Vec::new();
    let main = vec![Warning::RapidInStock { at: 2 }, Warning::RapidInStock { at: 2 }];
    held_as_main(OpType::TaperTurning, &head_walk(), &mut warns, &main_walk(), main).expect("held, not refused");
    // Move 3 runs through the retract's outer end too, but only move 1 covers all of it.
    assert_eq!(warns, vec![Warning::RapidInStock { at: 1 }]);
}

#[test]
fn a_head_already_held_takes_nothing_of_main_s() {
    let mut warns = vec![Warning::Gouge { at: 2 }];
    held_as_main(OpType::TaperTurning, &head_walk(), &mut warns, &main_walk(), vec![Warning::RapidInStock { at: 2 }]).expect("held");
    assert_eq!(warns, vec![Warning::Gouge { at: 2 }]);
}

#[test]
fn main_s_other_held_kind_refuses_the_head_by_name() {
    let mut warns = Vec::new();
    let e = held_as_main(OpType::TaperTurning, &head_walk(), &mut warns, &main_walk(), vec![Warning::Gouge { at: 1 }]).expect_err("main holds the post");
    let text = e.to_string();
    assert!(text.contains("the same ride walked away from the chuck is held") && text.contains(&Warning::Gouge { at: 1 }.to_string()), "{text}");
}

#[test]
fn main_s_advisory_holds_nothing() {
    let mut warns = Vec::new();
    held_as_main(OpType::TaperTurning, &head_walk(), &mut warns, &main_walk(), vec![Warning::GrooveThreadPattern { at: 1 }]).expect("posts");
    assert!(warns.is_empty(), "{warns:?}");
}

#[test]
fn main_s_opening_rapid_is_the_head_s_opening_rapid() {
    let mut warns = Vec::new();
    held_as_main(OpType::TaperTurning, &head_walk(), &mut warns, &main_walk(), vec![Warning::RapidInStock { at: 0 }]).expect("held");
    // Move 3 retraces main's approach exactly; the head's own opening rapid takes its place.
    assert_eq!(warns, vec![Warning::RapidInStock { at: 0 }]);
}
