//! Pins of the rotary law's named findings (#6716): each finding names
//! the material it struck by that material's own skin and depth - the
//! part's surface `P` when the part was touched, the standing stock's
//! `M` otherwise - with the stock standing well above the part. Our own
//! fixtures: an r 6 bar of part inside an r 10 bar of stock.
//!
//! And of the flute read (#7575): the flute judged against the part's
//! own surface on every cutting sample, on a square bar (flats 6 mm off
//! the axis) - past the budget a `Gouge`, at the budget silent, along
//! the facet's normal wherever on the flat it stands, never ranked
//! under the sweep finding, and not judged (never a pass) on a budget
//! no number holds.

use super::*;
use crate::cl::Move;

/// A bar of radius `r` laid along world X, from X -16 to 16.
fn bar(r: f64) -> Vec<Triangle> {
    let v = |j: usize, x: f64| {
        let th = std::f64::consts::TAU * j as f64 / 32.0;
        Point3::new(x, r * th.cos(), r * th.sin())
    };
    let mut f = Vec::new();
    for j in 0..32 {
        let (a, b, c, d) = (v(j, -16.0), v(j + 1, -16.0), v(j, 16.0), v(j + 1, 16.0));
        f.push(Triangle::new(a, b, d));
        f.push(Triangle::new(a, d, c));
        f.push(Triangle::new(Point3::new(-16.0, 0.0, 0.0), b, a));
        f.push(Triangle::new(Point3::new(16.0, 0.0, 0.0), c, d));
    }
    f
}

/// A 6 mm ball on a 3 mm flute under a 10 mm shank: the shank's bottom
/// stands 3 mm above the tip, wider than the cut.
fn cutter() -> Cutter {
    Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 3.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None }
}

/// The one finding of a feed move along the bar's crown with the tip at
/// height `z`: whether the part was struck, the named spot's radius
/// about the bar's axis, and the named depth.
fn finding(z: f64) -> (bool, f64, f64) {
    let m = Move { rotary: None, kind: MoveKind::Feed, from: Point3::new(-1.0, 0.0, z), to: Point3::new(1.0, 0.0, z), feed: Some(300.0), arc: None, axis: Some([0.0, 0.0, 1.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 };
    let ax = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1, flute_allow: 0.01 };
    let w = rotary_hits(&path, &ax, Some(&bar(10.0)), &bar(6.0), &cutter(), &law);
    let [Warning::ShankHit { part, point: Some(p), short_mm, .. }] = w.as_slice() else {
        panic!("one named shank finding: {w:?}");
    };
    (*part, (p[1] * p[1] + p[2] * p[2]).sqrt(), *short_mm)
}

#[test]
fn a_part_hit_names_the_part_surface_and_the_part_depth() {
    // Tip at 2: the flute (radius 2..8 on the crown) is buried short of
    // the stock (10), and the shank's bottom (5) stands 1 mm inside the
    // part (6) and 5 mm inside the stock. The finding is a part hit: it
    // names the part's skin and the 1 mm, never the stock's 10 and 5.
    let (part, r, short) = finding(2.0);
    assert!(part, "the shank is below the part's surface");
    assert!((r - 6.0).abs() < 0.3, "the spot stands on the part's skin: r={r}");
    assert!(short > 0.5 && short < 1.5, "the depth inside the part, not the stock: {short}");
}

#[test]
fn a_stock_hit_names_the_stock_surface_and_the_stock_depth() {
    // Tip at 6: the shank's bottom (9) is 1 mm inside the stock (10) and
    // clear of the part (6). The finding names the stock's skin.
    let (part, r, short) = finding(6.0);
    assert!(!part, "the part is not touched");
    assert!((r - 10.0).abs() < 0.3, "the spot stands on the stock's skin: r={r}");
    assert!(short > 0.3 && short < 1.5, "the depth inside the stock: {short}");
}

/// A square bar along world X from -45 to 45: four flats `h` off the
/// axis, open ends.
fn square(h: f64) -> Vec<Triangle> {
    let c = [(h, h), (-h, h), (-h, -h), (h, -h)];
    let mut f = Vec::new();
    for i in 0..4 {
        let ((ya, za), (yb, zb)) = (c[i], c[(i + 1) % 4]);
        let (a, b) = (Point3::new(-45.0, ya, za), Point3::new(-45.0, yb, zb));
        let (c2, d) = (Point3::new(45.0, yb, zb), Point3::new(45.0, ya, za));
        f.push(Triangle::new(a, b, c2));
        f.push(Triangle::new(a, c2, d));
    }
    f
}

fn feed(from: Point3, to: Point3, axis: [f64; 3]) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(300.0), arc: None, axis: Some(axis) }
}

