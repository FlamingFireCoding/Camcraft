//! Pins of `ring_arc_main::or_main` (#9276): which of the two paths is
//! posted, and that the fit and the crossing law report to it.

use std::cell::Cell;

use super::*;
use crate::machining2d::fillet_tally::FilletTally;

#[path = "ring_arc_main_path_tests.rs"]
mod path;

/// One run of [`or_main`] over an emitter that puts `held` ring arcs
/// back to lines and has the crossing law act `ours` times with the
/// fit of this change and `main` times with the fit of `main`. Gives
/// which path was posted (`true`: the one of `main`) and how often the
/// emitter ran.
fn run(held: usize, ours: usize, main: usize) -> (bool, usize) {
    let runs = Cell::new(0);
    let posted = or_main(|| {
        runs.set(runs.get() + 1);
        let is_main = main_fit();
        if !is_main {
            count_held(held);
        }
        (0..if is_main { main } else { ours }).for_each(|_| count_crossed());
        is_main
    });
    (posted, runs.get())
}

// No ring arc went back to lines: the path is the one of `main` already,
// and the emitter runs once, whatever the crossing law did.
#[test]
fn a_path_with_no_arc_put_back_is_made_once() {
    assert_eq!(run(0, 0, 0), (false, 1));
    assert_eq!(run(0, 3, 0), (false, 1));
}

// An arc went back to lines and the crossing law gave up no arc, with
// either fit: the path of this change is posted. The emitter ran twice.
#[test]
fn a_path_that_the_crossing_law_leaves_alone_keeps_its_lines() {
    assert_eq!(run(1, 0, 0), (false, 2));
    assert_eq!(run(7, 0, 0), (false, 2));
}

// The crossing law gave an arc up, with the fit of this change or with
// the fit of `main` or with both: the path of `main` is posted.
#[test]
fn a_path_that_the_crossing_law_acts_on_is_the_one_of_main() {
    assert_eq!(run(1, 1, 0), (true, 2), "it acted on the lines only");
    assert_eq!(run(1, 0, 1), (true, 2), "it acted on the arcs of main only");
    assert_eq!(run(2, 3, 4), (true, 2), "on both");
}

// A call inside a call belongs to the outer one: the inner emitter runs
// once for each run of the outer one, and the outer one decides.
#[test]
fn a_call_inside_a_call_is_the_outer_ones() {
    let inner_runs = Cell::new(0);
    let posted = or_main(|| {
        let is_main = main_fit();
        let inner = or_main(|| {
            inner_runs.set(inner_runs.get() + 1);
            if !main_fit() {
                count_held(1);
            }
            count_crossed();
            main_fit()
        });
        assert_eq!(inner, is_main, "the inner call runs the fit that the outer one asks for");
        is_main
    });
    assert!(posted, "the outer call posts the path of main");
    assert_eq!(inner_runs.get(), 2);
}

// After a run nothing is left: the next path starts with the fit of this
// change and with no count, also where the emitter panicked in the run
// with the fit of `main`.
#[test]
fn a_run_leaves_nothing_behind() {
    assert_eq!(run(1, 1, 0), (true, 2));
    assert!(!main_fit());
    assert_eq!(run(0, 0, 0), (false, 1), "no count of the run before");
    let caught = std::panic::catch_unwind(|| {
        or_main(|| {
            count_held(1);
            assert!(!main_fit(), "the emitter fails in the second run");
        })
    });
    assert!(caught.is_err());
    assert!(!main_fit(), "the fit of main is not left on");
    assert_eq!(run(1, 0, 0), (false, 2), "the next path runs as a first one");
}

/// A corner tally with `rounded` corners rounded of `corners`, and the
/// largest corner rest `rest`.
fn tally(corners: usize, rounded: usize, rest: f64) -> FilletTally {
    FilletTally { corners, rounded, blocked: corners - rounded, max_rest: rest, ..FilletTally::default() }
}

/// Which path is posted (`true`: the one of `main`) where an arc went
/// back to lines, the crossing law is quiet, and the notes of the two
/// paths are made from these corner tallies.
fn corners(ours: &[FilletTally], main: &[FilletTally]) -> bool {
    or_main(|| {
        let is_main = main_fit();
        if !is_main {
            count_held(1);
        }
        (if is_main { main } else { ours }).iter().for_each(|t| _ = t.notes("pass", 0.01));
        is_main
    })
}

