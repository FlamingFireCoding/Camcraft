//! Unit pins for the Reach law on arcs (#8172): the law reads an arc's
//! chords, which stand up to their sagitta inside the true arc, so it
//! reads them that much wider and the graze holds on the arc itself.
use super::*;
use crate::cl::{Move, MoveKind};

/// A pin 0.01 mm wide, Z 0 to 6, outside the XY arc of radius `big` about
/// the origin at Z 3 (from `from` rad through `sweep`, ccw), its face
/// `3 - e` off the true arc at bearing `at`: the law's verdict for Ø6.
fn pin_by_arc(big: f64, (from, sweep): (f64, f64), at: f64, e: f64) -> (Result<(), GenError>, usize) {
    let (c, s) = (at.cos(), at.sin());
    let turn = |x: f64, y: f64, z: f64| Point3::new(c * x - s * y, s * x + c * y, z);
    let x0 = big + 3.0 - e;
    let p = |i: usize, z: f64| {
        let (x, y) = [(x0, -0.005), (x0 + 0.01, -0.005), (x0 + 0.01, 0.005), (x0, 0.005)][i];
        turn(x, y, z)
    };
    let mut f = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        f.push(Triangle::new(p(i, 0.0), p(j, 0.0), p(j, 6.0)));
        f.push(Triangle::new(p(i, 0.0), p(j, 6.0), p(i, 6.0)));
    }
    f.push(Triangle::new(p(0, 6.0), p(1, 6.0), p(2, 6.0)));
    f.push(Triangle::new(p(0, 6.0), p(2, 6.0), p(3, 6.0)));
    f.push(Triangle::new(p(0, 0.0), p(2, 0.0), p(1, 0.0)));
    f.push(Triangle::new(p(0, 0.0), p(3, 0.0), p(2, 0.0)));
    let to = from + sweep;
    let m = Move::new(MoveKind::Feed, Point3::new(big * from.cos(), big * from.sin(), 3.0), Point3::new(big * to.cos(), big * to.sin(), 3.0), Some(500.0))
        .with_arc(Point2::new(0.0, 0.0), true);
    let n = m.segments3(CHORD).len();
    let path = Toolpath { moves: vec![m], ..Toolpath::default() };
    (undersize_pick_refusal(&path, &[], &[], &f, &[], 3.0, -0.3), n)
}

#[test]
fn a_wall_entered_past_the_graze_beside_the_middle_of_a_chord_is_refused() {
    // One chord of sagitta 0.0019 (R 10, 2.23 deg): the true arc stands
    // 0.0019 nearer the pin than the chord. Entered 0.0035 on the true arc
    // (past the 0.002 graze and the lattice), the chord reads 0.0016: the
    // law reads the chord its sagitta wider and refuses it.
    let half = 0.0195;
    for (e, refused) in [(0.0035, true), (0.003, true), (0.001, false), (0.0, false), (-0.01, false)] {
        let (r, n) = pin_by_arc(10.0, (-half, 2.0 * half), 0.0, e);
        assert_eq!(n, 1, "one chord");
        assert_eq!(r.is_err(), refused, "entered {e}: {r:?}");
    }
}

#[test]
fn a_capped_arc_is_read_its_widest_chords_sagitta_wider() {
    // R 4000 through half a turn needs more chords than the cap: 1024
    // chords of sagitta 0.0047. Entered 0.004 beside the middle of the
    // first chord, the chord reads 0.0007 clear of the radius; the law
    // reads the widest chord's sagitta and refuses it. At 0 (the tool at
    // its radius) it passes.
    let mid = std::f64::consts::PI / 2048.0;
    for (e, refused) in [(0.004, true), (0.0035, true), (0.0, false), (-0.01, false)] {
        let (r, n) = pin_by_arc(4000.0, (0.0, std::f64::consts::PI), mid, e);
        assert_eq!(n, crate::cl::MAX_ARC_CHORDS, "capped");
        assert_eq!(r.is_err(), refused, "entered {e}: {r:?}");
    }
}

#[test]
fn a_line_is_read_at_the_graze_and_an_arc_below_the_cap_at_its_chord() {
    let line = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(5.0, 0.0, 0.0), None);
    assert_eq!(sagitta(&line, &line.segments3(CHORD)), 0.0);
    let arc = Move::new(MoveKind::Feed, Point3::new(10.0, 0.0, 0.0), Point3::new(0.0, 10.0, 0.0), None).with_arc(Point2::new(0.0, 0.0), true);
    assert_eq!(sagitta(&arc, &arc.segments3(CHORD)), CHORD);
}
