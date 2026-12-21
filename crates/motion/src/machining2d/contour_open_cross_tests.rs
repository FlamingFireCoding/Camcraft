//! Which crossings the crossing law (a) lets pass (#7858).
//! Provenance: hand-written straight passes; no vendor material.

use super::*;
use crate::geo2d::{Loop, Region};
use crate::geometry::Point3;
use crate::machining2d::{Lead, Side};

const TOL: f64 = 0.01;

/// A 10 mm cutter: a sided run stands 5 mm off its line.
fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        retract_z: 15.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: crate::entry::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: crate::path_picks::PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn line(a: (f64, f64), b: (f64, f64)) -> Vec<Point2> {
    vec![Point2::new(a.0, a.1), Point2::new(b.0, b.1)]
}

/// Straight feeds at Z 0, one polyline after the other, rapids between them.
fn path(passes: &[&[(f64, f64)]]) -> Toolpath {
    let mut moves = Vec::new();
    for pass in passes {
        let at = |k: usize, z: f64| Point3::new(pass[k].0, pass[k].1, z);
        let last = pass.len() - 1;
        moves.push(Move::new(MoveKind::Rapid, at(0, 15.0), at(0, 0.0), None));
        moves.extend((1..=last).map(|k| Move::new(MoveKind::Feed, at(k - 1, 0.0), at(k, 0.0), Some(500.0))));
        moves.push(Move::new(MoveKind::Rapid, at(last, 0.0), at(last, 15.0), None));
    }
    Toolpath::new(moves)
}

const PLUS: [&[(f64, f64)]; 2] = [&[(-20.0, 0.0), (20.0, 0.0)], &[(0.0, -20.0), (0.0, 20.0)]];

/// Part material below Y 0 only, up to X 40.
fn south(_z: f64) -> Result<Option<Region>, GenError> {
    let c = [(-40.0, -40.0), (40.0, -40.0), (40.0, 0.0), (-40.0, 0.0)];
    Ok(Some(Region::new(vec![Loop::new(c.iter().map(|&(x, y)| Point2::new(x, y)).collect())?])?))
}

#[test]
fn centre_lines_alone_cross_and_sided_runs_alone_do_not() {
    assert!(OpenRuns::new(true, Vec::new(), &params()).may_cross(&path(&PLUS), TOL));
    let sided = vec![line((-20.0, -5.0), (20.0, -5.0)), line((5.0, -20.0), (5.0, 20.0))];
    assert!(!OpenRuns::new(false, sided, &params()).may_cross(&path(&PLUS), TOL));
}

#[test]
fn a_far_sided_run_leaves_the_centre_lines_their_crossing() {
    let far = vec![line((-20.0, 40.0), (20.0, 40.0))];
    let ride: &[(f64, f64)] = &[(-20.0, 45.0), (20.0, 45.0)];
    let runs = OpenRuns::new(true, far, &params());
    assert!(runs.may_cross(&path(&[PLUS[0], PLUS[1], ride]), TOL));
    // Nothing crosses: the law has nothing to stand down for.
    assert!(!runs.may_cross(&path(&[PLUS[0], ride]), TOL));
}

/// The move that crosses is far from the wall; the pass it belongs to rides
/// the wall. Read both ways: a way out after the ride, a way in before it.
#[test]
fn a_lead_belongs_to_the_ride_it_joins() {
    let wall = vec![line((-20.0, 40.0), (20.0, 40.0))];
    let runs = OpenRuns::new(true, wall, &params());
    let out: &[(f64, f64)] = &[(20.0, 45.0), (-30.0, 45.0), (-30.0, -10.0), (-10.0, -10.0), (-10.0, 10.0)];
    let mut back = out.to_vec();
    back.reverse();
    assert!(!runs.may_cross(&path(&[PLUS[0], out]), TOL), "the way out");
    assert!(!runs.may_cross(&path(&[PLUS[0], &back]), TOL), "the way in");
    // One sided crossing beside a legal plus is enough.
    assert!(!runs.may_cross(&path(&[PLUS[0], PLUS[1], out]), TOL), "beside a plus");
}

#[test]
fn a_picked_run_is_a_centre_line_only_with_no_part_beside_it() {
    let (beside, clear) = (line((-20.0, 0.0), (20.0, 0.0)), line((0.0, 10.0), (0.0, 30.0)));
    let read = |runs: &[Vec<Point2>], part: Option<&SectionAt>, bands: bool| {
        let r = OpenRuns::picked(runs, &params(), part, bands).expect("read");
        (r.centre_line, r.sided.len())
    };
    let both = [beside.clone(), clear.clone()];
    assert_eq!(read(&both, Some(&south), false), (true, 1));
    assert_eq!(read(&[beside], Some(&south), false), (false, 1));
    assert_eq!(read(std::slice::from_ref(&clear), Some(&south), false), (true, 0));
    // On the stock every run is cut from beside.
    assert_eq!(read(&both, None, false), (false, 2));
    // The bands of a finish sequence stand past the reach of a sided run.
    assert_eq!(read(&both, Some(&south), true), (false, 1));
    assert_eq!(read(&[clear], Some(&south), true), (true, 0));
}
