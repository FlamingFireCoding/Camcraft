//! #8881 on a made-up level: a 10 x 10 pocket floor with a square post in
//! it, a 2 mm tool, and hand-made arcs that bow toward the walls by a
//! known amount. A module of `ring_arc_hold`.
//! Provenance: our own fixtures; no vendor material consulted.

use super::{Finish, REACH, beside_edge, unfit};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::{Point3, Triangle, cube};
use crate::machining2d::Seg;
use camcraft_sim::verify::ToolGeom;

fn pt(x: f64, y: f64) -> Point2 {
    Point2::new(x, y)
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)]).unwrap()
}

const R: f64 = 1.0;

/// A post on 4..6 x 4..6, from Z 0 to Z 5.
fn post() -> Vec<Triangle> {
    cube(Point3::new(4.0, 4.0, 0.0), Point3::new(6.0, 6.0, 5.0)).facets.to_vec()
}

fn finish<'a>(facets: &'a [Triangle], footprint: &'a Region, leave: f64, corner: f64) -> Finish<'a> {
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 10.0, shank_radius: R, shank_len: 0.0, holder_radius: R, holder_len: 0.0 };
    Finish { facets, footprint, tool, corner, leave }
}

/// The three vertices x = `xs` on the line at `y`, and the centre of the
/// arc through the outer two that bows `sag` up from it.
fn bow(xs: [f64; 3], y: f64, sag: f64) -> (Vec<Point2>, Point2) {
    let half = (xs[2] - xs[0]).abs() * 0.5;
    let r = (half * half + sag * sag) / (2.0 * sag);
    (xs.map(|x| pt(x, y)).to_vec(), pt(xs[1], y + sag - r))
}

fn footprint() -> Region {
    Region::new(vec![rect(0.0, 0.0, 10.0, 10.0)]).unwrap()
}

/// The centre area beside the post: the tool's radius and `leave` off it.
fn area(leave: f64) -> Region {
    let d = R + leave;
    Region::new(vec![rect(d, d, 10.0 - d, 10.0 - d), rect(4.0 - d, 4.0 - d, 6.0 + d, 6.0 + d)]).unwrap()
}

/// An arc along the post's south side that bows toward it: held exactly
/// where the verifier's 0.01 mm is passed, whichever way it runs. A leave
/// is room it may spend, and a negative one widens the allowance.
#[test]
fn an_arc_is_held_only_where_it_cuts_past_the_allowance() {
    let (part, foot) = (post(), footprint());
    for (leave, sag, kept) in [(0.0, 0.004, true), (0.0, 0.009, true), (0.0, 0.0125, false), (0.005, 0.0125, true), (0.005, 0.0175, false), (-0.1, 0.004, true), (-0.1, 0.0125, false)] {
        for (ccw, xs) in [(false, [4.5, 5.0, 5.5]), (true, [5.5, 5.0, 4.5])] {
            let (pass, c) = bow(xs, 4.0 - R - leave, sag);
            let run = vec![Seg::Arc { center: c, ccw, to: pass[2] }];
            let want = if kept { run.clone() } else { vec![Seg::Line(pass[1..].to_vec())] };
            let mut held = 0;
            let out = finish(&part, &foot, leave, 0.0).hold(&area(leave), &[pass], vec![run], 2.0, &mut held);
            assert_eq!(out, vec![want], "leave {leave} sag {sag} ccw {ccw}");
            assert_eq!(held, usize::from(!kept));
        }
    }
}

/// The pocket's own outline is a wall too, with no part standing there.
#[test]
fn an_arc_past_the_footprint_is_held() {
    let foot = footprint();
    let (pass, c) = bow([4.5, 5.0, 5.5], 10.0 - R, 0.0125);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    let out = finish(&post(), &foot, 0.0, 0.0).hold(&area(0.0), std::slice::from_ref(&pass), vec![run], 2.0, &mut 0);
    assert_eq!(out, vec![vec![Seg::Line(pass[1..].to_vec())]]);
}

/// The tool's true tip is read: beside a step 0.1 mm over the tip a ball
/// stands clear, and a square end does not.
#[test]
fn a_ball_is_read_by_its_own_tip() {
    let foot = footprint();
    let step = cube(Point3::new(4.0, 4.0, 0.0), Point3::new(6.0, 6.0, 2.1)).facets.to_vec();
    let (pass, c) = bow([4.5, 5.0, 5.5], 4.0 - R, 0.0125);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    for (corner, kept) in [(R, true), (0.0, false)] {
        let mut held = 0;
        finish(&step, &foot, 0.0, corner).hold(&area(0.0), std::slice::from_ref(&pass), vec![run.clone()], 2.0, &mut held);
        assert_eq!(held == 0, kept, "corner {corner}");
    }
}

