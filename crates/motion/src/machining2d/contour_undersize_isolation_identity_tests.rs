//! Unit pins for `contour_undersize_isolation` (#8172 round 10): the pick's
//! own wall is read by identity - the picked facets, and on a face record
//! their face of their solid reached along shared edges; and a pick that
//! faces itself across a fin or tip of its own material refuses, while an
//! ordinary corner (square to float noise, or 85 degrees) does not.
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

/// Facets `picked` picked; `faces` as (range, solid, face); a soup elsewhere.
fn ident(n: usize, picked: std::ops::Range<usize>, faces: &[(std::ops::Range<usize>, u32, u32)]) -> PickIdentity {
    let mut id = PickIdentity { picked: vec![false; n], face: vec![None; n] };
    picked.for_each(|k| id.picked[k] = true);
    for (r, s, f) in faces {
        r.clone().for_each(|k| id.face[k] = Some((*s, *f)));
    }
    id
}

/// Every facet picked, a soup.
fn all(n: usize) -> PickIdentity {
    ident(n, 0..n, &[])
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
    // only at that point (mid-edge, or at A's corner vertex). Even claimed
    // as A's east face it is reached along no edge: another wall.
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    let east = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 20.0)];
    for apex in [0.0, -20.0] {
        let mut f = Vec::new();
        walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.8, 10.0, &mut f);
        f.push(Triangle::new(Point3::new(0.0, -20.0, 0.0), Point3::new(0.0, 20.0, 0.0), Point3::new(0.0, apex, 0.8)));
        assert!(f[8].normal().x > 0.99);
        let faces: Vec<_> = (0..4).map(|i| (2 * i..2 * i + 2, 0, i as u32)).chain([(8..9, 0, 1)]).collect();
        for (id, tag) in [(ident(9, 0..8, &[]), "soup"), (ident(9, 0..8, &faces), "one face")] {
            not_picked(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&f], &id, -0.3), &format!("ring, {tag}, apex {apex}"));
            not_picked(undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&f], &id, -0.05), &format!("edge, {tag}, apex {apex}"));
        }
    }
    // The same face sharing A's bottom edge (Z 0 to 0.8, a full band) is
    // reached along it: the pick's own.
    let mut g = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.8, 10.0, &mut g);
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 0.8, &mut g);
    let faces: Vec<_> = (0..8).map(|i| (2 * i..2 * i + 2, 0, (i % 4) as u32)).collect();
    assert!(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&g], &ident(16, 0..8, &faces), -0.3).is_ok());
    // On a soup only the picked facets are: the band refuses, named so.
    let e = not_picked(undersize_wall_isolation(&at(0.0), std::slice::from_ref(&a), &[], &[&g], &ident(16, 0..8, &[]), -0.3), "soup band");
    assert!(e.to_string().contains("carries no face record"), "{e}");
}

