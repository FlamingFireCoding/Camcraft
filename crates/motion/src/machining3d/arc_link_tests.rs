//! #8650: the dive link reads the level's fitted arcs. Two passes on a
//! level at Z -1: the first starts at the pass start `E`; the second is
//! planned as the chord (0, 0) - (4, 0) and walked on an arc about
//! (2, -1) that bows up to Y 1.236.

use super::*;
use crate::geo2d::{Loop, Region};
use crate::machining2d::Seg;
use crate::machining3d::descent::Ask;
use crate::machining3d::descent_place::along_pass;
use crate::machining3d::{Entry3D, Pocket3DParams};

const E: Point2 = Point2 { x: 2.3, y: 5.0 };

fn params() -> Pocket3DParams {
    let p = Pocket3DParams {
        pass_start: Default::default(),
        tool_diameter: 6.0,
        stepover: 2.4,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        top_z: 0.0,
        bottom_z: -1.0,
        stepdown: 1.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: crate::machining2d::PocketStrategy::OffsetRings,
        retract_z: None,
        entry: Entry3D::Plunge,
        helix_radius: 1.5,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        links: crate::links::Links::ROUGH3D,
    };
    p.validate().expect("valid params");
    p
}

/// Runs `f` on the level: its first pass from [`E`] to `end`, the second
/// pass walked on its arc or on its points.
fn on_level<T>(end: Point2, on_arcs: bool, f: impl FnOnce(&LevelCtx) -> T) -> T {
    let p = params();
    let s = 20.0;
    let sq = Loop::new(vec![Point2::new(-s, -s), Point2::new(s, -s), Point2::new(s, s), Point2::new(-s, s)]).expect("loop");
    let cen = Region::new(vec![sq]).expect("region");
    let passes = vec![vec![E, end], vec![Point2::new(0.0, 0.0), Point2::new(4.0, 0.0)]];
    let runs = vec![
        vec![Seg::Line(vec![end])],
        vec![Seg::Arc { center: Point2::new(2.0, -1.0), ccw: false, to: Point2::new(4.0, 0.0) }],
    ];
    let lvl = LevelCtx {
        cen: &cen,
        passes: &passes,
        z: -1.0,
        hop_z: 2.0,
        p: &p,
        field: None,
        rest: None,
        rest_whole: false,
        now: None,
        tz: 2.0,
        kept: false,
        settle: std::cell::Cell::new(0.0),
        arcs: on_arcs.then_some(runs.as_slice()),
        feed_scales: &[],
        active_feed_scale: std::cell::Cell::new(1.0),
    };
    assert_eq!(planned_arcs(&lvl).len(), usize::from(on_arcs), "only the arc is read");
    f(&lvl)
}

/// The moves of `dive_link` from `d` to [`E`].
fn link(d: Point2, on_arcs: bool) -> Vec<Move> {
    on_level(Point2::new(6.0, 5.0), on_arcs, |lvl| {
        let mut b = PathBuilder::new(Point3::new(d.x, d.y, -1.0));
        dive_link(&mut b, lvl, d, E);
        b.finish().moves
    })
}

fn fed(moves: &[Move]) -> bool {
    matches!(moves, [m] if m.kind == MoveKind::Feed && (m.to.x, m.to.y, m.to.z) == (E.x, E.y, -1.0))
}

fn dove_again(moves: &[Move]) -> bool {
    moves.first().is_some_and(|m| m.kind == MoveKind::Rapid && m.to.z == 2.0)
        && moves.last().is_some_and(|m| m.kind == MoveKind::Plunge && (m.to.x, m.to.y) == (E.x, E.y))
}

#[test]
fn a_link_under_the_bow_of_an_arc_dives_again_at_the_pass_start() {
    // From under the bow, between the chord and the arc: the chord proof
    // passes, the arc is crossed near (2.04, 1.236).
    let d = Point2::new(2.0, 0.5);
    assert!(fed(&link(d, false)), "walked on its points, the link is proved");
    assert!(dove_again(&link(d, true)), "walked on its arc, the link crosses it");
}

#[test]
fn a_link_clear_of_the_arc_still_feeds() {
    // Beside the bow: clear of the chord and of the arc.
    let d = Point2::new(5.0, 1.0);
    assert!(fed(&link(d, true)));
    // Under the chord: crossed either way, as before.
    let d = Point2::new(2.0, -0.5);
    assert!(dove_again(&link(d, false)) && dove_again(&link(d, true)));
}

/// The spots along a first pass from [`E`] straight down to (2.3, 0.3),
/// over the bow, where a dive could land and link back to `E`.
fn spots(on_arcs: bool) -> Vec<Point2> {
    let end = Point2::new(2.3, 0.3);
    on_level(end, on_arcs, |lvl| {
        let pass = [E, end];
        let a = Ask { arm: Entry3D::Plunge, transition: false, rest: false, entry: E, first_pass: &pass, prev_z: 0.0, prev_cut: Some(0.0), air: false, restart: false };
        along_pass(lvl, &a)
    })
}

#[test]
fn no_dive_spot_links_back_across_the_arc() {
    // Under the arc, over its chord.
    let under = |q: &Point2| q.y > 0.0 && q.y < -1.0 + (5.0 - (q.x - 2.0).powi(2)).sqrt();
    assert!(spots(false).iter().any(under), "on its points the spots under the bow are proved");
    let on_arcs = spots(true);
    assert!(!on_arcs.is_empty() && !on_arcs.iter().any(under), "on its arc no spot under the bow is kept: {on_arcs:?}");
}
