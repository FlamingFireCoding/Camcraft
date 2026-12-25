//! #8881 on a made-up area: an arc along the edge of a 10 x 10 square that
//! bows out of it stays chords, one that bows in keeps its arc, and a
//! radial leave is room the arc may spend. A module of `ring_arc_hold`.
//! Provenance: our own fixtures; no vendor material consulted.

use super::{ARC_AREA_SLACK, hold_in_area, outside};
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::Seg;

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn square() -> Region {
    Region::new(vec![Loop::new(vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)]).unwrap()]).unwrap()
}

/// The circle through (2, 0) and (8, 0) whose bow off the edge y = 0 is
/// `sag` (down out of the square when `out`), and its middle vertex.
fn bow(sag: f64, out: bool) -> (Point2, Point2) {
    let r = (9.0 + sag * sag) / (2.0 * sag);
    if out { (pt(5.0, r - sag), pt(5.0, -sag)) } else { (pt(5.0, sag - r), pt(5.0, sag)) }
}

#[test]
fn an_arc_that_bows_out_of_the_area_reads_its_gap() {
    let (c, _) = bow(0.004, true);
    // Counter-clockwise from (2, 0) to (8, 0) about a centre above: the bow dips under y = 0.
    let gap = outside(&square(), pt(2.0, 0.0), c, true, pt(8.0, 0.0), 0.01);
    assert!((gap - 0.004).abs() < 2e-5, "gap {gap}");
    let (c, _) = bow(0.004, false);
    let gap = outside(&square(), pt(2.0, 0.0), c, false, pt(8.0, 0.0), 0.01);
    assert!(gap <= 2e-5, "an arc bowing into the area read {gap}");
}

#[test]
fn an_arc_out_of_the_area_stays_chords_unless_the_leave_covers_it() {
    let pass = [pt(2.0, 0.0), pt(5.0, 0.0), pt(8.0, 0.0)];
    let mut held = 0;
    let (c, _) = bow(0.004, true);
    let arc = vec![Seg::Arc { center: c, ccw: true, to: pt(8.0, 0.0) }];
    assert_eq!(hold_in_area(&square(), 0.0, &pass, arc.clone(), &mut held), vec![Seg::Line(pass[1..].to_vec())]);
    assert_eq!(hold_in_area(&square(), 0.005, &pass, arc.clone(), &mut held), arc);
    let (c, _) = bow(ARC_AREA_SLACK * 0.5, true);
    let small = vec![Seg::Arc { center: c, ccw: true, to: pt(8.0, 0.0) }];
    assert_eq!(hold_in_area(&square(), 0.0, &pass, small.clone(), &mut held), small);
    assert_eq!(held, 1, "only the arc out of the area at leave 0 is counted");
}

#[test]
fn lines_before_a_held_arc_keep_the_run_aligned() {
    let pass = [pt(1.0, 1.0), pt(2.0, 0.0), pt(5.0, 0.0), pt(8.0, 0.0), pt(9.0, 1.0)];
    let (c, _) = bow(0.004, true);
    let segs = vec![Seg::Line(vec![pass[1]]), Seg::Arc { center: c, ccw: true, to: pass[3] }, Seg::Line(vec![pass[4]])];
    let want = vec![Seg::Line(vec![pass[1]]), Seg::Line(vec![pass[2], pass[3]]), Seg::Line(vec![pass[4]])];
    assert_eq!(hold_in_area(&square(), 0.0, &pass, segs, &mut 0), want);
}
