//! Pins of the 3D gap (#8738): the gap that the bisection reads beside an
//! upright and a sloped item, against the closed form, and the input of the
//! pre-read of #8738: a wedge with one upright wall and one sloped face
//! through the tip plane. In the plane its sloped side is the nearest, but in
//! 3D the wall is, so an arc on the wall side passed the plane test and came
//! nearer to the item than the walk.
//! Provenance: our own test geometry; no vendor material.

use super::super::{GAP_MARGIN, ItemKeepouts, refit, refit_chords};
use super::*;
use crate::geometry::Triangle;
use crate::tools::ToolGeom;
use camcraft_sim::verify::{AvoidItem, Cutter};

const R: f64 = 3.0;
const PAD: f64 = 0.02;

/// A long wedge along Y with the tip plane at Z 0: an upright wall at X 0 from
/// Z -20 to Z 5, and a face that leaves (`w`, Z 0) with `slope` mm of X for
/// each mm down, from Z 5 to Z -20.
fn wedge(w: f64, slope: f64) -> AvoidSpec {
    wedge_at(0.0, w, slope)
}

/// [`wedge`] with its wall at X `x0`.
fn wedge_at(x0: f64, w: f64, slope: f64) -> AvoidSpec {
    let p = |x: f64, y: f64, z: f64| Point3::new(x0 + x, y, z);
    let quad = |a: Point3, b: Point3, c: Point3, d: Point3| [Triangle::new(a, b, c), Triangle::new(a, c, d)];
    let (top, foot) = (w - 5.0 * slope, w + 20.0 * slope);
    assert!(top > 0.0, "the sloped face stays clear of the wall");
    let tris = [
        quad(p(0.0, -100.0, -20.0), p(0.0, -100.0, 5.0), p(0.0, 100.0, 5.0), p(0.0, 100.0, -20.0)),
        quad(p(top, -100.0, 5.0), p(foot, -100.0, -20.0), p(foot, 100.0, -20.0), p(top, 100.0, 5.0)),
        quad(p(0.0, -100.0, 5.0), p(top, -100.0, 5.0), p(top, 100.0, 5.0), p(0.0, 100.0, 5.0)),
    ]
    .concat();
    let cutter = Cutter::flat(&ToolGeom {
        radius: R,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: R,
        shank_len: 30.0,
        holder_radius: R,
        holder_len: 20.0,
    });
    AvoidSpec { items: vec![AvoidItem { label: "W".into(), tris, edges: vec![] }], cutter, clearance: 1.0 }
}

/// The tool at `x`, cutting 10 mm along Y at Z 0.
fn along(x: f64) -> Toolpath {
    path(Point2::new(x, -5.0), 0.0, &Seg::Line(vec![Point2::new(x, 5.0)]))
}

#[test]
fn the_gap_is_the_true_one_beside_a_wall_and_beside_a_slope() {
    // Beside the wall: the X distance less the radius. Beside the slope: the
    // tool's bottom edge, `d` from the face in X, is `d / hypot(1, slope)`
    // from the sloped plane.
    for slope in [0.25, 1.0, 2.0] {
        let spec = wedge(20.0, slope);
        for d in [0.4, 1.0, 1.7, 6.0] {
            let wall = gap_of(&spec, &along(-R - d)).expect("the wall's gap");
            assert!((wall - d).abs() < 3e-6, "slope {slope}: the wall at {d} reads {wall}");
            let want = d / 1f64.hypot(slope);
            let face = gap_of(&spec, &along(20.0 + R + d)).expect("the face's gap");
            assert!((face - want).abs() < 3e-6, "slope {slope}: the face at {d} reads {face}, not {want}");
        }
    }
}