/// Only the convicted arc of a level goes back to lines: the arc before it
/// on the same pass, and another pass, stay.
#[test]
fn only_the_convicted_arc_goes_back_to_lines() {
    let (part, foot) = (post(), footprint());
    let (a, ca) = bow([4.0, 4.4, 4.8], 3.0, 0.004);
    let (b, cb) = bow([5.0, 5.4, 5.8], 3.0, 0.0125);
    let pass = [vec![pt(3.5, 2.5)], a.clone(), b.clone(), vec![pt(6.5, 2.5)]].concat();
    let run = vec![
        Seg::Line(vec![a[0]]),
        Seg::Arc { center: ca, ccw: false, to: a[2] },
        Seg::Line(vec![b[0]]),
        Seg::Arc { center: cb, ccw: false, to: b[2] },
        Seg::Line(vec![pt(6.5, 2.5)]),
    ];
    let (other, co) = bow([4.5, 5.0, 5.5], 3.0, 0.006);
    let two = vec![Seg::Arc { center: co, ccw: false, to: other[2] }];
    let mut want = run.clone();
    want[3] = Seg::Line(b[1..].to_vec());
    let mut held = 0;
    let out = finish(&part, &foot, 0.0, 0.0).hold(&area(0.0), &[pass, other], vec![run, two.clone()], 2.0, &mut held);
    assert_eq!(out, vec![want, two]);
    assert_eq!(held, 1);
}

/// A convicted arc on a fit that does not map back onto its pass: the
/// whole pass posts as its own vertices. A clean arc there stays.
#[test]
fn a_fit_off_its_pass_posts_the_pass_itself() {
    let (part, foot) = (post(), footprint());
    for (sag, kept) in [(0.0125, false), (0.004, true)] {
        let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, sag);
        let pass = [pass, vec![pt(6.0, 2.5)]].concat();
        // The walk stops short of the pass's last vertex.
        let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
        let want = if kept { run.clone() } else { vec![Seg::Line(pass[1..].to_vec())] };
        let mut held = 0;
        let out = finish(&part, &foot, 0.0, 0.0).hold(&area(0.0), &[pass], vec![run], 2.0, &mut held);
        assert_eq!((out, held), (vec![want], usize::from(!kept)), "sag {sag}");
    }
}

#[test]
fn a_walk_off_the_pass_maps_to_nothing() {
    let pass = [pt(0.0, 0.0), pt(1.0, 0.0), pt(2.0, 0.0), pt(3.0, 1.0)];
    let arc = |to: Point2| Seg::Arc { center: pt(1.0, -9.0), ccw: false, to };
    let end = Seg::Line(vec![pass[3]]);
    assert_eq!(unfit(&pass, &[arc(pass[2]), end.clone()], &[0]), Some(vec![Seg::Line(pass[1..3].to_vec()), end.clone()]));
    assert_eq!(unfit(&pass, &[arc(pt(2.0, 0.5)), end], &[0]), None, "an arc that ends off the pass");
    assert_eq!(unfit(&pass, &[arc(pass[2]), Seg::Line(vec![pt(3.0, 2.0)])], &[0]), None, "a line that leaves the pass");
    assert_eq!(unfit(&pass, &[arc(pass[2])], &[0]), None, "a walk that stops short");
}

/// A level the verifier cannot judge (a model with a hole in its wall)
/// holds each arc it would have read.
#[test]
fn an_unjudged_level_holds_its_arcs() {
    let foot = footprint();
    let open: Vec<Triangle> = post().into_iter().take(5).collect();
    let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, 0.004);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    let mut held = 0;
    finish(&open, &foot, 0.0, 0.0).hold(&area(0.0), &[pass], vec![run], 2.0, &mut held);
    assert_eq!(held, 1);
}

/// A caller that states no tool (Multi-Axis Rough, Rotary Offset) gets no
/// verdict: the arc a square end would be convicted of stays.
#[test]
fn no_arc_is_held_for_a_tool_that_is_not_stated() {
    let (part, foot) = (post(), footprint());
    let (pass, c) = bow([4.5, 5.0, 5.5], 3.0, 0.0125);
    let run = vec![Seg::Arc { center: c, ccw: false, to: pass[2] }];
    let mut f = finish(&part, &foot, 0.0, 0.0);
    f.tool.flute_len = crate::approach::Approach::DEFAULT.tool_flute;
    let mut held = 0;
    assert_eq!(f.hold(&area(0.0), &[pass], vec![run.clone()], 2.0, &mut held), vec![run]);
    assert_eq!(held, 0);
}

/// The arcs that are read: within the reach of an edge of the area, on
/// either side of it, and none beyond.
#[test]
fn an_arc_is_read_within_the_reach_of_an_edge() {
    let area = Region::new(vec![rect(-10.0, -10.0, 10.0, 10.0)]).unwrap();
    for (r, read) in [(10.0, true), (10.0 - REACH * 0.9, true), (10.0 - REACH * 1.1, false), (5.0, false), (14.0, true), (15.0, false)] {
        assert_eq!(beside_edge(&area, pt(r, 0.0), pt(0.0, 0.0)), read, "r {r}");
    }
}
