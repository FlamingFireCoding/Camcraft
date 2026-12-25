//! #7801: the V2 2D Adaptive leaves the stock to leave on the walls of each
//! outline, and hides no pocket that the stock drops or splits. The laws
//! against the old planner are in the app
//! (`view_prefs/planner_compare_adaptive_stock.rs`).
//! Provenance: our own tests, specced from the issue's "Done means".

use super::*;
use crate::cl::MoveKind;
use crate::geo2d::{Loop as Ring, Point2};
use crate::links::Links;
use crate::machining2d::PocketStrategy;

const TOOL_R: f64 = 3.0;

fn params(leave: f64) -> PocketParams {
    PocketParams {
        tool_diameter: 2.0 * TOOL_R,
        stepover: 2.0,
        stock_to_leave: leave,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.3,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn circle(x: f64, r: f64) -> Ring {
    let pts = (0..128).map(|i| f64::from(i) * std::f64::consts::TAU / 128.0).map(|a| Point2::new(x + r * a.cos(), r * a.sin())).collect();
    Ring::new(pts).expect("loop")
}

fn plan(leave: f64, loops: Vec<Ring>) -> Result<Toolpath, String> {
    let walls = Region::new(loops).expect("region");
    adaptive_v2(&params(leave), AdaptiveMethod::Spiral, &walls, &CornerRelief::default()).map_err(|e| e.to_string())
}

/// The radii about `x` of the ends of the feeds under the top.
fn radii(path: &Toolpath, x: f64) -> Vec<f64> {
    let cuts = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.to.z < 0.0 && (m.to.x - x).abs() < 12.0);
    cuts.map(|m| (m.to.x - x).hypot(m.to.y)).collect()
}

/// The tool centre stays the tool radius and the stock to leave from the
/// wall of each outline, and comes to that distance.
#[test]
fn the_stock_to_leave_stays_on_the_wall_of_each_outline() {
    let sag = (std::f64::consts::PI / 128.0).cos();
    let leave = 0.5;
    let path = plan(leave, vec![circle(-12.0, 9.0), circle(12.0, 8.0)]).expect("planned");
    for (x, r) in [(-12.0, 9.0), (12.0, 8.0)] {
        let far = radii(&path, x).into_iter().fold(0.0_f64, f64::max);
        let line = r * sag - TOOL_R - leave;
        assert!(far <= line + 0.005 && far >= line - 0.01, "the pocket at X{x}: {far} against {line}");
    }
    let e = plan(-0.1, vec![circle(0.0, 9.0)]).expect_err("a negative stock to leave");
    assert!(e.contains("stock to leave must not be negative"), "{e}");
}

/// The stock to leave is the job of the walls moved in by it: the same
/// moves and the same notes (the load of either is held on its own walls).
#[test]
fn the_stock_to_leave_is_the_job_of_the_walls_moved_in_by_it() {
    let moved = Region::new(vec![circle(0.0, 12.0)]).expect("region").offset(-0.5).expect("moved in");
    let left = plan(0.5, vec![circle(0.0, 12.0)]).expect("planned");
    let same = plan(0.0, moved.loops().to_vec()).expect("planned");
    assert_eq!((left.moves, left.notes), (same.moves, same.notes));
}

/// Two round rooms joined by a waist 3 mm wide.
fn waist() -> Ring {
    let room = |x: f64, from: f64| {
        let (gap, n) = ((1.5_f64 / 8.0).asin(), 64);
        (0..=n).map(move |i| from + gap + (std::f64::consts::TAU - 2.0 * gap) * f64::from(i) / f64::from(n)).map(move |a| Point2::new(x + 8.0 * a.cos(), 8.0 * a.sin()))
    };
    Ring::new(room(10.0, std::f64::consts::PI).chain(room(-10.0, 0.0)).collect()).expect("loop")
}

/// A stock to leave that fills an outline or splits one at a waist is
/// refused by name, with its outline in a job of several.
#[test]
fn the_stock_to_leave_hides_no_pocket() {
    let e = plan(4.0, vec![circle(0.0, 3.5)]).expect_err("filled");
    assert!(e.contains("V2 adaptive leaves no room to cut: the stock to leave fills the pocket (turn"), "{e}");
    let e = plan(4.0, vec![circle(-12.0, 11.0), circle(12.0, 3.5)]).expect_err("the second one is filled");
    assert!(e.contains("fills the pocket (outline 2 of 2)"), "{e}");
    let e = plan(2.0, vec![waist()]).expect_err("split");
    assert!(e.contains("V2 adaptive does not plan a pocket that the stock to leave splits: lower the stock to leave"), "{e}");
    let e = plan(2.0, vec![circle(-40.0, 11.0), waist()]).expect_err("the second one is split");
    assert!(e.contains("splits (outline 2 of 2): lower the stock to leave"), "{e}");
    // An island stays refused as an island, whatever stock is left.
    let e = plan(0.5, vec![circle(0.0, 15.0), circle(0.0, 4.0)]).expect_err("an island");
    assert!(e.contains("does not plan islands yet"), "{e}");
}
