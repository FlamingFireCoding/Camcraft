//! Unit pins for `contour_undersize_isolation` (#8172 round 9): the pick's
//! own wall is one wall of one body, joined along edges, not at points;
//! and a pick that faces itself across a fin of its own material refuses.
use super::*;
use crate::cl::{Move, MoveKind};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// The upright walls of the counter-clockwise outline `pts`, Z `z0` to `z1`.
fn walls(pts: &[(f64, f64)], z0: f64, z1: f64, f: &mut Vec<Triangle>) {
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (p, q, r, s) = (Point3::new(a.0, a.1, z0), Point3::new(b.0, b.1, z0), Point3::new(b.0, b.1, z1), Point3::new(a.0, a.1, z1));
        f.push(Triangle::new(p, q, r));
        f.push(Triangle::new(p, r, s));
    }
}

fn ring(pts: &[(f64, f64)]) -> Vec<Point2> {
    pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()
}

fn at(z: f64) -> Toolpath {
    let m = Move::new(MoveKind::Feed, Point3::new(2.7, -20.0, z), Point3::new(2.7, 20.0, z), Some(500.0));
    Toolpath { moves: vec![m], ..Toolpath::default() }
}

/// `f` and a far block as a second solid: `f` is one known body.
fn one_body(mut f: Vec<Triangle>) -> (Vec<Triangle>, Vec<std::ops::Range<usize>>) {
    let n = f.len();
    walls(&rect(100.0, 100.0, 110.0, 110.0), 0.0, 10.0, &mut f);
    let bodies = vec![0..n, n..f.len()];
    (f, bodies)
}

fn not_picked(r: Result<(), GenError>, tag: &str) -> GenError {
    let e = r.expect_err(tag);
    assert!(e.to_string().contains("a wall that was not picked"), "{tag}: {e}");
    e
}

#[test]
fn a_facet_that_meets_the_picks_wall_at_one_point_is_another_wall() {
    // The pre-check's V rows: A Z 0.8 to 10; under it, a triangle on A's
    // east line (x 0, y -20 to 20, apex at (0, 0, 0.8)) that meets A's wall
    // only at that point. Even within one known body it is another wall.
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    let east = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 20.0)];
    let mut f = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.8, 10.0, &mut f);
    f.push(Triangle::new(Point3::new(0.0, -20.0, 0.0), Point3::new(0.0, 20.0, 0.0), Point3::new(0.0, 0.0, 0.8)));
    assert!(f[f.len() - 1].normal().x > 0.99);
    let (one, bodies) = one_body(f.clone());
    for (part, bodies, tag) in [(&f, &[][..], "soup"), (&one, &bodies[..], "one body")] {
        not_picked(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[part], bodies, -0.3), &format!("ring, {tag}"));
        not_picked(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[part], bodies, -0.05), &format!("edge, {tag}"));
    }
    // The same piece sharing A's bottom edge (Z 0 to 0.8, a full band) is
    // one body's wall in two pieces: the pick's own.
    let mut g = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.8, 10.0, &mut g);
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 0.8, &mut g);
    let (g, bodies) = one_body(g);
    assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&g], &bodies, -0.3).is_ok());
}

#[test]
fn a_second_solid_flush_beside_the_pick_is_another_wall_and_is_named() {
    // A's east wall in two pieces side by side (y -20 to 0 and 0 to 20),
    // Z 0 to 10, sharing the edge at y 0: of one solid they are one wall;
    // of two solids, the second is another wall.
    let east = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 20.0)];
    let mut f = Vec::new();
    for (y0, y1) in [(-20.0, 0.0), (0.0, 20.0)] {
        let (p, q, r, s) = (Point3::new(0.0, y0, 0.0), Point3::new(0.0, y1, 0.0), Point3::new(0.0, y1, 10.0), Point3::new(0.0, y0, 10.0));
        f.push(Triangle::new(p, q, r));
        f.push(Triangle::new(p, r, s));
    }
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&f], &[], -0.3).is_ok());
    let two = [0..2, 2..4];
    not_picked(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&f], &two, -0.3), "two solids");
    // Stacked (B Z 0 to 5 under A Z 5 to 10): the refusal names B, the
    // flush body, not the picked wall that reaches highest.
    let mut s = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 5.0, 10.0, &mut s);
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 5.0, &mut s);
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    for bodies in [vec![], vec![0..8, 8..16]] {
        match not_picked(undersize_wall_isolation(&at(2.0), std::slice::from_ref(&a), &[], &[&s], &bodies, -0.3), "stacked") {
            GenError::At { at, .. } => assert!(at.z < 5.0, "named on the picked wall: {at:?}"),
            e => panic!("no point: {e:?}"),
        }
    }
}

