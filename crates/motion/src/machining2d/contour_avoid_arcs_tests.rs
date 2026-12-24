//! Unit pins of `contour_avoid_arcs` (#8664): the far arcs of a cut piece
//! stay, a kept arc keeps the margin over the least chord gap, and an arc
//! that dips into the keep-out goes to its chords. Each gap is sampled here
//! independently of the exact gap under test.
//! Provenance: our own test geometry; no vendor material.

use super::*;
use crate::geo2d::Loop;

const TOL: f64 = 0.01;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
    let pts = vec![
        Point2::new(x0, y0),
        Point2::new(x1, y0),
        Point2::new(x1, y1),
        Point2::new(x0, y1),
    ];
    Region::new(vec![Loop::new(pts).expect("loop")]).expect("region")
}

/// `n + 1` points on the circle about `c` of radius `r`, from `a0` to `a1` (radians).
fn arc_pts(c: Point2, r: f64, a0: f64, a1: f64, n: usize) -> Vec<Point2> {
    (0..=n)
        .map(|k| a0 + (a1 - a0) * k as f64 / n as f64)
        .map(|a| Point2::new(c.x + r * a.cos(), c.y + r * a.sin()))
        .collect()
}

/// The gap of a point to the edges of `ko`, by brute force.
fn gap(q: Point2, ko: &Region) -> f64 {
    edges(ko)
        .map(|(c, d)| pt_seg(q, c, d))
        .fold(f64::INFINITY, f64::min)
}

/// Walk `segs` from `from` and give the least sampled gap of each arc
/// (0.1 µm steps), checking that the walk ends on `end`.
fn arc_gaps(from: Point2, segs: &[Seg], ko: &Region, end: Point2) -> Vec<f64> {
    let mut at = from;
    let mut out = Vec::new();
    for s in segs {
        match s {
            Seg::Line(qs) => at = *qs.last().expect("a line has points"),
            Seg::Arc { center, ccw, to } => {
                let rad = dist(at, *center);
                let a0 = (at.y - center.y).atan2(at.x - center.x);
                let a1 = (to.y - center.y).atan2(to.x - center.x);
                let dir = if *ccw { 1.0 } else { -1.0 };
                let sweep = (dir * (a1 - a0)).rem_euclid(TAU);
                let n = ((sweep * rad / 1e-4).ceil() as usize).max(8);
                let g = (0..=n)
                    .map(|k| a0 + dir * sweep * k as f64 / n as f64)
                    .map(|a| {
                        gap(
                            Point2::new(center.x + rad * a.cos(), center.y + rad * a.sin()),
                            ko,
                        )
                    })
                    .fold(f64::INFINITY, f64::min);
                out.push(g);
                at = *to;
            }
        }
    }
    assert_eq!(at, end, "the walk ends on the piece's last vertex");
    out
}

#[test]
fn a_circle_piece_cut_by_a_keep_out_keeps_its_far_arcs() {
    // A ring of R5 cut at angle 0 by a keep-out on its rim: the piece
    // runs from 10° to 350°, both ends 0.37 mm from the keep-out.
    let ko = rect(4.5, -0.5, 6.0, 0.5);
    let poly = arc_pts(
        Point2::new(0.0, 0.0),
        5.0,
        10f64.to_radians(),
        350f64.to_radians(),
        340,
    );
    for air_left in [Some(true), Some(false), None] {
        let walk =
            keep_clear_arcs(&poly, &ko, TOL, air_left).expect("the walk follows the piece");
        let gaps = arc_gaps(poly[0], &walk, &ko, poly[poly.len() - 1]);
        assert!(
            gaps.len() >= 2,
            "{air_left:?}: the far rim stays arcs, got {walk:?}"
        );
        let lines: usize = walk
            .iter()
            .map(|s| if let Seg::Line(q) = s { q.len() } else { 0 })
            .sum();
        assert!(
            lines <= 20,
            "{air_left:?}: only the chords beside the keep-out stay lines, got {lines}"
        );
    }
}

