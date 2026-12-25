//! #8079 round 6 (mkinney's pre-read of round 4): Rotary Flow's tangent
//! arc and line leads beside workholding. The kernel takes the setup's
//! boxes as Rotary Guided does; past an end one stands within reach of,
//! a lead brings no part of the stack - the stated spindle housing
//! included - farther than the tool stands at the lead's own join, where
//! lead-off's plunge and lift stand too. On the helical groove, whose
//! passes run along the axis as they turn, upright and leaned.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::Point3;
use camcraft_motion::multiaxis::{rotary_flow, AxisControl, RotaryLead};

use crate::fixture::*;

const BALL_R: f64 = 1.0;
/// The spindle housing's radius and its top over the tip, mm.
const HOUSING: (f64, f64) = (20.0, 120.0);

fn run(lead: RotaryLead, lead_deg: f64, steel: &[(Point3, Point3, bool)]) -> Toolpath {
    let (facets, chains) = (groove(N_CIRC, TURNS, 0.0), root_pair(N_CIRC, TURNS, 0.0));
    let tool = ball(2.0);
    let mut q = params(&tool, Some(0.9));
    (q.pass_lead, q.steel) = (lead, (steel, Some(HOUSING)));
    let c = AxisControl { lead_deg, lag_deg: 0.0, max_tilt_deg: None };
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &c).unwrap();
    no_gouge(&path, &facets, BALL_R);
    no_swept_gouge(&path, &facets, BALL_R);
    path
}

/// How far the housing's cylinder, tip to top, stands past `lo` at a move.
fn past(path: &Toolpath, i: usize, lo: f64) -> f64 {
    let (m, (w, top)) = (&path.moves[i], HOUSING);
    let u = m.axis.expect("posed");
    let s = (1.0 - u[2] * u[2]).max(0.0).sqrt();
    lo - (m.to.z + (top * u[2]).min(0.0) - w * s)
}

/// Per lead of `on` (a run of moves off the lead-off program between the
/// index and the cut, or back), the farthest its stack stands past `lo`
/// over the reach at its join: the pass end the run touches.
fn worst_over_join(on: &Toolpath, off: &Toolpath, lo: f64) -> f64 {
    let c = |p: &Toolpath, i: usize| center_of(&p.moves[i], BALL_R).expect("posed");
    let same = |a: Point3, b: Point3| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() < 1e-7;
    let known = |i: usize| (0..off.moves.len()).any(|j| same(c(on, i), c(off, j)));
    let (mut worst, mut i) = (f64::NEG_INFINITY, 0);
    while i < on.moves.len() {
        if known(i) {
            i += 1;
            continue;
        }
        let s = i;
        while i < on.moves.len() && !known(i) {
            i += 1;
        }
        // The join is the end of the run the tool feeds at.
        let join = if on.moves[s].kind == MoveKind::Feed { s - 1 } else { i };
        let run = (s..i).map(|k| past(on, k, lo)).fold(f64::NEG_INFINITY, f64::max);
        worst = worst.max(run - past(on, join, lo).max(0.0));
    }
    worst
}

#[test]
fn a_chuck_past_the_groove_s_end_holds_a_lead_s_whole_stack_at_its_join_s_reach() {
    let facets = groove(N_CIRC, TURNS, 0.0);
    let lo = facets.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::INFINITY, f64::min);
    let chuck = [(p3(-30.0, -30.0, lo - 60.0), p3(30.0, 30.0, lo - 3.0), false)];
    let far = [(p3(-30.0, -30.0, lo - 460.0), p3(30.0, 30.0, lo - 400.0), false)];
    let named = |p: &Toolpath| p.notes.iter().filter(|n| n.contains("is not written") && n.contains("farther than at its join with the pass - beside workholding")).count();
    let mut held = 0;
    for deg in [0.0, 10.0] {
        let off = run(RotaryLead::None, deg, &[]);
        assert_eq!(run(RotaryLead::None, deg, &chuck).moves, off.moves, "lead {deg}: the lead off reads no workholding");
        let half = RotaryLead::Tangential { radius: 1.0 };
        assert_eq!(run(half, deg, &chuck).moves, run(half, deg, &[]).moves, "lead {deg}: nor does the half circle");
        for lead in [RotaryLead::TangentLine { length: 1.0 }, RotaryLead::TangentArc { radius: 0.5 }] {
            let free = run(lead, deg, &[]);
            assert!(worst_over_join(&free, &off, lo) > 0.01, "lead {deg} {lead:?}: with no workholding a lead runs toward the end");
            assert_eq!(run(lead, deg, &far).moves, free.moves, "lead {deg} {lead:?}: a box 400 mm off holds nothing");
            let on = run(lead, deg, &chuck);
            let over = worst_over_join(&on, &off, lo);
            assert!(over <= 1e-6, "lead {deg} {lead:?}: a lead's stack stands {over} mm farther toward the chuck than at its join");
            assert!(named(&on) > 0 && named(&free) == 0, "lead {deg} {lead:?}: each lead stood down is named: {:?}", on.notes);
            // The leads away from the chuck are written.
            assert!(on.moves.len() > off.moves.len(), "lead {deg} {lead:?}: {:?}", on.notes);
            held += named(&on);
        }
    }
    assert!(held >= 4, "{held}");
    // 35 mm off: out of an upright housing's reach (half the hop and R 20),
    // inside that of one leaned 10 degrees, its top 120 mm up.
    let off35 = [(p3(-30.0, -30.0, lo - 90.0), p3(30.0, 30.0, lo - 35.0), false)];
    let line = RotaryLead::TangentLine { length: 1.0 };
    assert_eq!(named(&run(line, 0.0, &off35)), 0, "upright: out of reach");
    assert!(named(&run(line, 10.0, &off35)) > 0, "leaned: the housing's top reaches it");
}
