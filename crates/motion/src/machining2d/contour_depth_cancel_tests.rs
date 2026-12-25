//! #8556 pins: the depth ladder's level walk and its floor search reach a
//! cancel point at each plane they try, so a cancel set during a long floor
//! search on a dense mesh ends the contour with `GenError::Cancelled`; a
//! clear flag leaves the levels and the notes as they were.
//! Provenance: a synthetic block with a blind square pocket whose walls are
//! cut into many horizontal bands; no vendor material consulted.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::planes::CANCEL_ON_READ;
use super::{Ladder, ladder, ladder_picked};
use crate::cancel::{Scope, inner_points_reached};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

/// Block `[0,40]^2 x [0,10]` with a blind pocket `[10,30]^2` down to Z 4.
/// The pocket walls are cut into `bands` strips: `bands + 1` vertex heights
/// between the floor and the top, each one a floor candidate of the search.
fn pocket_block(bands: usize) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let outer = [(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)];
    let inner = [(10.0, 10.0), (30.0, 10.0), (30.0, 30.0), (10.0, 30.0)];
    let (floor, top) = (4.0, 10.0);
    let mut f = Vec::new();
    let quad = |f: &mut Vec<Triangle>, a: Point3, b: Point3, c: Point3, d: Point3| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for k in 0..4 {
        let ((x0, y0), (x1, y1)) = (outer[k], outer[(k + 1) % 4]);
        quad(&mut f, p(x0, y0, 0.0), p(x1, y1, 0.0), p(x1, y1, top), p(x0, y0, top));
        let ((i0x, i0y), (i1x, i1y)) = (inner[k], inner[(k + 1) % 4]);
        quad(&mut f, p(x0, y0, top), p(x1, y1, top), p(i1x, i1y, top), p(i0x, i0y, top));
        // Pocket walls face into the pocket: walk the inner square clockwise.
        let zs: Vec<f64> = (0..=bands).map(|i| floor + (top - floor) * i as f64 / bands as f64).collect();
        for w in zs.windows(2) {
            quad(&mut f, p(i1x, i1y, w[0]), p(i0x, i0y, w[0]), p(i0x, i0y, w[1]), p(i1x, i1y, w[1]));
        }
    }
    let c = |k: usize, z: f64| p(outer[k].0, outer[k].1, z);
    quad(&mut f, c(0, 0.0), c(3, 0.0), c(2, 0.0), c(1, 0.0));
    let i = |k: usize| p(inner[k].0, inner[k].1, floor);
    quad(&mut f, i(0), i(1), i(2), i(3));
    f
}

/// The center ring of a 6 mm cutter inside the pocket.
fn pocket_ring() -> Vec<Point2> {
    [(13.0, 13.0), (27.0, 13.0), (27.0, 27.0), (13.0, 27.0), (13.0, 13.0)].iter().map(|&(x, y)| Point2::new(x, y)).collect()
}

const BANDS: usize = 120;
/// Levels 9 and 7 are walked; level 2 meets the floor and starts the search.
const ZS: [f64; 3] = [9.0, 7.0, 2.0];

fn run(picked: bool, notes: &mut Vec<String>) -> Result<Ladder, GenError> {
    let facets = pocket_block(BANDS);
    let rings = [pocket_ring()];
    if picked {
        ladder_picked(&rings, &facets, &[], &ZS, 10.0, 3.0, 0.0, notes)
    } else {
        ladder(&rings, &facets, &[], &ZS, 10.0, 3.0, 0.0, notes)
    }
}

#[test]
fn the_floor_search_reaches_a_cancel_point_at_each_candidate_plane() {
    for picked in [false, true] {
        let mut notes = Vec::new();
        let n0 = inner_points_reached();
        let lad = run(picked, &mut notes).expect("no cancel without a scope");
        let reached = inner_points_reached().wrapping_sub(n0);
        assert_eq!(lad.per_ring[0].last().copied(), Some(4.0), "the fixture searches down to the pocket floor: {lad:?}");
        // Candidates between level 7 and the floor at Z 4: BANDS / 2 wall heights.
        assert!(reached as usize > BANDS / 2, "picked {picked}: {reached} cancel points for {} floor candidates", BANDS / 2);
    }
}

#[test]
fn the_level_walk_reaches_a_cancel_point_at_each_level() {
    // A ring that never stops: no floor search, one cancel point per level.
    let facets = pocket_block(4);
    let zs: Vec<f64> = (1..=9).rev().map(f64::from).collect();
    let ring = vec![Point2::new(-10.0, -10.0), Point2::new(50.0, -10.0), Point2::new(50.0, 50.0), Point2::new(-10.0, 50.0)];
    let mut notes = Vec::new();
    let n0 = inner_points_reached();
    let lad = ladder(&[ring], &facets, &[], &zs, 10.0, 3.0, 0.0, &mut notes).expect("no cancel without a scope");
    let reached = inner_points_reached().wrapping_sub(n0);
    assert_eq!(lad.per_ring[0], zs, "every level is walked");
    assert!(reached as usize >= zs.len(), "{reached} cancel points for {} levels", zs.len());
}

#[test]
fn a_set_flag_cancels_the_ladder_and_a_clear_flag_changes_nothing() {
    for picked in [false, true] {
        let mut plain_notes = Vec::new();
        let plain = run(picked, &mut plain_notes).expect("no cancel without a scope");
        {
            let _clear = Scope::install(Arc::new(AtomicBool::new(false)));
            let mut notes = Vec::new();
            let lad = run(picked, &mut notes).expect("a clear flag does not cancel");
            assert_eq!(format!("{lad:?}"), format!("{plain:?}"), "picked {picked}: a clear flag keeps the levels");
            assert_eq!(notes, plain_notes, "picked {picked}: a clear flag keeps the notes");
        }
        let _set = Scope::install(Arc::new(AtomicBool::new(true)));
        let mut notes = Vec::new();
        let n0 = inner_points_reached();
        assert_eq!(run(picked, &mut notes).map(|l| l.per_ring), Err(GenError::Cancelled), "picked {picked}: a set flag cancels");
        assert_eq!(inner_points_reached().wrapping_sub(n0), 1, "picked {picked}: it stops at the first cancel point");
    }
}

#[test]
fn a_cancel_set_during_the_floor_search_stops_it_at_the_next_candidate() {
    for picked in [false, true] {
        let flag = Arc::new(AtomicBool::new(false));
        let _scope = Scope::install(Arc::clone(&flag));
        // Levels 9 and 7 and the stop at 2 read no plane in (3, 6.99); the first floor
        // candidate (Z 6.95) does, and the user's cancel lands during that read.
        CANCEL_ON_READ.with(|c| c.set(Some((3.0, 6.99))));
        let mut notes = Vec::new();
        let n0 = inner_points_reached();
        let got = run(picked, &mut notes);
        let reached = inner_points_reached().wrapping_sub(n0);
        CANCEL_ON_READ.with(|c| c.set(None));
        assert!(flag.load(std::sync::atomic::Ordering::Relaxed), "picked {picked}: the flag was set inside the search");
        assert_eq!(got.map(|l| l.per_ring), Err(GenError::Cancelled), "picked {picked}: the search ends as a cancel");
        assert!(notes.iter().all(|n| !n.contains("cannot be sectioned")), "picked {picked}: not an unread plane: {notes:?}");
        // Three levels, the first candidate, then the check in front of the second one.
        assert_eq!(reached, 5, "picked {picked}: it stops at the next candidate");
    }
}