#[test]
fn an_arc_on_the_wall_side_of_a_sloped_item_comes_no_nearer_than_the_walk() {
    // The walk goes along the sloped side, 0.001 mm off the keep-out, then
    // round and up the wall side, whose chords are the nearest place in 3D:
    // 0.09 mm more than the clearance. Their arc bows 0.0099 mm to the wall.
    let spec = wedge(8.0, 1.0);
    let ko = spec.keepout_region(0.0, 0.0, PAD).expect("the keep-out");
    let xs = || ko.loops().iter().flat_map(|l| l.points().iter()).filter(|p| p.y.abs() < 101.0).map(|p| p.x);
    let (left, right) = (xs().fold(f64::INFINITY, f64::min), xs().fold(f64::NEG_INFINITY, f64::max));
    let mut poly = vec![Point2::new(right + 0.001, -20.0), Point2::new(right + 0.001, 20.0)];
    poly.extend([Point2::new(right + 0.001, 160.0), Point2::new(left - 40.0, 160.0)]);
    // An arc of R60 whose chords sag 0.0099 mm, with its chords' middle at
    // clearance + 0.09 mm from the wall.
    let (rad, sag) = (60.0, 0.0099);
    let half = (1.0f64 - sag / rad).acos();
    let c = Point2::new(-(R + 1.09) + sag - rad, 0.0);
    poly.extend([3.0, 1.0, -1.0, -3.0].map(|k: f64| Point2::new(c.x + rad * (k * half).cos(), rad * (k * half).sin())));
    poly.push(Point2::new(left - 40.0, -40.0));
    let walk = [Seg::Line(poly[1..].to_vec())];
    let mut items = ItemKeepouts::default();
    items.at(0.0, PAD);
    let parts = items.get(&spec).expect("the item");
    let kos = std::slice::from_ref(&ko);
    let least = |from: Point2, segs: &[Seg]| {
        let mut b = PathBuilder::new(Point3::new(from.x, from.y, 0.0));
        push_segs(&mut b, segs, 0.0, 1.0);
        gap_of(&spec, &b.finish()).expect("a gap")
    };
    let main = least(poly[0], &walk);
    let arcs = |w: &[Seg]| w.iter().filter(|s| matches!(s, Seg::Arc { .. })).count();
    // The plane test alone lets the arc through, and it is the nearest place.
    let plane = refit(poly[0], &walk, &ko, (kos, GAP_MARGIN), 0.01, None, &|_, _| true).expect("the walk");
    assert!(arcs(&plane) > 0, "the wall side passes the plane test: {plane:?}");
    assert!(least(poly[0], &plane) < main - 0.005, "and is nearer to the item in 3D");
    // With the 3D test the walk stays.
    let out = refit_chords(poly[0], &walk, &ko, parts, 0.01, None).unwrap_or(walk.to_vec());
    assert!(least(poly[0], &out) >= main - 2e-6, "the walk's least gap {main} is kept");
}

/// An arc of R60 along Y whose middle is `d` from the wall at X `x0`, on the
/// wall's side, bowed to the wall; with its first point.
fn bowed(x0: f64, d: f64) -> (Point2, Seg) {
    let c = Point2::new(x0 - R - d - 60.0, 0.0);
    let end = |a: f64| Point2::new(c.x + 60.0 * a.cos(), 60.0 * a.sin());
    (end(-0.03), Seg::Arc { center: c, ccw: true, to: end(0.03) })
}

#[test]
fn an_arc_is_kept_up_to_the_gap_of_the_walk_to_each_item() {
    // Two items, 60 mm apart. The walk goes past the wall of each at 1.5 mm; an
    // arc may not come nearer than that to either one. The verifier reads an
    // arc as chords and adds their sag, so an arc needs that much more.
    let specs = [wedge_at(0.0, 20.0, 0.5), wedge_at(60.0, 20.0, 0.5)];
    let kos = specs.each_ref().map(|s| s.keepout_region(0.0, 0.0, PAD).expect("the keep-out"));
    let x = |x0: f64| x0 - R - 1.5;
    let walk = [Seg::Line(vec![Point2::new(x(0.0), 5.0), Point2::new(x(0.0), 150.0), Point2::new(x(60.0), 150.0), Point2::new(x(60.0), -5.0)])];
    let gaps = Gaps::of(Point2::new(x(0.0), -5.0), &walk, 0.0, &kos, &specs).expect("the gaps");
    for x0 in [0.0, 60.0] {
        for (d, want) in [(1.506, true), (1.499, false)] {
            let (at, arc) = bowed(x0, d);
            assert_eq!(gaps.keeps(at, &arc), want, "the arc at {d} from the wall at X {x0}");
        }
    }
}

