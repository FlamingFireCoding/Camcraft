//! Unit pins of `contour_avoid_arcs` (#8664): the far chords of a cut piece
//! become arcs, a new arc keeps the margin over the walk's least gap to each
//! item's own keep-out (#8738), an arc that dips into the keep-out goes to its
//! chords, and the arcs of the walk stay. Each gap is sampled here
//! independently of the exact gap under test.
//! Provenance: our own test geometry; no vendor material.

use std::f64::consts::FRAC_PI_2;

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

/// The walk of `poly` along its chords only.
fn chords(poly: &[Point2]) -> Vec<Seg> {
    vec![Seg::Line(poly[1..].to_vec())]
}

/// The gap of a point to the edges of `ko`, by brute force.
fn gap(q: Point2, ko: &Region) -> f64 {
    edges(ko)
        .map(|(c, d)| pt_seg(q, c, d))
        .fold(f64::INFINITY, f64::min)
}

/// Walk `segs` from `from` and give the least sampled gap of each arc
/// (0.1 µm steps) to `ko`, checking that the walk ends on `end`.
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
            refit(poly[0], &chords(&poly), &ko, (std::slice::from_ref(&ko), GAP_MARGIN), TOL, air_left, &|_, _| true).expect("the walk follows the piece");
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
            refit(poly[0], &chords(&poly), &ko, (std::slice::from_ref(&ko), GAP_MARGIN), TOL, air_left, &|_, _| true).expect("the walk follows the piece");
        let gaps = arc_gaps(poly[0], &walk, &ko, poly[poly.len() - 1]);
        assert!(!gaps.is_empty(), "{air_left:?}: the far ends stay arcs");
        for g in gaps {
            assert!(
                g >= least + 0.05 - 1e-6,
                "{air_left:?}: an arc {g} mm from the keep-out, least chord {least}"
            );
        }
        // "Near" holds the tolerance too: each chord under a kept arc
        // clears the keep-out by the floor plus the tolerance (the keep-out
        // is flat, so a chord's gap is that of its lower end).
        for g in arc_chord_gaps(&poly, &walk, &ko) {
            assert!(
                g >= least + 0.05 + TOL - 1e-9,
                "{air_left:?}: a chord {g} mm from the keep-out lies under a kept arc"
            );
        }
    }
}

/// The least vertex gap of the chords under each arc of `walk` on `poly`.
fn arc_chord_gaps(poly: &[Point2], walk: &[Seg], ko: &Region) -> Vec<f64> {
    let mut i = 0usize;
    let mut out = Vec::new();
    for s in walk {
        let to = match s {
            Seg::Line(qs) => *qs.last().expect("a line has points"),
            Seg::Arc { to, .. } => *to,
        };
        let j = (i + 1..poly.len()).find(|&k| poly[k] == to).expect("on the piece");
        if matches!(s, Seg::Arc { .. }) {
            out.push(poly[i..=j].iter().map(|&q| gap(q, ko)).fold(f64::INFINITY, f64::min));
        }
        i = j;
    }
    out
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
        keep_arcs(&poly, &walk, &ko, (std::slice::from_ref(&ko), &[0.0]), &|_, _| true),
        Some(vec![Seg::Line(poly[1..].to_vec())])
    );
    let far = rect(-1.0, 20.0, 1.0, 25.0);
    assert_eq!(
        keep_arcs(&poly, &walk, &far, (std::slice::from_ref(&far), &[0.0]), &|_, _| false),
        Some(vec![Seg::Line(poly[1..].to_vec())]),
        "an arc that fails the 3D test goes to its chords"
    );
    assert_eq!(
        keep_arcs(&poly, &walk, &far, (std::slice::from_ref(&far), &[0.0]), &|_, _| true),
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
        keep_arcs(&poly, &walk, &close, (std::slice::from_ref(&close), &[0.3]), &|_, _| true),
        Some(vec![Seg::Line(poly[1..].to_vec())]),
        "a clear arc nearer than the floor goes to its chords"
    );
    assert_eq!(keep_arcs(&poly, &walk, &close, (std::slice::from_ref(&close), &[0.03]), &|_, _| true), Some(walk.to_vec()), "under the floor it stays");
    let chords = chain_gap(&poly, &close);
    assert!((chords - 0.38).abs() < 0.01, "the nearest chord point is inside a chord: {chords}");
    let short = [Seg::Line(vec![poly[1]])];
    assert_eq!(keep_arcs(&poly, &short, &close, (std::slice::from_ref(&close), &[0.0]), &|_, _| true), None, "a walk that stops short of the piece's end");
}

