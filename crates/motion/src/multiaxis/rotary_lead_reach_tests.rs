//! #8079: the axial reach of a tangent arc or tangent line lead.

use super::{End, Reach, floor};
use crate::multiaxis::RotaryLead;

const LINE: RotaryLead = RotaryLead::TangentLine { length: 60.0 };

#[test]
fn a_lead_point_past_an_end_is_refused_naming_the_end_and_the_reach() {
    // The model 0..40, the stock held from -8 to 48.
    let reach = Reach::stated((0.0, 40.0), (0.0, 40.0), Some((-8.0, 48.0)));
    assert_eq!(reach.lo.1, End::Held);
    let e = reach.holds(LINE, [12.0, -60.0, 0.0]).unwrap_err();
    for want in ["the 60.000 mm tangent line lead reaches axial station -60.000 mm", "60.000 mm past the model's end, where the stock is held past it at 0.000 mm"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    assert!(reach.holds(LINE, [0.0, 20.0, 40.0]).is_ok(), "a point on the end plane stands at the end");
    // The farthest point past either end is the one named.
    let e = reach.holds(RotaryLead::TangentArc { radius: 2.0 }, [-1.0, 43.0]).unwrap_err();
    assert!(e.contains("tangent arc lead reaches axial station 43.000 mm, 3.000 mm past"), "{e}");
}

#[test]
fn each_end_says_what_stands_there() {
    let free = Reach::stated((0.0, 40.0), (0.0, 40.0), None);
    assert_eq!((free.lo.1, free.hi.1), (End::Model, End::Model));
    assert_eq!(free, Reach::model((0.0, 40.0)));
    let win = Reach::stated((0.0, 40.0), (2.0, 40.0), Some((0.0, 45.0)));
    assert_eq!((win.lo.1, win.hi.1), (End::Window, End::Held));
    let e = win.holds(LINE, [1.0]).unwrap_err();
    assert!(e.contains("past the stated axial window's end at 2.000 mm"), "{e}");
}

#[test]
fn the_half_circle_and_no_lead_are_not_read() {
    let reach = Reach::model((0.0, 40.0));
    assert!(reach.holds(RotaryLead::Tangential { radius: 2.0 }, [-5.0]).is_ok());
    assert!(reach.holds(RotaryLead::None, [-5.0]).is_ok());
    assert!(reach.holds(LINE, [f64::NAN]).is_err(), "a station that does not read is refused");
}

/// Round 2's blocker: a tangent arc or line that dives toward the axis
/// past its join is refused by name; a level lead and the half circle
/// are not read.
#[test]
fn a_tangent_arc_or_line_nearer_the_axis_than_its_join_is_refused_naming_the_depth() {
    let line = RotaryLead::TangentLine { length: 6.0 };
    let e = floor(line, 11.326, [16.0, 7.031, 11.326]).unwrap_err();
    for want in ["the 6.000 mm tangent line lead dives to R 7.031 mm, 4.295 mm nearer the axis than its join with the pass at R 11.326 mm", "stays at or over its join's radius"] {
        assert!(e.contains(want), "{want:?} not in {e}");
    }
    let e = floor(RotaryLead::TangentArc { radius: 3.0 }, 11.326, [10.421]).unwrap_err();
    assert!(e.contains("the 3.000 mm tangent arc lead dives to R 10.421 mm, 0.905 mm nearer"), "{e}");
    // A level line along a cylinder stands at hypot(R, s) >= R.
    assert!(floor(line, 12.0, [12.0_f64.hypot(6.0), 16.0, 12.0]).is_ok());
    assert!(floor(line, 12.0, [12.0 - 1e-9]).is_ok(), "within the float allowance");
    assert!(floor(line, 12.0, [f64::NAN]).is_err(), "a radius that does not read is refused");
    for lead in [RotaryLead::Tangential { radius: 3.0 }, RotaryLead::None] {
        assert!(floor(lead, 11.326, [8.0]).is_ok(), "{lead:?} is not read by the floor");
    }
}
