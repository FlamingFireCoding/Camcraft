//! #9505: a contact that begins at a point is a line only when the body behind it
//! is thick. A thin rib at an angle and a low rib say their small grip; an edge and
//! a corner of a body stay silent.
//! Provenance: our own fixtures; the rows are those of the issue.

use super::super::own_stock::{Job, VISE, own};
use super::grip_material::mesh_from;
use super::grip_face::extruded;
use super::*;

/// The front jaw of the vise is at this Y.
const FRONT: f64 = -10.0;

/// `front` (closed bodies, from the front jaw on) and a wide bar at the back jaw.
fn with_bar(front: Vec<Mesh>) -> Job {
    let p = Point3::new;
    let mut all = cube(p(-8.0, 5.0, 0.0), p(8.0, -FRONT, 29.0)).facets.to_vec();
    all.extend(front.iter().flat_map(|m| m.facets.iter().copied()));
    let mut j = own(false);
    let v = vise::size("125 mm").expect("125 mm").half_open().with_opening(-2.0 * FRONT);
    mesh_from(&mut j, "billet", Mesh::from_facets(all));
    j.1.execute(&j.0, InsertVise::new(&j.0, &v, None, VisePlacement::At(at(0.0, -FRONT, 0.0))).expect("vise"));
    j
}

fn small(j: &Job, case: &str) {
    let all = seat_check::findings(&j.0);
    assert!(all.len() == 1 && all[0].fixture == VISE && all[0].level == Level::Unchecked && all[0].what.contains("too small"), "{case}: {all:?}");
}

fn silent(j: &Job, case: &str) {
    let all = seat_check::findings(&j.0);
    assert!(all.is_empty(), "{case}: {all:?}");
}

/// A rib `thick` mm wide that meets the front jaw with one corner at `deg`, and a
/// leg from its far end to the bar. `behind`: a wide body that far behind the jaw.
fn rib(thick: f64, deg: f64, behind: Option<f64>) -> Job {
    let (sin, cos) = deg.to_radians().sin_cos();
    let long = 12.0;
    let ring = [
        (0.0, FRONT),
        (long * cos, FRONT + long * sin),
        (long * cos - thick * sin, FRONT + long * sin + thick * cos),
        (-thick * sin, FRONT + thick * cos),
    ];
    let x = long * cos;
    let moved: Vec<(f64, f64)> = ring.iter().map(|q| (q.0 - 0.5 * x, q.1)).collect();
    let leg = cube(Point3::new(0.5 * x - 3.0, FRONT + long * sin - 0.3, 0.0), Point3::new(0.5 * x, 9.0, 29.0));
    let mut all = vec![extruded(&moved), leg];
    all.extend(behind.map(body));
    with_bar(all)
}

#[test]
fn a_thin_rib_at_an_angle_says_its_width() {
    for (thick, deg) in [(0.38, 10.0), (0.38, 35.0), (0.8, 45.0)] {
        small(&rib(thick, deg, None), &format!("{thick} at {deg}"));
    }
}

#[test]
fn a_wide_body_behind_a_rib_that_stands_out_proves_nothing() {
    for (deg, behind) in [(10.0, 1.5), (35.0, 2.0)] {
        small(&rib(0.38, deg, Some(behind)), &format!("0.38 at {deg}, a body {behind} behind"));
    }
}

#[test]
fn a_rib_that_runs_into_a_body_says_its_width() {
    // The joint is an inward corner: a round that reaches past it is of the body.
    for (thick, deg, behind) in [(0.8, 45.0, 1.0), (0.8, 45.0, 1.5), (0.8, 30.0, 1.0), (0.38, 35.0, 0.8), (0.38, 20.0, 0.5)] {
        small(&rib(thick, deg, Some(behind)), &format!("{thick} at {deg}, a body {behind} behind"));
    }
}

#[test]
fn a_wide_rib_at_an_angle_is_silent() {
    for behind in [None, Some(1.5)] {
        silent(&rib(3.0, 45.0, behind), &format!("3 mm at 45, a body {behind:?} behind"));
    }
}

/// A wide body whose front is `back` mm behind the jaw.
fn body(back: f64) -> Mesh {
    cube(Point3::new(-8.0, FRONT + back, 0.0), Point3::new(8.0, 9.0, 29.0))
}

#[test]
fn a_low_rib_says_its_width() {
    for (wide, tall, deg) in [(0.3_f64, 0.03_f64, 3.0_f64), (0.5, 0.04, 3.0), (0.8, 0.045, 2.0)] {
        let slope = wide * deg.to_radians().tan();
        let tip = [(-0.5 * wide, FRONT), (0.5 * wide, FRONT + slope), (0.5 * wide, FRONT + tall + 0.1), (-0.5 * wide, FRONT + tall + 0.1)];
        small(&with_bar(vec![extruded(&tip), body(tall)]), &format!("{wide} x {tall} at {deg}"));
    }
}

#[test]
fn an_edge_and_a_corner_of_a_body_are_silent() {
    // A wedge of 90 and 120 degrees, its edge at the jaw. A sharper one has a word on main,
    // and keeps it.
    for half in [45.0_f64, 60.0] {
        let x = 6.0 * half.to_radians().tan();
        let wedge = [(0.0, FRONT), (x, FRONT + 6.0), (-x, FRONT + 6.0)];
        silent(&with_bar(vec![extruded(&wedge), body(5.9)]), &format!("a wedge of {half} each side"));
    }
}