#[test]
fn a_second_solid_flush_beside_the_pick_is_another_wall_and_is_named() {
    // A's east wall in two pieces side by side (y -20 to 0 and 0 to 20),
    // Z 0 to 10, sharing the edge at y 0: of one face they are one wall;
    // of two solids, the second is another wall.
    let east = vec![Point2::new(0.0, -20.0), Point2::new(0.0, 20.0)];
    let mut f = Vec::new();
    for (y0, y1) in [(-20.0, 0.0), (0.0, 20.0)] {
        let (p, q, r, s) = (Point3::new(0.0, y0, 0.0), Point3::new(0.0, y1, 0.0), Point3::new(0.0, y1, 10.0), Point3::new(0.0, y0, 10.0));
        f.push(Triangle::new(p, q, r));
        f.push(Triangle::new(p, r, s));
    }
    let run = |id: &PickIdentity| undersize_wall_isolation(&at(0.0), &[], std::slice::from_ref(&east), &[&f], id, -0.3);
    assert!(run(&all(4)).is_ok(), "every facet picked");
    assert!(run(&ident(4, 1..2, &[(0..4, 0, 0)])).is_ok(), "one face");
    not_picked(run(&ident(4, 1..2, &[(0..2, 0, 0), (2..4, 1, 0)])), "two solids");
    not_picked(run(&ident(4, 0..2, &[])), "a soup, half picked");
    // A record shorter than the facets exempts nothing past its end.
    not_picked(run(&PickIdentity { picked: vec![true; 2], face: vec![Some((0, 0)); 2] }), "a short record");
    // Stacked (B Z 0 to 5 under A Z 5 to 10, A picked): the refusal names
    // B, the flush body.
    let mut s = Vec::new();
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 5.0, 10.0, &mut s);
    walls(&rect(-20.0, -20.0, 0.0, 20.0), 0.0, 5.0, &mut s);
    let a = ring(&rect(-20.0, -20.0, 0.0, 20.0));
    match not_picked(undersize_wall_isolation(&at(2.0), std::slice::from_ref(&a), &[], &[&s], &ident(16, 0..8, &[]), -0.3), "stacked") {
        GenError::At { at, .. } => assert!(at.z < 5.0, "named on the picked wall: {at:?}"),
        e => panic!("no point: {e:?}"),
    }
    // r10 probe TST PlaneOnly: the same stack with its caps (A's bottom and
    // B's top at Z 5), and a forged record that names A's wall and B's wall
    // one face of one solid. The Z 5 edge carries four facets, so the flood
    // stops there: B is another wall. Without the caps it is one band (above).
    let cap = |z: f64, up: bool, f: &mut Vec<Triangle>| {
        let q: Vec<Point3> = rect(-20.0, -20.0, 0.0, 20.0).iter().map(|&(x, y)| Point3::new(x, y, z)).collect();
        for (b, c) in [(1, 2), (2, 3)] {
            f.push(if up { Triangle::new(q[0], q[b], q[c]) } else { Triangle::new(q[0], q[c], q[b]) });
        }
    };
    let (mut t, mut faces) = (s.clone(), Vec::new());
    cap(5.0, false, &mut t);
    cap(5.0, true, &mut t);
    faces.extend((0..8).map(|i| (2 * i..2 * i + 2, 0, (i % 4) as u32)));
    faces.extend([(16..18, 0, 4), (18..20, 0, 5)]);
    let forged = ident(20, 0..8, &faces);
    not_picked(undersize_wall_isolation(&at(2.0), std::slice::from_ref(&a), &[], &[&t], &forged, -0.3), "stacked, forged record");
    not_picked(undersize_wall_isolation(&at(2.0), &[], std::slice::from_ref(&east), &[&t], &forged, -0.05), "stacked east, forged record");
}

/// The ring `pts` (counter-clockwise), its walls Z 0 to 10 all picked, at `leave`.
fn ring_cut(pts: &[(f64, f64)], leave: f64) -> Result<(), GenError> {
    let mut f = Vec::new();
    walls(pts, 0.0, 10.0, &mut f);
    undersize_wall_isolation(&at(0.0), &[ring(pts)], &[], &[&f], &all(f.len()), leave)
}

fn fin(r: Result<(), GenError>, tag: &str) {
    let e = r.expect_err(tag);
    assert!(e.to_string().contains("the picked wall's own far side"), "{tag}: {e}");
}

#[test]
fn a_pick_that_faces_itself_across_a_fin_thinner_than_twice_the_undersize_is_refused() {
    // The pre-check's FIN: a 0.5 mm fin, its top face picked. At -0.3 the
    // undersize on both sides (0.6) would remove it all; main refused at the
    // door. 2u + 0.03 is the bound, pinned on both sides.
    for (t, leave, refused) in [(0.5, -0.3, true), (0.629, -0.3, true), (0.631, -0.3, false), (0.5, -0.05, false), (0.12, -0.05, true)] {
        let r = ring_cut(&rect(-t, -20.0, 0.0, 20.0), leave);
        assert_eq!(r.is_err(), refused, "t {t} leave {leave}: {r:?}");
        if r.is_err() {
            fin(r, &format!("t {t}"));
        }
    }
    // A slot picked from inside faces itself across air, not material.
    let mut slot = Vec::new();
    let o = rect(-0.25, -20.0, 0.25, 20.0);
    let rev: Vec<(f64, f64)> = o.iter().rev().copied().collect();
    walls(&rev, 0.0, 10.0, &mut slot);
    assert!(undersize_wall_isolation(&at(0.0), &[ring(&o)], &[], &[&slot], &all(8), -0.3).is_ok());
    // Below the path the fin is not read.
    let mut f = Vec::new();
    walls(&rect(-0.5, -20.0, 0.0, 20.0), 0.0, 10.0, &mut f);
    assert!(undersize_wall_isolation(&at(10.0), &[ring(&rect(-0.5, -20.0, 0.0, 20.0))], &[], &[&f], &all(8), -0.3).is_ok());
}

