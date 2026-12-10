//! The end link's swept-ball proof and its jump law (#6464), read on
//! their own: a chain that rides the end ground clear is proved; a
//! chain whose chord cuts the corner through the part, or whose
//! station sits inside the ball radius, is refused with the spot
//! named; a chain that climbs a wall is refused, a slope is not. A
//! mutation that lets either pass every chain turns these red.
//!
//! Provenance: our own fixture (a faceted cylinder about world Z).

use super::*;
use crate::multiaxis::rotary_flow_pass::boxes_of;
use crate::multiaxis::rotary_flow_unwrap::basis;

const TAU: f64 = std::f64::consts::TAU;

/// A cylinder of radius 10 about world Z, stations 0 to 40.
fn cylinder() -> Vec<Triangle> {
    let n = 256;
    let at = |i: usize, z: f64| {
        let th = TAU * (i % n) as f64 / n as f64;
        Point3::new(10.0 * th.cos(), 10.0 * th.sin(), z)
    };
    (0..n)
        .flat_map(|i| {
            let (a, b, c, d) = (at(i, 0.0), at(i + 1, 0.0), at(i + 1, 40.0), at(i, 40.0));
            [Triangle::new(a, b, c), Triangle::new(a, c, d)]
        })
        .collect()
}

fn z_axis() -> Axis {
    Axis { origin: Point3::ZERO, dir: Point3::new(0.0, 0.0, 1.0) }
}

/// Ball centres at `rho` and station 20, from azimuth 0 to `sweep` in
/// `n` chords.
fn chain(rho: f64, sweep: f64, n: usize) -> Vec<Point3> {
    (0..=n)
        .map(|j| {
            let th = sweep * j as f64 / n as f64;
            Point3::new(rho * th.cos(), rho * th.sin(), 20.0)
        })
        .collect()
}

fn prove(c: &[Point3]) -> Result<(), String> {
    let (ax, facets) = (z_axis(), cylinder());
    let b = basis(&ax).expect("the basis");
    prove_link(&ax, &b, (&facets, &boxes_of(&facets)), 2.0, c)
}

#[test]
fn a_link_that_rides_the_end_ground_clear_is_proved() {
    // Ball r 2 at centre radius 12.01: a fine chain keeps the ball off.
    prove(&chain(12.01, 0.2, 64)).expect("the clear chain is proved");
}

#[test]
fn a_link_chord_that_cuts_the_corner_is_refused_at_its_spot() {
    // Two stations a quarter turn apart: the chord dips to 12.01 cos 45
    // = 8.5, through the cylinder.
    let e = prove(&chain(12.01, TAU / 4.0, 1)).expect_err("the corner cut is refused");
    assert!(e.contains("its swept ball comes 0.0000 mm from the part"), "{e}");
    assert!(e.contains("at axial station 20.000 mm"), "{e}");
}

#[test]
fn a_link_that_sinks_inside_the_ball_radius_is_refused() {
    // The ball centre 1.9 off the cylinder, under its 2 mm radius.
    let e = prove(&chain(11.9, 0.2, 64)).expect_err("the sunk chain is refused");
    assert!(e.contains("inside the 2.000 mm ball radius"), "{e}");
}

/// Centres at station 20 and azimuth 0..0.2, their radius `rho(j / n)`.
fn climb(rho: impl Fn(f64) -> f64, n: usize) -> Vec<Point3> {
    (0..=n)
        .map(|j| {
            let f = j as f64 / n as f64;
            let th = 0.2 * f;
            Point3::new(rho(f) * th.cos(), rho(f) * th.sin(), 20.0)
        })
        .collect()
}

fn wall(c: &[Point3]) -> Result<(), String> {
    let ax = z_axis();
    refuse_wall(&ax, &basis(&ax).expect("the basis"), 2.0, c)
}

#[test]
fn a_link_that_climbs_a_wall_is_refused_and_a_slope_is_not() {
    // 2.4 mm up over 0.4 mm of azimuth at radius 12: a wall.
    let e = wall(&climb(|f| 12.0 + 2.4 * f.clamp(0.4, 0.6) / 0.2 - 4.8, 50)).expect_err("the wall");
    assert!(e.contains("within half a ball radius of travel"), "{e}");
    assert!(e.contains("more than the 2.000 mm ball radius - a wall"), "{e}");
    // The same rise spread over the whole link (2.4 mm of azimuth): a slope.
    wall(&climb(|f| 12.0 + 2.4 * f, 50)).expect("the slope");
}