#[test]
fn a_pick_that_faces_itself_across_a_fin_thinner_than_twice_the_undersize_is_refused() {
    // The pre-check's FIN: a 0.5 mm fin, its top face picked. At -0.3 the
    // undersize on both sides (0.6) would remove it all; main refused at the
    // door. 2u + 0.03 is the bound, pinned on both sides.
    for (t, leave, refused) in [(0.5, -0.3, true), (0.629, -0.3, true), (0.631, -0.3, false), (0.5, -0.05, false), (0.12, -0.05, true)] {
        let mut f = Vec::new();
        walls(&rect(-t, -20.0, 0.0, 20.0), 0.0, 10.0, &mut f);
        let r = undersize_wall_isolation(&at(0.0), &[ring(&rect(-t, -20.0, 0.0, 20.0))], &[], &[&f], &[], leave);
        assert_eq!(r.is_err(), refused, "t {t} leave {leave}: {r:?}");
        if let Err(e) = r {
            assert!(e.to_string().contains("the picked wall's own far side"), "{e}");
        }
    }
    // A slot picked from inside faces itself across air, not material.
    let mut slot = Vec::new();
    let o = rect(-0.25, -20.0, 0.25, 20.0);
    let rev: Vec<(f64, f64)> = o.iter().rev().copied().collect();
    walls(&rev, 0.0, 10.0, &mut slot);
    assert!(undersize_wall_isolation(&at(0.0), &[ring(&o)], &[], &[&slot], &[], -0.3).is_ok());
    // Below the path the fin is not read.
    let mut f = Vec::new();
    walls(&rect(-0.5, -20.0, 0.0, 20.0), 0.0, 10.0, &mut f);
    assert!(undersize_wall_isolation(&at(10.0), &[ring(&rect(-0.5, -20.0, 0.0, 20.0))], &[], &[&f], &[], -0.3).is_ok());
}

#[test]
fn the_corner_wall_on_the_runs_ray_is_the_corner_facets_body_only() {
    // A's east wall (picked as a run) and, at its north end, a 0.05 mm
    // corner stub (y 20, faced +y) of A, then a wall touching it on the
    // same ray (x -0.05 to -5): one solid's wall is trimmed as the corner;
    // a second solid's wall there, 0.05 mm off the run's end, is another.
    let east = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 20.0)];
    let mut f = Vec::new();
    let quad = |a: Point3, b: Point3, f: &mut Vec<Triangle>| {
        let (c, d) = (Point3::new(b.x, b.y, 10.0), Point3::new(a.x, a.y, 10.0));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    quad(Point3::new(0.0, -20.0, 0.0), Point3::new(0.0, 20.0, 0.0), &mut f);
    quad(Point3::new(0.0, 20.0, 0.0), Point3::new(-0.05, 20.0, 0.0), &mut f);
    quad(Point3::new(-0.05, 20.0, 0.0), Point3::new(-5.0, 20.0, 0.0), &mut f);
    assert!(f[2].normal().y > 0.99 && f[4].normal().y > 0.99);
    let (one, bodies) = one_body(f.clone());
    assert!(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&one], &bodies, -0.3).is_ok());
    not_picked(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&f], &[0..4, 4..6], -0.3), "a second solid");
}
