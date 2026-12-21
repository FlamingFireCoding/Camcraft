//! Pins of the rotary law's pose at A = ±90 degrees (#7667): a ring
//! step that turns the axis about X onto ±Y ends where B fixes
//! nothing, and the canonical B there is float dust (0 or 180). The
//! law holds the other end's B, so the step turns about X as the
//! machine does, never swinging the flute through X into a wall
//! beside the ring. Our own fixtures: a round shaft with a round
//! flange; no vendor material.

use super::*;
use crate::cl::Move;

/// A 6 mm ball with 10 mm of flute under a 6 mm shank.
fn tool() -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 10.0, shank_radius: 3.0, shank_len: 20.0, holder_radius: 3.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None }
}

/// The side of a round bar of radius `r` along world X from `x0` to
/// `x1`, as a 360-gon (sag 0.5 micron at radius 13).
fn round(r: f64, x0: f64, x1: f64) -> Vec<Triangle> {
    let n = 360;
    let q = |i: usize, x: f64| {
        let t = std::f64::consts::TAU * i as f64 / n as f64;
        Point3::new(x, r * t.cos(), r * t.sin())
    };
    let mut f = Vec::new();
    for i in 0..n {
        let k = (i + 1) % n;
        f.push(Triangle::new(q(i, x0), q(k, x0), q(k, x1)));
        f.push(Triangle::new(q(i, x0), q(k, x1), q(i, x1)));
    }
    f
}

/// A shaft of radius 4 from X -4 to 10 with a flange of radius 13 for X
/// above 6: its wall at X 6 is normal to the axis and stands beside
/// the flute (the flute's top at radius 14).
fn flanged() -> Vec<Triangle> {
    let mut f = round(4.0, -4.0, 10.0);
    f.extend(round(13.0, 6.0, 10.0));
    f
}

fn feed(from: Point3, to: Point3, axis: [f64; 3]) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(300.0), arc: None, axis: Some(axis) }
}

/// One ring step on the shaft, the ball 0.03 mm off it at the ends (the
/// chord between keeps it clear) and its side `gap` mm short of the
/// flange's wall: the axis turns about X from 11.25 degrees above +Y
/// onto +Y as a ring generator writes it (the
/// Z component -2.4e-16, so the canonical B reads 180 there, 0 at the
/// start). At a 0.01 mm budget.
fn ring_step(gap: f64) -> Vec<Warning> {
    let d = 11.25f64.to_radians();
    let (a0, a1) = ([0.0, d.cos(), d.sin()], [0.0, std::f64::consts::TAU.cos(), std::f64::consts::TAU.sin()]);
    assert_eq!((axis_to_angles(a0)[1], axis_to_angles(a1)[1]), (0.0, 180.0), "the fixture holds the dust flip");
    let x = 6.0 - 3.0 - gap;
    let at = |a: [f64; 3]| Point3::new(x, 4.03 * a[1], 4.03 * a[2]);
    let moves = vec![feed(at(a0), at(a0), a0), feed(at(a0), at(a1), a1)];
    let path = Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.01, flute_allow: 0.01 };
    let x_axis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    rotary_hits(&path, &x_axis, None, &flanged(), &tool(), &law)
}

#[test]
fn a_ring_step_onto_y_turns_about_x_and_reads_no_wall_it_never_meets() {
    // 0.1 mm short of the wall all the way round: the machine turns A
    // alone, so nothing is met. A B lerped from 0 to 180 would lean the
    // flute 5.6 degrees toward the wall: 0.88 mm at the flange's rim,
    // 0.78 mm into it.
    let w = ring_step(0.1);
    assert!(w.is_empty(), "a ring step about X meets nothing: {w:?}");
}

#[test]
fn a_flute_really_in_the_wall_at_the_gimbal_end_is_still_a_gouge() {
    // The same step with the flute 0.3 mm into the wall (a cell past the
    // budget): the held B hides nothing that stands in the part.
    let w = ring_step(-0.3);
    assert!(w.contains(&Warning::Gouge { at: 1 }), "{w:?}");
}

#[test]
fn only_an_end_where_b_fixes_nothing_takes_the_other_ends_b() {
    // A at -90: B is free there and takes the other end's; neither free
    // or both free: the letters stay as stated.
    assert_eq!(gimbal_held([-84.375, 0.0, 0.0], [-90.0, 180.0, 0.0]), ([-84.375, 0.0, 0.0], [-90.0, 0.0, 0.0]));
    assert_eq!(gimbal_held([90.0, 0.0, 0.0], [84.375, 180.0, 0.0]), ([90.0, 180.0, 0.0], [84.375, 180.0, 0.0]));
    assert_eq!(gimbal_held([-30.0, 0.0, 0.0], [-30.0, 180.0, 0.0]), ([-30.0, 0.0, 0.0], [-30.0, 180.0, 0.0]));
    assert_eq!(gimbal_held([-90.0, 0.0, 0.0], [90.0, 180.0, 0.0]), ([-90.0, 0.0, 0.0], [90.0, 180.0, 0.0]));
}