// With blended turns the path of this change is posted only where it
// tallies its corners as the path of `main` does: each count by verdict
// and the largest corner rest. One corner that `main` rounds and this
// path keeps sharp, or a corner arc of another size, and the path of
// `main` is posted. The order of the tallies does not count.
#[test]
fn a_path_with_other_corners_than_main_is_the_one_of_main() {
    let (a, b) = (tally(30, 29, 0.58), tally(12, 4, 0.11));
    assert!(!corners(&[a, b], &[a, b]), "the same tallies: the lines stay");
    assert!(!corners(&[a, b], &[b, a]), "in another order");
    assert!(!corners(&[], &[]), "no blended turn");
    assert!(corners(&[tally(30, 28, 0.58), b], &[a, b]), "one corner fewer is rounded");
    assert!(corners(&[tally(30, 29, 0.57), b], &[a, b]), "the largest corner rest is another one");
    assert!(corners(&[a], &[a, b]), "a tally is missing");
    let seam = FilletTally { seam: 1, blocked: 0, ..tally(30, 29, 0.58) };
    assert!(corners(&[seam], &[a]), "the same count of corners with another verdict");
    assert!(corners(&[a, a], &[]), "two equal tallies do not cancel");
    let t = FilletTally::default();
    for (k, other) in [
        FilletTally { corners: 1, ..t },
        FilletTally { rounded: 1, ..t },
        FilletTally { toward_part: 1, ..t },
        FilletTally { reversal: 1, ..t },
        FilletTally { tiny: 1, ..t },
        FilletTally { blocked: 1, ..t },
        FilletTally { curved: 1, ..t },
        FilletTally { seam: 1, ..t },
        FilletTally { crossed: 1, ..t },
    ]
    .into_iter()
    .enumerate()
    {
        assert!(corners(&[other], &[t]), "count {k} by itself");
    }
}

// Outside a run the counts are kept by nobody and the fit is this
// change's: a fit that is called by itself (a unit test) reads its arcs.
#[test]
fn outside_a_run_the_fit_reads_its_arcs() {
    count_held(3);
    count_crossed();
    assert!(!main_fit());
    assert_eq!(run(0, 0, 0), (false, 1), "counts from outside a run do not start one");
}

// The keep-out emitter ("Do not touch") makes its path in a run too. A
// round pocket wall of 96 chords with a protected pin, 3 mm tool, leave
// 0: ring arcs go back to lines, and the fit counts them. A count that
// is made in a run is gone when the run ends; one that is made outside
// a run stays, so the emitter did not run by itself.
#[test]
fn the_keep_out_emitter_makes_its_path_in_a_run() {
    use crate::geo2d::{Loop, Point2};
    use crate::geometry::{Point3, Triangle};
    use crate::verify::{AvoidItem, Cutter};
    let wall = (0..96).map(|k| std::f64::consts::TAU * k as f64 / 96.0).map(|t| Point2::new(17.0 * t.cos(), 17.0 * t.sin())).collect();
    let Ok(pocket) = Loop::new(wall).and_then(|l| Region::new(vec![l])) else { panic!("region") };
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let mut tris = vec![Triangle::new(p(-1.0, -1.0, 0.0), p(1.0, -1.0, 0.0), p(1.0, 1.0, 0.0)), Triangle::new(p(-1.0, -1.0, 0.0), p(1.0, 1.0, 0.0), p(-1.0, 1.0, 0.0))];
    for (u, v) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
        tris.push(Triangle::new(p(u.0, u.1, -3.0), p(v.0, v.1, -3.0), p(v.0, v.1, 0.0)));
        tris.push(Triangle::new(p(u.0, u.1, -3.0), p(v.0, v.1, 0.0), p(u.0, u.1, 0.0)));
    }
    let cutter = Cutter::flat(&crate::tools::ToolGeom { radius: 1.5, nose_radius: 0.0, flute_len: 22.0, shank_radius: 1.5, shank_len: 40.0, holder_radius: 10.0, holder_len: 25.0 });
    let pin = AvoidSpec { items: vec![AvoidItem { label: "pin".into(), tris, edges: vec![] }], cutter, clearance: 0.05 };
    let pp = PocketParams {
        tool_diameter: 3.0,
        stepover: 1.2,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -3.0,
        stepdown: 3.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb: true,
        strategy: crate::machining2d::PocketStrategy::OffsetRings,
        retract_z: Some(2.0),
        entry: crate::entry::Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: 0.4,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
    };
    RUN.set(Run::default());
    let Ok(path) = crate::machining2d::pocket_avoid(&pocket, &pp, &pin) else { panic!("pocket_avoid") };
    assert!(path.notes.iter().any(|n| n.contains("of 42 fitted arcs, 2 could not be proved")), "control: arcs went back to lines: {:?}", path.notes);
    assert_eq!(RUN.get().held, 0, "the count was made in a run");
}
