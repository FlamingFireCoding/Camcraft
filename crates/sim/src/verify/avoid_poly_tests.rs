//! Pin of `dilate_slack` (#8738): the most a dilated polygon reaches past
//! the true disk dilation, for each radius up to the bound's own.
//! Provenance: our own test geometry; no vendor material.

use super::*;

/// The farthest a vertex of `poly` lies from the segment `a`-`b`.
fn reach(poly: &Region, a: Point2, b: Point2) -> f64 {
    let (ex, ey) = (b.x - a.x, b.y - a.y);
    let len2 = ex * ex + ey * ey;
    poly.loops()
        .iter()
        .flat_map(|l| l.points().iter().copied())
        .map(|p| {
            let t = if len2 > 0.0 { (((p.x - a.x) * ex + (p.y - a.y) * ey) / len2).clamp(0.0, 1.0) } else { 0.0 };
            (p.x - a.x - ex * t).hypot(p.y - a.y - ey * t)
        })
        .fold(0.0, f64::max)
}

#[test]
fn a_dilated_polygon_reaches_past_its_disk_by_no_more_than_the_slack() {
    // A point and a segment, radii 0.0015 to 100 mm: each vertex lies on
    // the circumscribed circle, so the farthest one is the polygon's reach.
    let (a, b) = (Point2::new(0.0, 0.0), Point2::new(7.0, 3.0));
    let mut worst: f64 = 0.0;
    for k in 0..=400 {
        let rad = 0.0015 * (100.0_f64 / 0.0015).powf(f64::from(k) / 400.0);
        for hull in [vec![a], vec![a, b]] {
            let poly = dilate_convex_xy(&hull, rad).expect("dilates").expect("a polygon");
            let over = reach(&poly, a, *hull.last().expect("a point")) - rad;
            assert!(over <= dilate_slack(rad) + 1e-12, "rad {rad}: {over} past the disk, slack {}", dilate_slack(rad));
            worst = worst.max(over / dilate_slack(rad));
        }
    }
    // The bound is tight for a large radius: within 1 % of the reach.
    let over = reach(&dilate_convex_xy(&[a], 64.02).expect("dilates").expect("a polygon"), a, a) - 64.02;
    assert!(over > 0.079 && over > 0.99 * dilate_slack(64.02), "R64.02: {over}, slack {}", dilate_slack(64.02));
    assert!(worst > 0.99, "the bound is reached, worst {worst}");
}