#[test]
fn each_z_has_its_own_items() {
    // At Z 0 the sloped face of each wedge is 4 mm further out than at Z 4, and
    // above its top (Z 5) and the clearance an item has no keep-out.
    let mut spec = wedge_at(0.0, 20.0, 1.0);
    spec.items.extend(wedge_at(60.0, 20.0, 1.0).items);
    let mut items = ItemKeepouts::default();
    let mut right = |z: f64| -> Vec<f64> {
        items.at(z, PAD);
        let parts = items.get(&spec).expect("the items");
        assert_eq!((parts.z, parts.kos.len()), (z, parts.specs.len()));
        parts.kos.iter().map(|ko| ko.loops().iter().flat_map(|l| l.points().iter()).map(|p| p.x).fold(f64::NEG_INFINITY, f64::max)).collect()
    };
    let (low, high) = (right(0.0), right(4.0));
    assert_eq!((low.len(), high.len()), (2, 2));
    for (a, b) in low.iter().zip(&high) {
        assert!((a - b - 4.0).abs() < 0.05, "the face at Z 0 reaches {a}, at Z 4 {b}");
    }
    assert!(right(9.0).is_empty(), "no keep-out above the items");
    assert_eq!(right(0.0), low, "and back at Z 0");
}

#[test]
fn the_gap_to_an_item_is_the_one_of_all_its_facets_together() {
    // A cone of 48 facets with the edge round its flat top, under a low and wide
    // holder, and that edge alone: lines on each side, near and far. The reference asks the
    // verifier about the whole item at each clearance, with no facet left out.
    let ring = |r: f64, z: f64| -> Vec<Point3> { (0..24).map(|k| f64::from(k) * std::f64::consts::TAU / 24.0).map(|a| Point3::new(r * a.cos(), r * a.sin(), z)).collect() };
    let (lo, hi) = (ring(6.0, -5.0), ring(2.0, 12.0));
    let next = |i: usize| (i + 1) % 24;
    let tris = (0..24).flat_map(|i| [Triangle::new(lo[i], lo[next(i)], hi[next(i)]), Triangle::new(lo[i], hi[next(i)], hi[i])]).collect();
    let edges: Vec<_> = (0..24).map(|i| [hi[i], hi[next(i)]].map(|p| [p.x, p.y, p.z])).map(|[a, b]| (a, b)).collect();
    let cutter = Cutter::flat(&ToolGeom { radius: R, nose_radius: 0.0, flute_len: 6.0, shank_radius: 2.0, shank_len: 4.0, holder_radius: 9.0, holder_len: 20.0 });
    let rim = AvoidSpec { items: vec![AvoidItem { label: "R".into(), tris: vec![], edges: Vec::clone(&edges) }], cutter, clearance: 1.0 };
    let cone = AvoidSpec { items: vec![AvoidItem { label: "C".into(), tris, edges }], ..rim.clone() };
    let whole = |spec: &AvoidSpec, path: &Toolpath| {
        let (mut lo, mut hi) = (0.0, 100.0);
        while hi - lo > 1e-7 {
            let mid = 0.5 * (lo + hi);
            let one = AvoidSpec { clearance: mid, ..spec.clone() };
            if one.hits_named(path, 0.0).expect("an answer").is_empty() { lo = mid } else { hi = mid }
        }
        lo
    };
    let mut seen: Vec<f64> = Vec::new();
    for d in [11.0, 13.0, 17.0, 45.0] {
        for (k, z) in [(0, 0.0), (1, 3.0), (2, 0.0), (5, 7.0), (7, -4.0), (11, 0.0)] {
            let at = |r: f64, a: f64| Point2::new(r * a.cos(), r * a.sin());
            let a = f64::from(k) * 0.53;
            let path = path(at(d, a), z, &Seg::Line(vec![at(d + 1.5, a + 0.3)]));
            for spec in [&cone, &rim] {
                let (got, want) = (gap_of(spec, &path).expect("a gap"), whole(spec, &path));
                assert!((got - want).abs() < 2e-6, "{} at {d}, turn {a}, Z {z}: {got}, not {want}", spec.items[0].label);
                seen.push(got);
            }
        }
    }
    assert!([0.0..=0.0, 0.1..=2.0, 20.0..=60.0].iter().all(|r| seen.iter().any(|g| r.contains(g))), "a contact, near and far gaps: {seen:?}");
}