#[test]
fn an_arc_beside_a_second_item_keeps_that_items_own_least_chord_gap() {
    // #8738: a ring of R5 cut at 0° by item A's keep-out, and a face of
    // item B's 0.2 mm past the rim: at 180°, or at 90° where B's keep-out
    // joins A's into one loop. A's floor is 0.05 mm; B's own is 0.25 mm.
    // An arc beside B bows toward it, so it must keep B's floor, not A's.
    let a = rect(4.5, -0.5, 6.0, 0.5);
    let apart = (a.clone(), rect(-6.0, -1.0, -5.2, 1.0));
    let joined_a = rect(4.5, -0.5, 6.0, 0.5).union(&rect(5.5, -0.5, 12.0, 6.0)).expect("A");
    let joined = (joined_a, rect(-3.0, 5.2, 12.0, 8.0));
    // The piece's ends lie on A's keep-out, as a cut piece's do.
    let end = 0.1f64.asin();
    let poly = arc_pts(Point2::new(0.0, 0.0), 5.0, end, TAU - end, 340);
    for (n, (a, b)) in [apart, joined].into_iter().enumerate() {
        let ko = a.union(&b).expect("union");
        assert_eq!(ko.loops().len(), 2 - n, "case {n}: loops of the union");
        let items = [a, b];
        for air_left in [Some(true), Some(false), None] {
            let walk = refit(poly[0], &chords(&poly), &ko, (&items, GAP_MARGIN), TOL, air_left, &|_, _| true)
                .expect("the walk follows the piece");
            assert!(
                walk.iter().any(|s| matches!(s, Seg::Arc { .. })),
                "case {n} {air_left:?}: the rim away from both stays arcs"
            );
            for it in &items {
                // The piece's least chord gap to this item's keep-out, sampled.
                let least = poly
                    .windows(2)
                    .flat_map(|w| {
                        (0..=64).map(move |k| {
                            let t = k as f64 / 64.0;
                            Point2::new(w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t)
                        })
                    })
                    .map(|q| gap(q, it))
                    .fold(f64::INFINITY, f64::min);
                for g in arc_gaps(poly[0], &walk, it, poly[poly.len() - 1]) {
                    assert!(
                        g >= least + 0.05 - 1e-6,
                        "case {n} {air_left:?}: an arc {g} mm from an item whose least chord is {least}"
                    );
                }
            }
        }
    }
}

#[test]
fn an_arc_apex_under_a_long_keep_out_edge_reads_its_interior_gap() {
    // An R10 arc whose apex is 0.03 mm under a 20 mm keep-out edge while
    // its ends are 0.5 mm below it: the nearest point is the foot of the
    // center on the edge, inside both the arc and the edge.
    let c = Point2::new(0.0, 0.0);
    let h = 0.953f64.acos();
    let poly = arc_pts(c, 10.0, FRAC_PI_2 - h, FRAC_PI_2 + h, 1);
    let ko = rect(-10.0, 10.03, 10.0, 15.0);
    let walk = [Seg::Arc { center: c, ccw: true, to: poly[1] }];
    let exact = arc_gap(poly[0], c, true, poly[1], &ko);
    let sampled = arc_gaps(poly[0], &walk, &ko, poly[1])[0];
    assert!((exact - 0.03).abs() < 1e-9, "the apex gap, got {exact}");
    assert!((exact - sampled).abs() < 1e-6, "exact {exact}, sampled {sampled}");
    assert!((chain_gap(&poly, &ko) - 0.5).abs() < 1e-3, "the chord clears it by 0.5 mm");
    assert_eq!(
        keep_arcs(&poly, &walk, &ko, (std::slice::from_ref(&ko), &[0.05]), &|_, _| true),
        Some(vec![Seg::Line(poly[1..].to_vec())]),
        "at a floor of 0.05 mm the arc goes to its chord"
    );
}

#[test]
fn a_chain_inside_a_keep_out_has_no_gap_but_one_in_its_hole_does() {
    // A chain wholly inside a keep-out crosses no edge, yet its gap is 0.
    // In the hole of a ring keep-out it is outside, 4 mm from the hole.
    let ko = rect(-10.0, -10.0, 10.0, 10.0);
    let chain = [Point2::new(-1.0, 0.0), Point2::new(1.0, 0.0)];
    assert_eq!(chain_gap(&chain, &ko), 0.0, "inside the keep-out");
    let ring = ko.difference(&rect(-5.0, -5.0, 5.0, 5.0)).expect("a ring");
    assert!((chain_gap(&chain, &ring) - 4.0).abs() < 1e-9, "in the hole");
}

#[test]
fn an_arc_of_the_walk_stays_and_counts_in_its_least_gap() {
    // A ring of R5 whose walk has an arc from 20° to 100° and chords from
    // there to 340°. One keep-out in two parts: 0.03 mm past the rim at 60°,
    // beside that arc, and 0.06 mm past it at 180°, beside the chords. The
    // floor is 0.03 + 0.05 mm, so the chords at 180° stay lines.
    let c = Point2::new(0.0, 0.0);
    let poly = arc_pts(c, 5.0, 20f64.to_radians(), 340f64.to_radians(), 320);
    let arc = Seg::Arc { center: c, ccw: true, to: poly[80] };
    let walk = vec![arc.clone(), Seg::Line(poly[81..].to_vec())];
    let at = |deg: f64, gap: f64| {
        let (r, a) = (5.0 + gap + 0.5, deg.to_radians());
        let hull = arc_pts(Point2::new(r * a.cos(), r * a.sin()), 0.5, 0.0, TAU * 63.0 / 64.0, 63);
        Region::new(vec![Loop::new(hull).expect("loop")]).expect("region")
    };
    let ko = at(60.0, 0.03).union(&at(180.0, 0.06)).expect("two parts");
    let least = walk_gap(poly[0], &walk, &ko);
    assert!((least - 0.03).abs() < 2e-3, "the arc is the nearest place, got {least}");
    let out = refit(poly[0], &walk, &ko, (std::slice::from_ref(&ko), GAP_MARGIN), TOL, None, &|_, _| true).expect("the walk");
    assert_eq!(out[0], arc, "the walk's own arc stays, also inside the margin");
    let new = arc_gaps(poly[80], &out[1..], &ko, poly[320]);
    assert!(!new.is_empty(), "the far chords become arcs");
    assert!(new.iter().all(|&g| g >= least + 0.05 - 1e-6), "a new arc keeps the walk's own floor: {new:?}");
    let beside = |q: &Point2| q.x < 0.0 && (q.y / q.x).abs() < 0.01;
    assert!(out.iter().any(|s| matches!(s, Seg::Line(q) if q.iter().any(beside))), "the chords at 180° stay");
}
