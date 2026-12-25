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

/// Segments that do not map back onto the pass hold every arc: the pass
/// posts as its own vertices. Each arc here is one the area would keep.
#[test]
fn segments_off_the_pass_post_the_pass_itself() {
    let pass = [pt(2.0, 0.0), pt(5.0, 0.0), pt(8.0, 0.0), pt(9.0, 1.0)];
    let (c, _) = bow(0.004, false);
    let arc = |to: Point2| Seg::Arc { center: c, ccw: false, to };
    let whole = vec![Seg::Line(pass[1..].to_vec())];
    for (what, segs, arcs) in [
        ("an arc that ends off the pass", vec![arc(pt(8.0, 0.5)), arc(pass[2]), Seg::Line(vec![pass[3]])], 2),
        ("a line that leaves the pass", vec![arc(pass[2]), Seg::Line(vec![pt(9.0, 2.0)])], 1),
        ("a walk that stops short", vec![arc(pass[2])], 1),
    ] {
        let mut held = 0;
        assert_eq!(hold_in_area(&square(), 0.0, &pass, segs, &mut held), whole, "{what}");
        assert_eq!(held, arcs, "{what}");
    }
}

/// Line, held arc, line, kept arc, line, and the same walked backwards
/// (kept before held): the kept arc is unchanged and the held one is its
/// own vertices.
#[test]
fn a_kept_and_a_held_arc_keep_the_walk_aligned_both_ways() {
    // The held arc runs under y = 0, the kept one bows in from x = 10.
    let (c, _) = bow(0.004, true);
    let (k, _) = bow(0.004, false);
    let k = pt(10.0 - k.y, k.x);
    let pass = [pt(1.0, 0.0), pt(2.0, 0.0), pt(5.0, 0.0), pt(8.0, 0.0), pt(10.0, 2.0), pt(10.0, 5.0), pt(10.0, 8.0), pt(9.0, 9.0)];
    let fwd = vec![
        Seg::Line(vec![pass[1]]),
        Seg::Arc { center: c, ccw: true, to: pass[3] },
        Seg::Line(vec![pass[4]]),
        Seg::Arc { center: k, ccw: false, to: pass[6] },
        Seg::Line(vec![pass[7]]),
    ];
    let mut want = fwd.clone();
    want[1] = Seg::Line(pass[2..=3].to_vec());
    let mut held = 0;
    assert_eq!(hold_in_area(&square(), 0.0, &pass, fwd, &mut held), want);
    assert_eq!(held, 1);
    let mut back = pass;
    back.reverse();
    let rev = vec![
        Seg::Line(vec![pass[6]]),
        Seg::Arc { center: k, ccw: true, to: pass[4] },
        Seg::Line(vec![pass[3]]),
        Seg::Arc { center: c, ccw: false, to: pass[1] },
        Seg::Line(vec![pass[0]]),
    ];
    let mut want = rev.clone();
    want[3] = Seg::Line(vec![pass[2], pass[1]]);
    assert_eq!(hold_in_area(&square(), 0.0, &back, rev, &mut held), want);
    assert_eq!(held, 2);
}

/// The same law on an island's edge, in both directions, just under and
/// just over the slack plus the leave.
#[test]
fn an_arc_over_an_island_edge_is_held_past_the_slack_and_the_leave() {
    let hole = square().loops()[0].clone();
    let rim = Loop::new(vec![pt(-20.0, -20.0), pt(30.0, -20.0), pt(30.0, 30.0), pt(-20.0, 30.0)]).unwrap();
    let area = Region::new(vec![rim, hole]).unwrap();
    assert!(!area.contains(pt(5.0, 5.0)) && area.contains(pt(5.0, -5.0)), "the square is an island");
    for leave in [0.0, 0.005] {
        for (gap, kept) in [(ARC_AREA_SLACK + leave - 5e-5, true), (ARC_AREA_SLACK + leave + 5e-5, false)] {
            // Bows up over y = 0, into the island.
            let (c, _) = bow(gap, false);
            for (ccw, xs) in [(false, [2.0, 5.0, 8.0]), (true, [8.0, 5.0, 2.0])] {
                let pass = xs.map(|x| pt(x, 0.0));
                let arc = vec![Seg::Arc { center: c, ccw, to: pass[2] }];
                let want = if kept { arc.clone() } else { vec![Seg::Line(pass[1..].to_vec())] };
                assert_eq!(hold_in_area(&area, leave, &pass, arc, &mut 0), want, "leave {leave} gap {gap} ccw {ccw}");
            }
        }
    }
}

/// A half turn past r 136 mm takes more than `TRACE_MAX` samples at the
/// fine sagitta: it is read coarser, not held unread.
#[test]
fn a_large_half_turn_inside_the_area_keeps_its_arc() {
    let area = Region::new(vec![Loop::new(vec![pt(-600.0, -600.0), pt(600.0, -600.0), pt(600.0, 600.0), pt(-600.0, 600.0)]).unwrap()]).unwrap();
    for r in [135.0, 136.0, 150.0, 500.0, 600.0] {
        let pass = [pt(r, 0.0), pt(0.0, r), pt(-r, 0.0)];
        let arc = vec![Seg::Arc { center: pt(0.0, 0.0), ccw: true, to: pass[2] }];
        for leave in [0.0, 0.02, 0.3] {
            let mut held = 0;
            assert_eq!(hold_in_area(&area, leave, &pass, arc.clone(), &mut held), arc, "r {r} leave {leave}");
            assert_eq!(held, 0);
        }
    }
    // Read coarser is still read: 0.004 mm over the edge at r 600.
    let r = 600.004;
    let gap = outside(&area, pt(r, 0.0), pt(0.0, 0.0), true, pt(-r, 0.0), 0.01);
    assert!((gap - 0.004).abs() < 1e-4, "gap {gap}");
}

/// A square corner of an island that pokes 0.0057 mm over an arc between
/// two of its even samples (0.04 mm apart at r 20) is read.
#[test]
fn a_corner_between_two_samples_is_read() {
    let r = 20.0;
    let rim = Loop::new(vec![pt(-40.0, -40.0), pt(40.0, -40.0), pt(40.0, 40.0), pt(-40.0, 40.0)]).unwrap();
    // Corners at eight turns, a quarter milliradian apart, so some fall
    // midway between samples.
    for k in 0..8 {
        let t = 1.0 + k as f64 * 0.00025;
        let at = |d: f64, side: f64| pt((r + d) * t.cos() - side * t.sin(), (r + d) * t.sin() + side * t.cos());
        let tip = Loop::new(vec![at(-0.0057, 0.0), at(4.9943, 5.0), at(9.9943, 0.0), at(4.9943, -5.0)]).unwrap();
        let area = Region::new(vec![rim.clone(), tip]).unwrap();
        let gap = outside(&area, pt(r, 0.0), pt(0.0, 0.0), true, pt(-r, 0.0), 0.01);
        let want = 0.0057 * std::f64::consts::FRAC_1_SQRT_2;
        assert!((gap - want).abs() < 1e-4, "corner {k}: gap {gap}, want {want}");
    }
}