#[test]
fn an_ordinary_corner_is_no_tip_and_a_sharp_one_is() {
    // A 40 x 20 rectangle turned through every degree, its corners stored
    // as f32 (as an STL holds them): square only to float noise, never a tip.
    for deg in 0..180 {
        let (s, c) = f64::from(deg).to_radians().sin_cos();
        let pts: Vec<(f64, f64)> = rect(-20.0, -10.0, 20.0, 10.0).iter().map(|&(x, y)| (f64::from((x * c - y * s) as f32), f64::from((x * s + y * c) as f32))).collect();
        for leave in [-0.05, -0.3] {
            assert!(ring_cut(&pts, leave).is_ok(), "{deg} degrees at {leave}");
        }
    }
    // A parallelogram with 85 degree corners is cut.
    let (dx, dy) = (20.0 * 85f64.to_radians().cos(), 20.0 * 85f64.to_radians().sin());
    for leave in [-0.05, -0.3] {
        assert!(ring_cut(&[(0.0, 0.0), (40.0, 0.0), (40.0 + dx, dy), (dx, dy)], leave).is_ok(), "85 degrees at {leave}");
    }
    // A tip whose offsets meet beyond the reach (u / sin(θ/2) against
    // 2u + 0.03): at -0.3 the bound is 56.9 degrees, pinned on both sides.
    let tip = |deg: f64| {
        let h = deg.to_radians() / 2.0;
        vec![(0.0, 0.0), (-30.0 * h.cos(), 30.0 * h.sin()), (-30.0 * h.cos(), -30.0 * h.sin())]
    };
    fin(ring_cut(&tip(56.0), -0.3), "56 degrees");
    assert!(ring_cut(&tip(58.0), -0.3).is_ok(), "58 degrees");
    fin(ring_cut(&tip(20.0), -0.05), "20 degrees");
}

/// Two upright facets from `p` to `q`, faced to the right of `p -> q`.
fn upright(p: P, q: P) -> [Triangle; 2] {
    let (a, b, c, d) = (Point3::new(p.0, p.1, 0.0), Point3::new(q.0, q.1, 0.0), Point3::new(q.0, q.1, 10.0), Point3::new(p.0, p.1, 10.0));
    [Triangle::new(a, b, c), Triangle::new(a, c, d)]
}

#[test]
fn two_facets_square_to_float_noise_are_not_opposed() {
    // A wall faced +x and one faced +y, 0.07 mm apart across a cut corner:
    // their normals 1e-9 past square are not opposed, 1e-3 past are.
    let a = upright((0.0, -10.0), (0.0, -0.05));
    for (tilt, opposed) in [(1e-9, false), (1e-3, true)] {
        let b = upright((-0.05, 0.0), (-10.0, -10.0 * tilt));
        let part = [a[0], b[0]];
        let got = faces_itself(&part, &[true, true], -1.0, 0.63, 0.3);
        assert_eq!(got.is_some(), opposed, "tilt {tilt}: {got:?}");
    }
}

#[test]
fn a_fin_needs_each_facet_behind_the_other() {
    // `a` faced +x; `b` 0.1 mm behind it (x -0.1 to -0.3) faced
    // (-0.6, 0.8), opposed to `a`, but `a` stands in front of `b`: air
    // between them, no fin - in either order.
    let a = upright((0.0, 0.0), (0.0, 10.0));
    let b = upright((-0.1, 3.075), (-0.3, 2.925));
    assert!(dot(((a[0].normal()).x, a[0].normal().y), (b[0].normal().x, b[0].normal().y)) < -0.5);
    assert_eq!(faces_itself(&[a[0], b[0]], &[true, true], -1.0, 0.63, 0.3), None);
    assert_eq!(faces_itself(&[b[0], a[0]], &[true, true], -1.0, 0.63, 0.3), None);
    // Faced (-0.6, -0.8) instead, `b` is behind `a` and `a` behind `b`.
    let b = upright((-0.3, 3.075), (-0.1, 2.925));
    assert!(faces_itself(&[a[0], b[0]], &[true, true], -1.0, 0.63, 0.3).is_some());
}
