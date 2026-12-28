//! The gaps of a whole tool to "Do not touch" items (#8807).
//! Provenance: closed forms of elementary geometry, and the item law itself
//! as a second reader; our own cases, no vendor source consulted.

use super::super::{AvoidItem, avoid_hits};
use super::*;
use crate::cl::{ArcMove, ArcPlane, MoveKind, Toolpath};
use crate::geometry::{Point3, Triangle};
use crate::verify::{Cutter, ToolGeom};

/// Flutes of radius 3 mm up to 40 mm, a shank of 5 mm up to 70 mm, a holder
/// of 14 mm up to 90 mm.
fn spec(boxes: &[([f64; 3], [f64; 3])]) -> AvoidSpec {
    let tool = ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 40.0, shank_radius: 5.0, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 };
    AvoidSpec { items: boxes.iter().map(|&(lo, hi)| AvoidItem { label: "item".into(), tris: facets(lo, hi), edges: vec![] }).collect(), cutter: Cutter::flat(&tool), clearance: 0.5 }
}

fn facets(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([lo[0], hi[0]][i & 1], [lo[1], hi[1]][(i >> 1) & 1], [lo[2], hi[2]][(i >> 2) & 1]);
    let quad = |a, b, c, d| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)].concat()
}

fn feed(a: [f64; 3], b: [f64; 3]) -> Move {
    let [from, to] = [a, b].map(|p| Point3::new(p[0], p[1], p[2]));
    Move { kind: MoveKind::Feed, from, to, feed: Some(500.0), arc: None, axis: None, rotary: None }
}

fn half_turn(from: [f64; 3], to: [f64; 3], (cx, cy): (f64, f64)) -> Move {
    let arc = Some(ArcMove { center: crate::geo2d::Point2::new(cx, cy), ccw: true, plane: ArcPlane::Xy });
    Move { arc, ..feed(from, to) }
}

fn gap(s: &AvoidSpec, path: &[Move], n: usize) -> f64 {
    s.gaps(path).expect("each gap can be read").items[n].1
}

/// Boxes from X10 on beside a feed along X0, tip at Z0.
#[test]
fn each_part_of_the_tool_has_its_gap() {
    let path = [feed([0.0, -5.0, 0.0], [0.0, 5.0, 0.0])];
    for (what, lo, hi, want) in [
        ("beside the flutes", [10.0, -1.0, -5.0], [12.0, 1.0, 20.0], 7.0),
        ("beside the shank", [10.0, -1.0, 45.0], [12.0, 1.0, 50.0], 5.0),
        ("under the holder", [10.0, -1.0, 45.0], [12.0, 1.0, 68.0], 2.0),
        ("under the tip", [-1.0, -1.0, -9.0], [1.0, 1.0, -1.5], 1.5),
        ("over the holder", [-1.0, -1.0, 94.0], [1.0, 1.0, 99.0], 4.0),
        ("beside and under the tip", [6.0, -1.0, -9.0], [8.0, 1.0, -4.0], 5.0),
        ("past the end of the feed", [-1.0, 12.0, -5.0], [1.0, 14.0, 20.0], 4.0),
    ] {
        let read = gap(&spec(&[(lo, hi)]), &path, 0);
        assert!(read >= want - 1e-9 && read <= want + GAP_EPS, "{what}: {read}, not {want}");
    }
}

/// A picked edge has no facets: beside the flutes, and under the holder.
#[test]
fn a_picked_edge_has_its_gap() {
    for (z, want) in [(20.0, 7.0), (68.0, 2.0)] {
        let mut s = spec(&[]);
        s.items.push(AvoidItem { label: "edge".into(), tris: vec![], edges: vec![([10.0, -1.0, z], [10.0, 1.0, z])] });
        let read = gap(&s, &[feed([0.0, -5.0, 0.0], [0.0, 5.0, 0.0])], 0);
        assert!(read >= want - 1e-9 && read <= want + GAP_EPS, "an edge at Z{z}: {read}, not {want}");
    }
}

