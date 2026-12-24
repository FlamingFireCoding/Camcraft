//! #8496 pins (the #8469 rule under carried stock): where no level above
//! cut a chord across the core, carried stock can stand over a level
//! link's plane between the tool and the next lead-in. Each crossing rises
//! first to the carried top plus the plunge height (capped at clearance).
//! Here: an island pocket's ring-to-ring traverse (round 3's B4), and rises
//! of under 1 mm, where the retract plane stands just under that plane
//! (round 3's SF2). Read on the height grid of `contour_transition_core`.
//! Provenance: the #8496 review's probe cases (2794, 100, 8407); no
//! vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Link;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

use super::contour_transition_core::{grid_read, grid_read_in, params, poly};

/// The carried top of [`island`] (plunge height 0: the rise's plane).
const MT: f64 = 12.269;

fn lp(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")
}

/// The #8496 review's case 2794: a square pocket of half-width 22.403
/// round a 48-sided island of radius 7.841, D6, Helix entry, Ramp
/// transition at 15 degrees, Clearance level link (the pass link
/// Retract), Perpendicular lead 1.48, stock to leave 0.3, carried stock
/// to 12.269 over a retract plane at 10.422.
fn island() -> (Region, ContourParams) {
    let h = 22.403;
    let ring: Vec<(f64, f64)> = (0..48).map(|k| (f64::from(k) * std::f64::consts::TAU / 48.0).sin_cos()).map(|(s, c)| (7.841 * c, 7.841 * s)).collect();
    let region = Region::new(vec![lp(&[(-h, -h), (h, -h), (h, h), (-h, h)]), lp(&ring)]).expect("island");
    let mut p = params(Entry3D::Helix, 15.0, 0.0, Link::Clearance);
    (p.tool_diameter, p.stock_to_leave, p.top_z, p.bottom_z, p.stepdown) = (6.0, 0.3, 8.867, -3.791, 2.836);
    (p.retract_z, p.clearance_z, p.lead, p.helix_radius) = (10.422, 22.740, Lead::Perpendicular { length: 1.48 }, 2.614);
    let a = &mut p.links.approach;
    (a.material_top, a.ramp_to_depth) = (Some(MT), true);
    (region, p)
}

/// The deepest any rapid of `p`'s path on `region` reaches into the
/// carried stock (`half`: the grid's half-width).
fn rapid_into_stock(name: &str, region: &Region, p: &ContourParams, half: f64) -> f64 {
    let tp = contour(region, p).unwrap_or_else(|e| panic!("{name}: {e}"));
    let low = tp.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(low < p.top_z - 2.0 * p.stepdown, "{name}: the path never reaches a lower level");
    let top = p.links.approach.material_top.expect("carried");
    grid_read_in(&tp, p.tool_diameter / 2.0, top, half).1
}

/// The level traverses (level rapids that move in XY) at `z`.
fn traverses_at(tp: &Toolpath, z: f64) -> usize {
    tp.moves.iter().filter(|m| m.kind == MoveKind::Rapid && (m.to.z - z).abs() < 1e-6 && (m.from.z - z).abs() < 1e-6 && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6).count()
}

#[test]
fn an_island_pockets_ring_to_ring_traverse_never_rapids_into_carried_stock() {
    // #8496 review (B4): after the outer ring, the island's ring crosses to
    // its lead-in at the pass link's plane (the retract plane). On main
    // the outer ring's lower-level Ramp chord fed across that corridor;
    // under #8469 it zig-zags on its own path, so the corridor stands at
    // the carried top and each lower level's crossing ran 1.847 mm into it
    // (4 rapids that main does not make). It rises to the carried top
    // first.
    let (region, p) = island();
    let tp = contour(&region, &p).expect("island path");
    let (_, rapid) = grid_read(&tp, 3.0, MT);
    assert!(rapid <= 0.02, "a rapid reaches {rapid:.3} mm into the carried stock");
    assert!(tp.moves.iter().any(|m| (m.to.z - p.bottom_z).abs() < 1e-6), "the path never reaches the bottom level");
    assert!(traverses_at(&tp, MT) > 0, "no ring-to-ring traverse crosses at the carried top {MT}");
}

