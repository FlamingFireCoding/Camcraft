//! Pins of how a vertex past the circle of a #9241 ring arc is read, and
//! of the turn of a mirrored walk.

use super::super::*;
use super::{hollow, on, p, turned};

// Lines stand past the arc at a vertex that is past its circle. That is
// read from the smaller of the arc's two end radii, and at both ends of
// each chord that is read.
//
// The arc here starts 0.004 mm inside the circle of its end (radius
// 13.74). Its last chord bows 0.0075 mm, over the budget. Its third
// vertex is raised past the circle of the end, and the chord after that
// vertex has the area on the other side (it is not read, and the arc
// does not stand off it). Raised by 0.003 mm the vertex is 0.007 mm past
// the smaller circle, under the bow: the arc goes back to lines. Raised
// by 0.004 mm it is 0.008 mm past: the arc stays.
#[test]
fn a_vertex_is_read_from_the_smaller_end_radius_at_either_end_of_a_chord() {
    let r = 13.74_f64;
    let turn = |half: f64| 2.0 * (half / r).asin();
    let (g, k, h) = (turn(0.05), turn(0.1), turn((2.0 * r * 0.0075).sqrt()));
    for (raised, kept) in [(0.003, false), (0.004, true)] {
        let run = [on(r - 0.004, 0.0), on(r, g), on(r + raised, g + k), on(r, g + 2.0 * k), on(r, g + 2.0 * k + h)];
        let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[4] }];
        let mut held = 0;
        proved(&Walk { run: &run, side: true, sides: &[None, None, Some(false)], rho: 1.5, ends: (None, None) }, arc, &mut held);
        assert_eq!(held == 0, kept, "the third vertex {raised} mm past the circle of the end");
    }
}

// The largest bow of the chords over the budget is what a vertex past the
// circle is held against, not the last one. The first chord here bows
// 0.012 mm, the last 0.008 mm, and a vertex between them stands past the
// circle: by 0.010 mm the arc goes back to lines, by 0.013 mm it stays.
#[test]
fn the_largest_bow_over_the_budget_is_held_against_the_vertices() {
    let r = 13.74_f64;
    let turn = |half: f64| 2.0 * (half / r).asin();
    let (a, k, b) = (turn((2.0 * r * 0.012).sqrt()), turn(0.1), turn((2.0 * r * 0.008).sqrt()));
    for (raised, kept) in [(0.010, false), (0.013, true)] {
        let run = [on(r, 0.0), on(r, a), on(r + raised, a + k), on(r, a + 2.0 * k), on(r, a + 2.0 * k + b)];
        let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: true, to: run[4] }];
        let mut held = 0;
        proved(&Walk { run: &run, side: true, sides: &[], rho: 1.5, ends: (None, None) }, arc, &mut held);
        assert_eq!(held == 0, kept, "a vertex {raised} mm past the circle");
    }
}

// With the area on the right a turn toward the wall is a left turn. The
// mirror of a walk that turns toward the area all the way has no join
// chord (0.0038 mm of bow stays); the mirror of one that turns toward
// the wall before its first chord has one (0.0038 + 0.0033 mm is held).
#[test]
fn a_turn_toward_the_wall_is_read_on_either_hand() {
    let (run, ends) = hollow(2, 0.2, 0.0038);
    let flip = |q: Point2| p(-q.x, q.y);
    let mirror: Vec<Point2> = run.iter().map(|q| flip(*q)).collect();
    let held = |before: Option<Point2>| {
        let arc = vec![Seg::Arc { center: p(0.0, 0.0), ccw: false, to: mirror[2] }];
        let mut held = 0;
        proved(&Walk { run: &mirror, side: false, sides: &[], rho: 6.0, ends: (before.map(flip), ends.1.map(flip)) }, arc, &mut held);
        held
    };
    assert_eq!(held(ends.0), 0, "every turn toward the area: the chords are edges");
    assert_eq!(held(turned(&run, 0.05)), 1, "a turn toward the wall before the first chord");
}