/// The tip goes round a circle of radius 5 mm; the item is outside of it, at
/// 22.5 degrees, in the middle of a chord of an eighth of the circle.
#[test]
fn an_arc_is_read_on_its_circle_and_not_on_its_chord() {
    let (y, x) = 22.5_f64.to_radians().sin_cos();
    let (x, y) = (20.0 * x, 20.0 * y);
    let s = spec(&[([x, y, -5.0], [x + 1.0, y + 1.0, 5.0])]);
    let path = [half_turn([5.0, 0.0, 0.0], [-5.0, 0.0, 0.0], (0.0, 0.0)), half_turn([-5.0, 0.0, 0.0], [5.0, 0.0, 0.0], (0.0, 0.0))];
    assert!((gap(&s, &path, 0) - 12.0).abs() < 2e-4, "{}", gap(&s, &path, 0));
}

/// The item law reports a hit at a clearance over the gap, and none under it.
#[test]
fn the_item_law_reads_the_same_gaps() {
    let mut n = 7_u64;
    let mut next = |lo: f64, hi: f64| {
        n = n.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + (hi - lo) * ((n >> 33) as f64 / (1_u64 << 31) as f64)
    };
    let mut seen = 0;
    for case in 0..200 {
        let lo = [next(-25.0, 20.0), next(-25.0, 20.0), next(-30.0, 80.0)];
        let mut s = spec(&[(lo, [lo[0] + next(0.5, 6.0), lo[1] + next(0.5, 6.0), lo[2] + next(0.5, 30.0)])]);
        let z = next(-3.0, 3.0);
        let path = [feed([5.0, -9.0, 4.0], [5.0, 0.0, 4.0]), half_turn([5.0, 0.0, 4.0], [-5.0, 0.0, z], (0.0, 0.0)), feed([-5.0, 0.0, z], [next(-9.0, 9.0), 9.0, z])];
        let read = gap(&s, &path, 0);
        if read < 0.05 {
            continue;
        }
        seen += 1;
        for (off, hit) in [(-0.01, false), (0.01, true)] {
            s.clearance = read + off;
            let hits = avoid_hits(&Toolpath::new(path.to_vec()), &s, 1e-4).expect("the item law reads the case");
            assert_eq!(!hits.is_empty(), hit, "case {case}: the gap {read}, clearance {off} from it");
        }
    }
    assert!(seen > 100, "{seen} cases with a gap");
}

/// The path is 1 mm beside the first item and 5 mm beside the second one.
#[test]
fn nearer_is_read_item_by_item() {
    let s = spec(&[([4.0, -20.0, -5.0], [6.0, -18.0, 5.0]), ([8.0, 18.0, -5.0], [9.0, 20.0, 5.0])]);
    let gaps = s.gaps(&[feed([0.0, -20.0, 0.0], [0.0, 20.0, 0.0])]).expect("each gap can be read");
    let at = |x: f64, y: f64| gaps.nearer(&[feed([x, y, 0.0], [x, y + 1.0, 0.0])]);
    assert!(!at(0.0, 18.0), "as near as the path");
    assert!(at(0.1, 18.0), "nearer to the second item, though the path is nearer to the first");
    assert!(!at(-0.1, 18.0) && !at(3.0, 0.0), "less near to each item");
    assert!(at(0.1, -20.0), "nearer to the first item");
}

#[test]
fn a_gap_that_cannot_be_read_is_none() {
    let (path, item) = ([feed([0.0; 3], [1.0, 0.0, 0.0])], ([8.0, 0.0, 0.0], [9.0, 1.0, 1.0]));
    assert!(spec(&[item]).gaps(&path).is_some() && spec(&[]).gaps(&path).is_some());
    assert!(spec(&[([f64::NAN, 0.0, 0.0], [9.0, 1.0, 1.0])]).gaps(&path).is_none());
    assert!(spec(&[item]).gaps(&[feed([0.0; 3], [f64::INFINITY, 0.0, 0.0])]).is_none());
    let mut s = spec(&[item]);
    s.cutter.radius = f64::NAN;
    assert!(s.gaps(&path).is_none());
}
