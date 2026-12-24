//! Unit pins for `contour_undersize_isolation` (#8172): which walls near a
//! picked wall refuse an undersize by name, and which do not.
use super::*;
use crate::cl::{Move, MoveKind};

/// The upright walls of the closed outline `pts` from `z0` to `z1`, faced
/// out of the material (`hole`: the material is outside the outline).
fn walls(pts: &[(f64, f64)], z0: f64, z1: f64, hole: bool, f: &mut Vec<Triangle>) {
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (a, b) = if hole { (b, a) } else { (a, b) };
        // Counter-clockwise outline: out is to the right of a -> b.
        let (p, q, r, s) = (Point3::new(a.0, a.1, z0), Point3::new(b.0, b.1, z0), Point3::new(b.0, b.1, z1), Point3::new(a.0, a.1, z1));
        f.push(Triangle::new(p, q, r));
        f.push(Triangle::new(p, r, s));
    }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

fn ring(pts: &[(f64, f64)]) -> Vec<Point2> {
    pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()
}

/// A path whose lowest point is Z `z`.
fn at(z: f64) -> Toolpath {
    let m = Move::new(MoveKind::Feed, Point3::new(2.7, -20.0, z), Point3::new(2.7, 20.0, z), Some(500.0));
    Toolpath { moves: vec![m], ..Toolpath::default() }
}

/// Block A x [-20, 0] to Z 10 with a 2 x 10 blind hole from Z 4 up whose
/// east wall stands `t` behind A's east wall.
fn holed(t: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 10.0, false, &mut f);
    walls(&rect(-t - 2.0, -5.0, -t, 5.0), 4.0, 10.0, true, &mut f);
    f
}

#[test]
fn the_outward_normals_of_the_fixture_face_out() {
    let f = holed(1.0);
    // A's east wall faces +x; the hole's east wall faces -x (into the hole).
    assert!(f[2].normal().x > 0.99, "{:?}", f[2].normal());
    assert!(f[10].normal().x < -0.99, "{:?}", f[10].normal());
}

#[test]
fn a_wall_within_twice_the_undersize_of_the_pick_is_refused_by_name() {
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    for (t, leave, refused) in [
        (0.25, -0.3, true),
        (0.1, -0.3, true),
        (0.02, -0.05, true),
        (0.6, -0.3, true),   // 2u + 0.02 = 0.62
        (0.619, -0.3, true), // KEEP pinned on both sides of the bound
        (0.621, -0.3, false),
        (0.63, -0.3, false),
        (0.11, -0.05, true), // 0.12
        (0.13, -0.05, false),
        (1.0, -0.3, false),
        (0.02, 0.0, false),
    ] {
        let r = undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&holed(t)], leave);
        assert_eq!(r.is_err(), refused, "t {t} leave {leave}: {r:?}");
        if let Err(e) = r {
            let s = e.to_string();
            assert!(s.contains("a wall that was not picked") && s.contains("nearest wall is the picked wall"), "{s}");
        }
    }
}

#[test]
fn a_wall_below_the_lowest_point_of_the_path_is_not_read() {
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    // The hole stands from Z 4 up: a path that stays at or above Z 10 never
    // reaches it; at Z 9.9 it does.
    assert!(undersize_wall_isolation(&at(10.0), std::slice::from_ref(&a), &[], &[&holed(0.1)], -0.3).is_ok());
    assert!(undersize_wall_isolation(&at(9.9), std::slice::from_ref(&a), &[], &[&holed(0.1)], -0.3).is_err());
    // A ledge under the pick from Z 0 to 5, 0.1 off A's wall: the path stops at Z 5.
    let mut f = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 5.0, 10.0, false, &mut f);
    walls(&rect(-20.0, -20.0, 0.1, 20.0), 0.0, 5.0, false, &mut f);
    assert!(undersize_wall_isolation(&at(5.0), std::slice::from_ref(&a), &[], &[&f], -0.3).is_ok());
    assert!(undersize_wall_isolation(&at(4.0), std::slice::from_ref(&a), &[], &[&f], -0.3).is_err());
}

#[test]
fn two_picked_walls_closer_than_twice_the_undersize_are_refused() {
    let outer = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    // 2u + 0.03 = 0.63, pinned on both sides of the bound.
    for (t, refused) in [(0.25, true), (0.62, true), (0.629, true), (0.631, false), (0.64, false)] {
        let hole = rect(-t - 2.0, -5.0, -t, 5.0);
        let r = undersize_wall_isolation(&at(0.0), &[outer.clone(), ring(&hole)], &[], &[&holed(t)], -0.3);
        assert_eq!(r.is_err(), refused, "t {t}: {r:?}");
        if let Err(e) = r {
            assert!(e.to_string().contains("another picked wall"), "{e}");
        }
    }
    // Two rings side by side, 0.25 mm apart: named as picks too.
    let (east, west) = (rect(0.25, -20.0, 20.25, 20.0), rect(-20.0, -20.0, 0.0, 20.0));
    let (mut both, mut b) = (Vec::new(), Vec::new());
    walls(&west, 0.0, 10.0, false, &mut both);
    walls(&east, 0.0, 10.0, false, &mut b);
    let r = undersize_wall_isolation(&at(0.0), &[ring(&west), ring(&east)], &[], &[&both, &b], -0.3);
    assert!(r.as_ref().is_err_and(|e| e.to_string().contains("another picked wall")), "{r:?}");
}