fn path(moves: Vec<Move>) -> Toolpath {
    Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 }
}

const X_AXIS: RotaryAxis = RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };

/// A 6 mm ball with 10 mm of flute: the bands start 10 mm up the axis.
fn long_flute() -> Cutter {
    Cutter { flute_len: 10.0, shank_radius: 3.0, ..cutter() }
}

/// The law's warnings for one upright feed along X over the square
/// bar's top flat (Z 6), the tool standing `y` off the crown and its
/// tip `push` mm below the flat, the flute's budget `flute_allow`,
/// under 1 mm of stock (the flute cuts it: only the part is judged).
fn flat_pass(y: f64, push: f64, flute_allow: f64) -> Vec<Warning> {
    flat_pass_on(&square(6.0), y, push, flute_allow)
}

/// [`flat_pass`] over a given mesh of the same bar.
fn flat_pass_on(part: &[Triangle], y: f64, push: f64, flute_allow: f64) -> Vec<Warning> {
    let z = 6.0 - push;
    let p = path(vec![feed(Point3::new(-2.0, y, z), Point3::new(2.0, y, z), [0.0, 0.0, 1.0])]);
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1, flute_allow };
    rotary_hits(&p, &X_AXIS, Some(&square(7.0)), part, &long_flute(), &law)
}

#[test]
fn a_flute_below_the_parts_surface_is_a_gouge_and_at_the_budget_silent() {
    // On the crown and 4 mm off it (the flat's normal 34 degrees off
    // the ray): past the 0.01 mm budget by a cell's sag is a gouge.
    for y in [0.0, 4.0] {
        for push in [0.02, 0.05, 0.5] {
            assert_eq!(flat_pass(y, push, 0.01), vec![Warning::Gouge { at: 0 }], "y {y}, {push} mm in");
        }
        // Tangent, inside the budget, and clear of the flat: silent.
        for push in [0.0, 0.005, 0.009, -0.5] {
            let w = flat_pass(y, push, 0.01);
            assert!(w.is_empty(), "y {y}, {push} mm in: {w:?}");
        }
        // The budget is the law's own: a wider one excuses more.
        assert!(flat_pass(y, 0.05, 0.1).is_empty(), "y {y}: inside a 0.1 mm budget");
        assert_eq!(flat_pass(y, 0.15, 0.1), vec![Warning::Gouge { at: 0 }], "y {y}: past a 0.1 mm budget");
    }
}

#[test]
fn the_flute_depth_is_read_along_the_flats_normal_not_the_ray() {
    // 5.5 mm off the crown the ray out of the axis meets the flat 43
    // degrees off its normal: 0.09 mm into the flat is 0.122 mm along
    // the ray. Read along the ray it would be a false gouge of a cut
    // that keeps its 0.1 mm budget.
    let w = flat_pass(5.5, 0.09, 0.1);
    assert!(w.is_empty(), "0.09 mm into the flat keeps the 0.1 mm budget: {w:?}");
    assert_eq!(flat_pass(5.5, 0.12, 0.1), vec![Warning::Gouge { at: 0 }], "0.12 mm does not");
}

#[test]
fn the_flute_read_does_not_hang_on_the_facets_winding() {
    // The same bar wound the other way round (every normal turned
    // inward), and with one flat's facets wound against each other: the
    // depth along the normal is the same depth.
    let inward: Vec<Triangle> = square(6.0).iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    let mixed: Vec<Triangle> = square(6.0).iter().enumerate().map(|(i, t)| if i % 2 == 0 { *t } else { Triangle::new(t.a, t.c, t.b) }).collect();
    for part in [&inward, &mixed] {
        for y in [-4.0, 0.0, 4.0] {
            assert_eq!(flat_pass_on(part, y, 0.05, 0.01), vec![Warning::Gouge { at: 0 }], "y {y}");
            assert!(flat_pass_on(part, y, 0.009, 0.01).is_empty(), "y {y}");
        }
    }
}