#[test]
fn the_ring_to_ring_rise_stays_inside_the_8469_rule() {
    // The rise is #8496's, under `stamp_8469`'s scope only: a Ramp entry,
    // another transition, a zig-zag entry ramp and the wall side keep
    // main's crossing at the pass link's plane; none traverses at the
    // carried top. Where that top stands under the pass link's plane (no
    // carried stock here) the crossing stays at the plane: the rise only
    // lifts the tool.
    let (region, base) = island();
    let mut ramp = base.clone();
    ramp.entry = Entry3D::Ramp;
    let mut helix = base.clone();
    helix.links.transition = Some(Entry3D::Helix);
    let mut zig = base.clone();
    zig.links.approach.ramp_angle = 3.0;
    let mut wall = base.clone();
    wall.side = Side::Outside;
    let mut under = base;
    under.links.approach.material_top = None;
    for (name, p) in [("Ramp entry", ramp), ("Helix transition", helix), ("zig-zag entry ramp", zig), ("Outside", wall), ("top under the plane", under)] {
        let tp = contour(&region, &p).unwrap_or_else(|e| panic!("{name}: {e}"));
        let top = p.links.approach.material_top.unwrap_or(p.top_z);
        assert_eq!(traverses_at(&tp, top), 0, "{name}: a traverse crosses at the #8496 plane {top}");
        assert!(traverses_at(&tp, p.retract_z) > 0, "{name}: no traverse crosses at the pass link's plane {}", p.retract_z);
    }
}

#[test]
fn a_rise_of_under_a_millimetre_is_still_taken() {
    // #8496 review (SF2): the retract plane stands 0.2 to 0.9 mm under the
    // carried top plus the plunge height. A rise skipped there (say, a
    // guard `plane > z + 1.0`) posts rapids that far into carried stock.
    // Untabbed: the review's case 100, a triangle, D8, Plunge entry, Arc
    // lead, Ramp transition at 8 degrees, Retract (the bore arm's `hop`).
    let s = 26.99;
    let mut tri = params(Entry3D::Plunge, 8.0, 0.0, Link::Retract);
    (tri.tool_diameter, tri.top_z, tri.bottom_z, tri.stepdown, tri.climb) = (8.0, 32.289, 18.114, 2.040, false);
    (tri.retract_z, tri.clearance_z, tri.lead, tri.helix_radius) = (35.082, 42.059, Lead::Arc { radius: 3.5 }, 4.133);
    tri.links.approach.material_top = Some(35.920);
    // Tabbed: the review's case 8407, an L, D4, Helix entry, 2 tabs, Ramp
    // transition at 8 degrees, Retract (the tabbed level's rise); its
    // retract plane raised to stand 0.7 mm under the carried top.
    let l = 17.453;
    let mut ell = params(Entry3D::Helix, 8.0, 0.5, Link::Retract);
    (ell.tool_diameter, ell.top_z, ell.bottom_z, ell.stepdown) = (4.0, 9.843, 5.002, 2.347);
    (ell.retract_z, ell.clearance_z, ell.lead, ell.helix_radius) = (10.615, 18.150, Lead::Perpendicular { length: 4.734 }, 2.588);
    (ell.tab_count, ell.tab_width, ell.tab_height) = (2, 4.0, 1.5);
    (ell.links.approach.material_top, ell.links.approach.ramp_max_len) = (Some(11.315), 5.0);
    let cases = [
        ("triangle, Plunge", poly(&[(0.0, s), (-s, -s), (s, -s)]), tri, 32.0),
        ("L, Helix, tabbed", poly(&[(-l, -l), (l, -l), (l, -0.2 * l), (-0.2 * l, -0.2 * l), (-0.2 * l, l), (-l, l)]), ell, 25.0),
    ];
    for (name, region, p, half) in cases {
        assert_eq!(p.side, Side::Inside);
        let margin = p.links.approach.material_top.expect("carried") + p.links.approach.plunge_height - p.retract_z;
        assert!((0.2..=0.9).contains(&margin), "{name}: the retract plane stands {margin:.3} mm under the rise's plane");
        let rapid = rapid_into_stock(name, &region, &p, half);
        assert!(rapid <= 0.02, "{name}: a rapid reaches {rapid:.3} mm into the carried stock");
    }
}
