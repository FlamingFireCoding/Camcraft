//! #10167, the other side of `thread_bore_upper_feature`: whole jobs in which
//! the thread cuts its own wall and its own mouth only post - a drafted hole,
//! an entry declared under the mouth, an edge break - and two records at one
//! place do not (#10247).
//!
//! Gate map (M4.4): covers sim::verify (thread_bore, thread_opening), app::operation (thread_rims), app::posting.
//! Lane shape (M4.4): runs in seconds.
//! Provenance: clean-room test fixture constructed with `solid_part` primitives.

use super::thread_bore_upper_feature::run_holes;
use crate::common::solid_part::{cap, circle, rect, walls};

use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::thread_mill::thread_mill;
use camcraft_app::tools::Tool;

const C: (f64, f64) = (20.0, 20.0);
const N: usize = 96;
const R: f64 = 1.25;
const MOUTH: f64 = 20.0;

/// A 40 x 40 block with a hole down `profile` ((r, z), from the mouth to the exit).
pub(super) fn block(profile: &[(f64, f64)]) -> Vec<Triangle> {
    let mut f: Vec<Triangle> = Vec::new();
    let ((r0, z0), (r1, z1)) = (profile[0], profile[profile.len() - 1]);
    let sides = rect(0.0, 0.0, 40.0, 40.0);
    walls(&sides, z1, z0, true, &mut f);
    cap(&sides, Some(&circle(C, r0, N)[..]), z0, true, &mut f);
    cap(&sides, Some(&circle(C, r1, N)[..]), z1, false, &mut f);
    for w in profile.windows(2) {
        let ((ra, za), (rb, zb)) = (w[0], w[1]);
        let (a, b) = (circle(C, ra, N), circle(C, rb, N));
        if za == zb {
            // A ledge: it faces up where the hole gets narrower on the way down.
            if ra > rb {
                cap(&a, Some(&b[..]), za, true, &mut f);
            } else {
                cap(&b, Some(&a[..]), za, false, &mut f);
            }
            continue;
        }
        let q = |p: (f64, f64), z: f64| Point3::new(p.0, p.1, z);
        for i in 0..N {
            let j = (i + 1) % N;
            // The top edge runs with the circle, so each facet looks at the axis.
            f.push(Triangle::new(q(a[i], za), q(a[j], za), q(b[j], zb)));
            f.push(Triangle::new(q(a[i], za), q(b[j], zb), q(b[i], zb)));
        }
    }
    f
}

fn hole(entry_z: f64, floor_z: f64, through: bool) -> Hole {
    Hole { xy: Point2::new(C.0, C.1), radius: R, entry_z, floor_z, through, stepped: false }
}

fn mill(flute: f64) -> Tool {
    let mut t = thread_mill(1.8, 0.75, 0.4, 0.5);
    t.flute_len = flute;
    t.shank_d = 1.0;
    t.shank_len = 35.0;
    t
}

/// An M3 x 0.5 job in a block with this hole, drilled first.
fn job(profile: &[(f64, f64)], holes: Vec<Hole>, flute: f64) -> Vec<String> {
    run_holes(Mesh::from_facets(block(profile)), MOUTH, (MOUTH, 0.0), holes, (mill(flute), 0.5), None, None)
}

fn posts(profile: &[(f64, f64)], entry: f64, what: &str) {
    for (floor, through) in [(0.0, true), (8.0, false)] {
        for flute in [0.5, 2.5, 15.0] {
            let gate = job(profile, vec![hole(entry, floor, through)], flute);
            assert!(gate.is_empty(), "{what}, entry {entry}, through {through}, flute {flute}: {} findings, {:?}", gate.len(), gate.first());
        }
    }
}

#[test]
fn a_hole_with_a_small_draft_posts_in_one_ring_and_in_two() {
    for draft in [0.015, 0.05] {
        posts(&[(R + draft, MOUTH), (R, 0.0)], MOUTH, "drafted, one ring");
        posts(&[(R + draft, MOUTH), (R + 0.5 * draft, 10.0), (R, 0.0)], MOUTH, "drafted, two rings");
    }
}

#[test]
fn an_entry_declared_under_the_mouth_posts() {
    for entry in [19.85, 18.0, 13.0] {
        posts(&[(R, MOUTH), (R, 0.0)], entry, "straight");
        posts(&[(R + 0.05, MOUTH), (R + 0.025, 10.0), (R, 0.0)], entry, "drafted, two rings");
    }
}

#[test]
fn an_edge_break_at_the_mouth_posts() {
    posts(&[(R + 0.09, MOUTH), (R, 19.84), (R, 0.0)], 19.84, "edge break 0.09 x 0.16");
}

/// #10247, the row with one floor for both records.
#[test]
fn a_blind_record_at_the_place_of_a_through_one_posts_no_cut_in_a_wider_lower_hole() {
    let step = [(R, MOUTH), (R, 12.0), (R + 0.05, 12.0), (R + 0.05, 0.0)];
    let both = || vec![hole(MOUTH, 12.0, true), hole(MOUTH, 12.0, false)];
    assert!(!job(&step, both(), 0.5).is_empty(), "the wider hole under the exit is cut");
    assert_eq!(job(&[(R, MOUTH), (R, 0.0)], both(), 0.5), Vec::<String>::new(), "one straight hole");
}