/// The upright wall of [`wedge`] at X 0, and a floor `under` mm below the tip
/// that reaches from the wall to X -20.
fn wall_and_floor(under: f64) -> AvoidSpec {
    let p = |x: f64, y: f64| Point3::new(x, y, -under);
    let mut spec = wedge(20.0, 0.25);
    spec.items[0].tris.truncate(2);
    spec.items[0].tris.extend([Triangle::new(p(-20.0, -100.0), p(0.0, -100.0), p(0.0, 100.0)), Triangle::new(p(-20.0, -100.0), p(0.0, 100.0), p(-20.0, 100.0))]);
    spec
}

#[test]
fn the_nearest_facet_counts_where_a_first_step_hits_another_one_more() {
    // The wall is 1 mm from the tool and the floor 1.2 mm under it. At the first
    // steps the floor has by far the larger shortfall, as it lies under the full
    // tool; but the wall is the nearest at the end. The other way round, the floor.
    let path = along(-R - 1.0);
    let spec = wall_and_floor(1.2);
    let mut all = split(&spec);
    let shorts: Vec<f64> = all.items.clone().into_iter().map(|it| short(&mut AvoidSpec { items: vec![it], ..all.clone() }, &path, 1.25).expect("an answer").unwrap_or(0.0)).collect();
    let (wall, floor) = (shorts[0].max(shorts[1]), shorts[2].max(shorts[3]));
    assert!(wall > 0.2 && floor > 10.0 * wall, "the floor is hit more: {shorts:?}");
    for start in [1.0, 1.25, 2.0, 30.0] {
        let (gap, _) = bisect(all.clone(), &path, start).expect("a gap");
        assert!((gap - 1.0).abs() < 3e-6, "the wall, from {start}: {gap}");
    }
    assert!((gap_of(&spec, &path).expect("a gap") - 1.0).abs() < 3e-6, "the wall");
    assert!((gap_of(&wall_and_floor(0.8), &path).expect("a gap") - 0.8).abs() < 3e-6, "the floor");

    // A step drops only what it does not hit, and a dropped facet stays without a
    // hit at each smaller clearance.
    let whole = all.clone();
    assert!(short(&mut all, &path, 1.1).expect("an answer").is_some());
    assert!(!all.items.is_empty() && all.items.len() < whole.items.len(), "the floor is dropped at 1.1: {}", all.items.len());
    let dropped: Vec<_> = whole.items.iter().filter(|it| !all.items.contains(it)).cloned().collect();
    for k in 0..=110 {
        let mut gone = AvoidSpec { items: dropped.clone(), ..whole.clone() };
        assert_eq!(short(&mut gone, &path, f64::from(k) * 0.01), Some(None), "at {k}");
    }

    // The last question to all the facets finds a gap that is too large.
    assert!(clear_of_all(whole.clone(), &path, 1.0) && !clear_of_all(whole, &path, 1.01));
}