#[test]
fn a_kept_arc_stays_the_margin_further_than_the_nearest_chord() {
    // A wide arc that sags to 0.03 mm over a keep-out below it: the
    // chords near the bottom stay lines, and each kept arc keeps the
    // piece's least chord gap plus the margin.
    let ko = rect(-20.0, -10.0, 20.0, 0.0);
    let r = 60.0;
    let c = Point2::new(0.0, r + 0.03);
    let poly = arc_pts(c, r, 235f64.to_radians(), 305f64.to_radians(), 700);
    let least = chain_gap(&poly, &ko);
    assert!(
        (least - 0.03).abs() < 1e-3,
        "the chain's least gap is the sag, got {least}"
    );
    for air_left in [Some(true), Some(false), None] {
        let walk =
            keep_clear_arcs(&poly, &ko, TOL, air_left).expect("the walk follows the piece");
        let gaps = arc_gaps(poly[0], &walk, &ko, poly[poly.len() - 1]);
        assert!(!gaps.is_empty(), "{air_left:?}: the far ends stay arcs");
        for g in gaps {
            assert!(
                g >= least + 0.05 - 1e-6,
                "{air_left:?}: an arc {g} mm from the keep-out, least chord {least}"
            );
        }
    }
}

#[test]
fn an_arc_that_dips_into_or_near_the_keep_out_goes_to_its_chords() {
    // Three points on R10 from 60° to 120°: the arc bows 0.34 mm past
    // its first chord, into a keep-out that the chords clear by 0.18 mm.
    let c = Point2::new(0.0, -10.0);
    let poly = arc_pts(c, 10.0, 60f64.to_radians(), 120f64.to_radians(), 2);
    let ko = rect(2.4, -0.45, 2.8, -0.2);
    assert!(
        chain_gap(&poly, &ko) > 0.15,
        "the chords clear the keep-out"
    );
    let walk = [Seg::Arc {
        center: c,
        ccw: true,
        to: poly[2],
    }];
    assert_eq!(
        keep_arcs(&poly, &walk, &ko, 0.0),
        Some(vec![Seg::Line(poly[1..].to_vec())])
    );
    let far = rect(-1.0, 20.0, 1.0, 25.0);
    assert_eq!(
        keep_arcs(&poly, &walk, &far, 0.0),
        Some(walk.to_vec()),
        "a clear arc stays"
    );
    assert!(
        arc_gap(poly[0], c, true, poly[2], &ko) == 0.0,
        "the exact gap of a crossing arc is 0"
    );
    // A keep-out just past the arc: the arc clears it by 0.04 mm and the
    // chords by 0.38 mm, so a floor of 0.3 mm sends the arc to its chords.
    let close = rect(2.4, -0.25, 2.8, 0.5);
    let exact = arc_gap(poly[0], c, true, poly[2], &close);
    let sampled = arc_gaps(poly[0], &walk, &close, poly[2])[0];
    assert!((exact - sampled).abs() < 1e-6, "exact {exact}, sampled {sampled}");
    assert!((exact - 0.04).abs() < 0.01, "the arc clears it by {exact}");
    assert_eq!(
        keep_arcs(&poly, &walk, &close, 0.3),
        Some(vec![Seg::Line(poly[1..].to_vec())]),
        "a clear arc nearer than the floor goes to its chords"
    );
    assert_eq!(keep_arcs(&poly, &walk, &close, 0.03), Some(walk.to_vec()), "under the floor it stays");
    let chords = chain_gap(&poly, &close);
    assert!((chords - 0.38).abs() < 0.01, "the nearest chord point is inside a chord: {chords}");
    let short = [Seg::Line(vec![poly[1]])];
    assert_eq!(keep_arcs(&poly, &short, &close, 0.0), None, "a walk that stops short of the piece's end");
}