#[test]
fn a_flute_budget_no_number_holds_fails_closed() {
    // The tool a full 14 mm clear of the bar: nothing to read, and still
    // never a pass on a budget that is no budget - the law cannot judge
    // the flute, so the path reads not judged (#7156's rule), which
    // holds the post.
    use crate::verify::EnvelopeUnjudgedWhy;
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01] {
        let w = flat_pass(0.0, -14.0, bad);
        assert_eq!(w, vec![Warning::EnvelopeUnjudged { at: 0, why: EnvelopeUnjudgedWhy::Unjudgeable }], "flute_allow {bad}");
        assert!(w.iter().all(Warning::blocks_post), "flute_allow {bad}: the post is held");
    }
    assert!(flat_pass(0.0, -14.0, 0.0).is_empty(), "a zero budget is a budget");
}

/// A plunge to `z` at X 10, then a feed 40 mm along X while the head
/// leans 60 degrees the other way, beside a flange of stock standing
/// 40 mm off the axis: the coordinated samples keep every band clear of
/// the flange, a head that finishes its lean early does not.
fn lean_away_from_a_flange(z: f64) -> Vec<Warning> {
    let lean = angles_to_axis([0.0, 60.0, 0.0]).unwrap_or([0.0, 0.0, 1.0]);
    let s = lean[0].signum();
    assert!(lean[0].abs() > 0.8 && lean[1].abs() < 1e-9, "the lean stands in XZ: {lean:?}");
    let mut stock = square(6.0);
    // The flange: X 20..24 on the side the head leans to.
    for t in square(40.0) {
        let q = |p: Point3| Point3::new(s * if p.x < 0.0 { 20.0 } else { 24.0 }, p.y, p.z);
        stock.push(Triangle::new(q(t.a), q(t.b), q(t.c)));
    }
    let up = [0.0, 0.0, 1.0];
    let moves = vec![
        feed(Point3::new(s * 10.0, 0.0, 20.0), Point3::new(s * 10.0, 0.0, z), up),
        feed(Point3::new(s * 10.0, 0.0, z), Point3::new(-s * 30.0, 0.0, z), lean),
    ];
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1, flute_allow: 0.01 };
    rotary_hits(&path(moves), &X_AXIS, Some(&stock), &square(6.0), &long_flute(), &law)
}

#[test]
fn a_flute_gouge_is_never_ranked_under_the_sweep_finding() {
    // Tip 2 mm above the flat: the flute stays clear through the lean,
    // and the one finding is the sweep's.
    let w = lean_away_from_a_flange(8.0);
    assert!(matches!(w.as_slice(), [Warning::SweepHit { at: 1, .. }]), "the fixture's sweep finding: {w:?}");
    // Tip 0.5 mm in the flat: both moves gouge, and the turning move
    // says so by name.
    assert_eq!(lean_away_from_a_flange(5.5), vec![Warning::Gouge { at: 0 }, Warning::Gouge { at: 1 }]);
}

#[test]
fn a_band_hit_on_the_same_move_keeps_its_named_finding() {
    // The short-fluted cutter 3.5 mm into the flat: the flute is deep in
    // the part and the shank behind it is too. The band's finding, with
    // its spot and depth, is the one kept.
    let p = path(vec![feed(Point3::new(-2.0, 0.0, 2.5), Point3::new(2.0, 0.0, 2.5), [0.0, 0.0, 1.0])]);
    let law = RotaryLaw { cell: 0.25, step: 0.25, allow: 0.01, rapid_allow: 0.1, flute_allow: 0.01 };
    let w = rotary_hits(&p, &X_AXIS, None, &square(6.0), &cutter(), &law);
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, point: Some(_), .. }]), "{w:?}");
}
