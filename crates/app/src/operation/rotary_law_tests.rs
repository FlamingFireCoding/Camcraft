//! Unit pins of `rotary_law` (#904): the radial field law's band and rapid allowances on a model imported coarser than promised - each shrinks by the excess while a positive allowance is left, and reads untightened past that. Our own fixtures; no vendor material.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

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
fn cutter() -> verify::Cutter {
    verify::Cutter { radius: 3.0, corner_r: 3.0, tip_angle: 0.0, flute_len: 3.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 5.0, body: None, neck: None, undercut: None, pilot: None }
}

/// The law's warnings for one upright move along the bar's crown with
/// the tip at height `z`, the part an r 6 bar in an r 10 bar of stock.
fn verdict(kind: MoveKind, z: f64, tolerance: f64, excess: f64) -> Vec<Warning> {
    verdict_cutter(kind, z, tolerance, excess, &cutter())
}

/// [`verdict`] with a given cutter: the same single move over the same
/// part and stock, judged with the tool the test states.
fn verdict_cutter(kind: MoveKind, z: f64, tolerance: f64, excess: f64, cut: &verify::Cutter) -> Vec<Warning> {
    let m = Move { rotary: None, kind, from: Point3::new(-1.0, 0.0, z), to: Point3::new(1.0, 0.0, z), feed: (kind != MoveKind::Rapid).then_some(300.0), arc: None, axis: Some([0.0, 0.0, 1.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 };
    let mut warns = Vec::new();
    rotary_into(&mut warns, &path, &bar(6.0), Some(&bar(10.0)), cut, (tolerance, excess), None);
    warns
}

/// The tip height at which `hit` first stops holding, coming down from
/// `clear` (no hit) toward `struck` (hit): the law's own threshold.
fn threshold(clear: f64, struck: f64, hit: impl Fn(f64) -> bool) -> f64 {
    assert!(!hit(clear) && hit(struck), "the bracket holds the threshold");
    let (mut lo, mut hi) = (struck, clear);
    // 14 halvings of a bracket a few millimetres wide: 0.2 microns.
    for _ in 0..14 {
        let mid = 0.5 * (lo + hi);
        if hit(mid) { lo = mid } else { hi = mid }
    }
    hi
}

const EXCESS: f64 = 0.007;

#[test]
fn the_band_allowance_gives_a_coarse_models_excess_back() {
    // A cut along the crown: the ball carves its own kerf, and the
    // wider shank meets the stock standing beside it once the tip is
    // deep enough. The depth it may stand in is the allowance.
    let hit = |excess: f64| move |z: f64| !verdict(MoveKind::Feed, z, 0.1, excess).is_empty();
    let full = threshold(9.0, 6.0, hit(0.0));
    let coarse = threshold(9.0, 6.0, hit(EXCESS));
    // The shank is convicted sooner on the coarse model - by the
    // excess, read along the field's ray (a few percent off vertical).
    assert!(coarse > full, "stricter, never looser: {coarse} vs {full}");
    assert!((coarse - full - EXCESS).abs() < 0.0015, "by the excess: {}", coarse - full);
    // Between the two: silent today, a shank hit on the coarse model.
    let between = 0.5 * (full + coarse);
    assert!(verdict(MoveKind::Feed, between, 0.1, 0.0).is_empty());
    assert!(matches!(verdict(MoveKind::Feed, between, 0.1, EXCESS).as_slice(), [Warning::ShankHit { at: 0, .. }]));
    // Past the bound (nothing of the 0.01 mm left) the law reads
    // untightened: the program gate refuses the operation instead.
    assert!((threshold(9.0, 6.0, hit(GOUGE_TOL)) - full).abs() < 1e-9);
}

#[test]
fn the_rapid_allowance_gives_a_coarse_models_excess_back() {
    // A rapid along the crown: the ball may graze the stock's skin by
    // the operation's finish budget (0.1 mm), no more.
    let hit = |excess: f64| move |z: f64| !verdict(MoveKind::Rapid, z, 0.1, excess).is_empty();
    let full = threshold(10.5, 9.0, hit(0.0));
    let coarse = threshold(10.5, 9.0, hit(EXCESS));
    assert!(coarse > full, "stricter, never looser: {coarse} vs {full}");
    assert!((coarse - full - EXCESS).abs() < 0.0015, "by the excess: {}", coarse - full);
    let between = 0.5 * (full + coarse);
    assert!(verdict(MoveKind::Rapid, between, 0.1, 0.0).is_empty());
    assert_eq!(verdict(MoveKind::Rapid, between, 0.1, EXCESS), vec![Warning::RapidInStock { at: 0 }]);
    // A rapid a millimetre in the stock is convicted either way; one a
    // millimetre clear is silent either way.
    assert!(!verdict(MoveKind::Rapid, 9.0, 0.1, 0.0).is_empty() && !verdict(MoveKind::Rapid, 9.0, 0.1, EXCESS).is_empty());
    assert!(verdict(MoveKind::Rapid, 11.0, 0.1, 0.0).is_empty() && verdict(MoveKind::Rapid, 11.0, 0.1, EXCESS).is_empty());
    // The rapid allowance is the finish budget: it keeps tightening
    // while the excess leaves it positive, and reads plain past that.
    assert!((threshold(10.5, 9.0, hit(0.1)) - full).abs() < 1e-9);
}

/// #6716 pin (the issue's first half): a rotary program on a clear part
/// with a long stick-out produces no shank/holder warnings. The flute
/// reaches far past the stock's skin and the bands stand above every
/// standing radius, so the law is silent.
#[test]
fn a_long_stick_out_over_a_clear_part_is_silent() {
    let long = verify::Cutter { flute_len: 30.0, ..cutter() };
    let w = verdict_cutter(MoveKind::Feed, 9.0, 0.1, 0.0, &long);
    assert!(w.is_empty(), "a clear part with a long stick-out warns nothing: {w:?}");
}

/// #6716 pin (the issue's second half): a program whose band genuinely
/// meets standing stock produces the localized warning - the finding
/// names the spot on the material and the depth the band stands inside
/// it, never a bare line.
#[test]
fn a_real_hit_names_its_spot_and_its_shortfall() {
    let w = verdict_cutter(MoveKind::Feed, 6.0, 0.1, 0.0, &cutter());
    let hits: Vec<&Warning> = w.iter().filter(|x| matches!(x, Warning::ShankHit { .. })).collect();
    assert!(!hits.is_empty(), "the struck bracket convicts: {w:?}");
    for w in hits {
        let Warning::ShankHit { point, short_mm, .. } = w else { continue };
        let p = point.expect("the finding names the spot");
        assert!(p.iter().all(|c| c.is_finite()), "a finite spot: {p:?}");
        // The spot stands on the material: its radius about the fitted
        // X axis lies between the part's and the stock's, a cell either
        // side (the field reads cell centres).
        let r = (p[1] * p[1] + p[2] * p[2]).sqrt();
        assert!((5.0..=11.5).contains(&r), "the spot is on the material's skin: {p:?} r={r}");
        assert!(*short_mm > 0.0, "the finding names the depth: {short_mm}");
        // And the text says what the data carries.
        let text = Warning::ShankHit { at: 0, part: false, point: Some(p), short_mm: *short_mm }.to_string();
        assert!(text.contains("X") && text.contains("mm short of the standing stock"), "{text}");
    }
}

/// The obround of #7565 (two R19 halves, 50 mm flats) grown by `g`,
/// extruded along X from -5 to 5: arcs of 72 chords, open ends.
fn obround(g: f64) -> Vec<Triangle> {
    let mut s = Vec::new();
    for (cy, a0) in [(25.0, -90.0f64), (-25.0, 90.0)] {
        for k in 0..=72 {
            let a = (a0 + 180.0 * f64::from(k) / 72.0).to_radians();
            s.push((cy + (19.0 + g) * a.cos(), (19.0 + g) * a.sin()));
        }
    }
    let mut f = Vec::new();
    for i in 0..s.len() {
        let ((ya, za), (yb, zb)) = (s[i], s[(i + 1) % s.len()]);
        let (a, b) = (Point3::new(-5.0, ya, za), Point3::new(-5.0, yb, zb));
        let (c, d) = (Point3::new(5.0, yb, zb), Point3::new(5.0, ya, za));
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    }
    f
}

/// #7575 probe: a 1/4 in ball laid flute-first on the obround's top
/// flat (tool axis +Y, tip at Y 10, the flute's underside on Z 19 from
/// Y 10 to Y 32), one 4 mm feed along X, moved `push` mm into the
/// flat. Read by the rotary kinds' verdict at the operation's
/// `tolerance` on a model `excess` mm coarser than promised, under
/// 0.3 mm of finish stock. The shank (Y 32 to 48) and the holder (from
/// Y 48) stand clear of the R19 arc at every push here.
fn flute_pass(push: f64, tolerance: f64, excess: f64) -> Vec<Warning> {
    let r = 3.175;
    let z = 19.0 + r - push;
    let m = Move { rotary: None, kind: MoveKind::Feed, from: Point3::new(-2.0, 10.0, z), to: Point3::new(2.0, 10.0, z), feed: Some(300.0), arc: None, axis: Some([0.0, 1.0, 0.0]) };
    let path = Toolpath { moves: vec![m], cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0 };
    let cut = verify::Cutter { radius: r, corner_r: r, tip_angle: 0.0, flute_len: 22.0, shank_radius: r, shank_len: 16.0, holder_radius: 16.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None };
    let ax = verify::RotaryAxis { origin: Point3::new(0.0, 0.0, 0.0), dir: [1.0, 0.0, 0.0] };
    let mut warns = Vec::new();
    rotary_into(&mut warns, &path, &obround(0.0), Some(&obround(0.3)), &cut, (tolerance, excess), Some(&ax));
    warns
}

/// [`flute_pass`] at a 0.01 mm budget on a model as fine as promised.
fn flute_pass_verdict(push: f64) -> Vec<Warning> {
    flute_pass(push, 0.01, 0.0)
}

/// #7575 pin: the flute is judged against the part on a rotary feed.
/// 0.05 mm and 0.5 mm into the flat are a gouge that holds the post;
/// before #7575 both were silent (only the shank meeting the arc, at
/// 2 mm, was ever read). 0.02 mm is the budget plus a cell's sag.
#[test]
fn a_flute_in_the_part_is_a_gouge_that_blocks_the_post() {
    for push in [0.02, 0.05, 0.5] {
        let w = flute_pass_verdict(push);
        assert_eq!(w, vec![Warning::Gouge { at: 0 }], "{push} mm into the flat: {w:?}");
        assert!(w.iter().all(Warning::blocks_post), "{push} mm: the gouge holds the post");
    }
    // Deep enough for the shank to meet the arc: the band's named
    // finding is kept, as before.
    let w = flute_pass_verdict(2.0);
    assert!(matches!(w.as_slice(), [Warning::ShankHit { at: 0, part: true, .. }]), "2 mm: {w:?}");
    assert!(w.iter().all(Warning::blocks_post), "2 mm: the band hit holds the post");
}

/// #7575 pin: the flute in tangent contact with the flat, and inside
/// the budget, is the cut itself - silent. Clear of it, silent too.
#[test]
fn a_flute_in_tangent_contact_is_silent() {
    for push in [0.0, 0.005, 0.009, -0.5] {
        let w = flute_pass_verdict(push);
        assert!(w.is_empty(), "{push} mm into the flat: {w:?}");
    }
}

/// #7575 pin: the flute's budget is the operation's finish budget -
/// its tolerance, never under the gouge tolerance - and it gives a
/// coarse model's excess back like the band and rapid allowances.
#[test]
fn the_flute_budget_is_the_finish_budget_less_a_coarse_models_excess() {
    let silent = |push: f64, tolerance: f64, excess: f64| flute_pass(push, tolerance, excess).is_empty();
    // A 0.1 mm tolerance excuses 0.1 mm, and no more than a cell's sag
    // under the flute's round (0.0025 mm) past it.
    assert!(silent(0.097, 0.1, 0.0) && !silent(0.104, 0.1, 0.0));
    // On a model 0.007 mm coarser than promised the budget is 0.093 mm.
    assert!(silent(0.09, 0.1, EXCESS) && !silent(0.097, 0.1, EXCESS));
    // A tolerance under the gouge tolerance still excuses that much.
    assert!(silent(0.009, 0.001, 0.0) && !silent(0.014, 0.001, 0.0));
}