#[test]
fn a_kept_or_neighbour_part_near_the_pick_is_another_wall() {
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    let mut part = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 10.0, false, &mut part);
    let mut b = Vec::new();
    walls(&rect(0.4, -20.0, 20.4, 20.0), 0.0, 6.0, false, &mut b);
    assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&part, &b], -0.3).is_err());
    assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&part, &b], -0.15).is_ok());
}

#[test]
fn an_open_run_trims_the_wall_at_a_square_outside_corner_only() {
    let mut part = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 10.0, false, &mut part);
    let east = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 20.0)];
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&part], -0.3).is_ok());
    // The four rim edges picked as four runs are one ring.
    let c = rect(-20.0, -20.0, 0.0, 20.0);
    let runs: Vec<Vec<Point2>> = (0..4).map(|i| vec![Point2::new(c[i].0, c[i].1), Point2::new(c[(i + 1) % 4].0, c[(i + 1) % 4].1)]).collect();
    assert!(undersize_wall_isolation(&at(0.0), &[], &runs, &[&holed(5.0)], -0.3).is_ok());
    assert!(undersize_wall_isolation(&at(0.0), &[], &runs, &[&holed(0.3)], -0.3).is_err());
    // An acute outside corner (45 degrees) at the run's end: refused.
    let mut wedge = Vec::new();
    walls(&[(0.0, -20.0), (0.0, 20.0), (-20.0, 0.0)], 0.0, 10.0, false, &mut wedge);
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&wedge], -0.3).is_err());
    // An 80 degree corner at one end (the other square): refused - only
    // a square or blunter corner is the run's own trim.
    let mut acute = Vec::new();
    walls(&[(-20.0, -20.0), (0.0, -20.0), (0.0, 20.0), (-19.696, 16.527)], 0.0, 10.0, false, &mut acute);
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&acute], -0.3).is_err());
    // An inside corner at the run's end (the material goes on past it): refused.
    let mut ell = Vec::new();
    walls(&[(-20.0, -20.0), (0.0, -20.0), (0.0, 20.0), (20.0, 20.0), (20.0, 40.0), (-20.0, 40.0)], 0.0, 10.0, false, &mut ell);
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&ell], -0.3).is_err());
    // The same straight wall going on past the run's end: refused.
    let half = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 0.0)];
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&half), &[&part], -0.3).is_err());
}

#[test]
fn a_facet_on_the_corner_ray_that_faces_back_at_the_run_is_not_the_corner() {
    // A's square outside corner at the east run's north end exempts the
    // corner wall (y 20, faced +y, away from the run). A facet on the same
    // ray 0.005 mm off it, faced -y (back toward the run), stands 0.3 mm
    // from the run's end: another wall, refused by name.
    let mut part = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 10.0, false, &mut part);
    let east = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 20.0)];
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&part], -0.3).is_ok());
    let (p, q, r, s) = (Point3::new(-0.3, 20.005, 0.0), Point3::new(-5.0, 20.005, 0.0), Point3::new(-5.0, 20.005, 10.0), Point3::new(-0.3, 20.005, 10.0));
    let mut back = part.clone();
    back.push(Triangle::new(p, r, q));
    back.push(Triangle::new(p, s, r));
    assert!(back[back.len() - 1].normal().y < -0.99, "{:?}", back[back.len() - 1].normal());
    let e = undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&back], -0.3).expect_err("faces back at the run");
    assert!(e.to_string().contains("a wall that was not picked"), "{e}");
    // The same facet faced +y, the corner wall's way out, is the corner's.
    let mut out = part;
    out.push(Triangle::new(p, q, r));
    out.push(Triangle::new(p, r, s));
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&out], -0.3).is_ok());
}

#[test]
fn a_sloped_facet_beside_the_pick_is_a_wall_and_a_flat_one_is_not() {
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    let mut f = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 10.0, false, &mut f);
    // A 45 degree chamfer foot outside A's east wall, 0.5 mm wide, Z 0 to 0.5.
    let (p, q, r, s) = (Point3::new(0.0, -20.0, 0.5), Point3::new(0.0, 20.0, 0.5), Point3::new(0.5, 20.0, 0.0), Point3::new(0.5, -20.0, 0.0));
    let mut sloped = f.clone();
    sloped.push(Triangle::new(p, r, q));
    sloped.push(Triangle::new(p, s, r));
    assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&sloped], -0.3).is_err());
    // The same strip flat (a floor at Z 0.5) is the floor law's.
    let (p, q, r, s) = (Point3::new(0.0, -20.0, 0.5), Point3::new(0.0, 20.0, 0.5), Point3::new(0.5, 20.0, 0.5), Point3::new(0.5, -20.0, 0.5));
    let mut level = f.clone();
    level.push(Triangle::new(p, s, r));
    level.push(Triangle::new(p, r, q));
    assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&level], -0.3).is_ok());
    // A 3 degree slope is not flat: refused.
    let (p, q, r, s) = (Point3::new(0.0, -20.0, 0.5), Point3::new(0.0, 20.0, 0.5), Point3::new(0.5, 20.0, 0.5 - 0.5 * 3f64.to_radians().tan()), Point3::new(0.5, -20.0, 0.5 - 0.5 * 3f64.to_radians().tan()));
    let mut tilt = f;
    tilt.push(Triangle::new(p, s, r));
    tilt.push(Triangle::new(p, r, q));
    assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&tilt], -0.3).is_err());
}

#[test]
fn nothing_is_read_at_zero_or_more() {
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    for leave in [0.0, 0.3, f64::NAN] {
        assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&holed(0.01)], leave).is_ok());
    }
}
