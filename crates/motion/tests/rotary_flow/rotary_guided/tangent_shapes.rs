//! #8079: the tangent arc and the tangent line of Rotary Guided, on the
//! plain cylinder of the #6762 part 2 suite (radius 10, the 4 mm ball's
//! centres ride R 12, the hop at R 16 or R 22).
//!
//! - Tangent arc: the first move of each lead-in starts `r` off the
//!   pass and `r` back along it and runs in toward the pass; the arc
//!   turns 90 degrees and meets the pass along it. The tool comes down
//!   onto the arc's start along the join's radial.
//! - Tangent line: each lead-in is ONE straight move along the pass
//!   tangent onto the pass start.
//!
//! Every program passes the station and swept-ball pins (the exact
//! segment-to-triangle oracle). A lead that does not fit under the hop,
//! or that a flange past the part's end would touch (the
//! `rotary_flow_guard` swept-ball proof and the tool column), is not
//! written: every pass keeps its plunge and lift, and the notes name it.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_guided,
//! rotary_lead, rotary_lead_shape, rotary_lead_drive, rotary_flow_emit's
//! lead) on this suite's own parts.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{RotaryGuidedLinks, RotaryLead};

use super::parts::*;

/// The ball radius of the suite's 4 mm ball.
const R: f64 = 2.0;
/// The ball-centre radius the passes ride on the radius-10 cylinder.
const SKIN: f64 = 12.0;

fn guided(facets: &[Triangle], lead: RotaryLead, links: RotaryGuidedLinks, clear: f64) -> Result<Toolpath, String> {
    let tool = ball(2.0 * R);
    let mut p = params(&tool, Some(3.0));
    (p.pass_lead, p.links, p.clearance, p.window) = (lead, links, clear, Some((0.0, 40.0)));
    let guide = curve(SKIN, |_| 0.0, 0.0, 40.0, 40);
    let path = plan(&[guide], facets, &p).map_err(|e| e.to_string())?;
    no_gouge(&path, facets, R);
    no_swept_gouge(&path, facets, R);
    Ok(path)
}

fn centres(path: &Toolpath) -> Vec<Point3> {
    path.moves.iter().map(|m| center_of(m, R).expect("every move states its pose")).collect()
}

fn axpy(a: Point3, s: f64, d: Point3) -> Point3 {
    p3(a.x + s * d.x, a.y + s * d.y, a.z + s * d.z)
}

fn unit(a: Point3, b: Point3) -> Point3 {
    let d = b - a;
    let l = d.dot(d).sqrt();
    p3(d.x / l, d.y / l, d.z / l)
}

fn dist(a: Point3, b: Point3) -> f64 {
    (a - b).dot(a - b).sqrt()
}

/// An open tube of radius `rho` from station `v0` to `v1` about world Z.
fn tube(rho: f64, v0: f64, v1: f64) -> Vec<Triangle> {
    let n = 64;
    (0..n)
        .flat_map(|j| {
            let (a, b) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
            let (p, q, r, s) = (gp(rho, a, v0), gp(rho, b, v0), gp(rho, b, v1), gp(rho, a, v1));
            [Triangle::new(p, q, r), Triangle::new(p, r, s)]
        })
        .collect()
}

/// Each lead-in of `on`: (the plunge's index, the join's index), the
/// joins read off the lead-off program `off` (its plunge landings).
fn lead_ins(on: &Toolpath, off: &Toolpath) -> Vec<(usize, usize)> {
    let (c, starts) = (centres(on), centres(off));
    let mut from = 0;
    let mut out = Vec::new();
    for (k, s) in starts.iter().enumerate().filter(|&(k, _)| off.moves[k].kind == MoveKind::Plunge) {
        let Some(i) = (from..c.len()).find(|&j| dist(c[j], *s) < 1e-9) else {
            panic!("pass start {k} of the lead-off program is not reached")
        };
        let p = (0..i).rev().find(|&j| on.moves[j].kind == MoveKind::Plunge).expect("the lead's plunge");
        out.push((p, i));
        from = i + 1;
    }
    out
}

#[test]
fn the_tangent_arc_lead_in_starts_r_off_and_r_back_moves_in_and_turns_90_degrees_into_the_pass() {
    let r = 1.5;
    for links in [RotaryGuidedLinks::OneWay, RotaryGuidedLinks::BothWays] {
        let off = guided(&cylinder(), RotaryLead::None, links, 16.0).unwrap();
        let on = guided(&cylinder(), RotaryLead::TangentArc { radius: r }, links, 16.0).unwrap();
        let passes = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
        assert!(passes >= 10, "{links:?}: a pass family, got {passes}");
        let c = centres(&on);
        let leads = lead_ins(&on, &off);
        assert_eq!(leads.len(), passes, "{links:?}: every pass takes a lead-in");
        for (p, i) in leads {
            let pose = on.moves[i].axis.expect("posed");
            let n = p3(pose[0], pose[1], pose[2]);
            let t = unit(c[i], c[i + 1]);
            // The first move of the lead: r off the pass, r back along it.
            let want = axpy(axpy(c[i], -r, t), r, n);
            assert!(dist(c[p], want) < 1e-6, "{links:?} move {p}: the arc starts at {:?}, not {want:?}", c[p]);
            assert!((cyl(c[p]).1 - cyl(c[i]).1 - r).abs() < 1e-6, "{links:?} move {p}: r off the pass");
            assert!(unit(c[p], c[p + 1]).dot(n) < -0.99, "{links:?} move {p}: the first move runs in toward the pass");
            assert!(unit(c[i - 1], c[i]).dot(t) > 0.99, "{links:?} move {i}: the arc meets the pass along it");
            assert!((p..=i).all(|j| (dist(c[j], axpy(c[i], r, n)) - r).abs() < 1e-6), "{links:?}: a quarter circle of r");
            assert!(unit(c[p - 1], c[p]).dot(n) < -1.0 + 1e-9, "{links:?} move {p}: down along the join's radial");
            assert!((p - 1..=i).all(|j| on.moves[j].axis == Some(pose)), "{links:?}: the pose turns during the lead-in");
        }
        let want = format!("tangent arc leads of 1.500 mm radius - {passes} lead-ins and {passes} lead-outs written");
        assert!(on.notes.iter().any(|n| n.contains(&want)), "{links:?}: {:?}", on.notes);
    }
}

#[test]
fn the_tangent_line_lead_in_is_one_straight_move_along_the_pass_tangent() {
    let l = 2.5;
    let off = guided(&cylinder(), RotaryLead::None, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    let on = guided(&cylinder(), RotaryLead::TangentLine { length: l }, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    let passes = off.moves.iter().filter(|m| m.kind == MoveKind::Plunge).count();
    let c = centres(&on);
    let leads = lead_ins(&on, &off);
    assert_eq!(leads.len(), passes);
    for (p, i) in leads {
        assert_eq!(i, p + 1, "move {p}: the lead-in is one move from the plunge's end onto the pass");
        let t = unit(c[i], c[i + 1]);
        assert!(dist(c[p], axpy(c[i], -l, t)) < 1e-6, "move {p}: the line starts l back along the tangent");
        assert!(unit(c[p], c[i]).dot(t) > 1.0 - 1e-9, "move {p}: one straight line along the tangent");
    }
    let want = format!("tangent line leads of 2.500 mm length - {passes} lead-ins and {passes} lead-outs written");
    assert!(on.notes.iter().any(|n| n.contains(&want)), "{:?}", on.notes);
}

#[test]
fn a_tangent_arc_that_does_not_fit_under_the_hop_keeps_every_plunge_and_lift_and_says_so() {
    let off = guided(&cylinder(), RotaryLead::None, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    // A 4.5 mm arc starts at R 16.5, over the hop cylinder at R 16.
    let on = guided(&cylinder(), RotaryLead::TangentArc { radius: 4.5 }, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    assert_eq!(on.moves, off.moves, "every pass keeps today's plunge and lift");
    for want in ["pass 1 keeps its plunge - the tangent arc lead-in is not written", "does not fit under the hop", "0 lead-ins and 0 lead-outs written"] {
        assert!(on.notes.iter().any(|n| n.contains(want)), "no note says {want:?}: {:?}", on.notes);
    }
}

/// Two flanges at R 19, 2.2 to 3 mm past each end of the cut: the radial
/// plunge and lift stand 2.2 mm off them, a 1.5 mm arc or line's far end
/// does not. The guards refuse every such lead by name; without the
/// flanges the same leads are written.
#[test]
fn a_tangent_arc_or_line_a_flange_would_touch_keeps_the_plunge_and_names_the_pass() {
    let mut facets = cylinder();
    facets.extend(tube(19.0, -3.0, -2.2));
    facets.extend(tube(19.0, 42.2, 43.0));
    let off = guided(&facets, RotaryLead::None, RotaryGuidedLinks::OneWay, 22.0).unwrap();
    for (lead, shape) in [(RotaryLead::TangentArc { radius: 1.5 }, "tangent arc"), (RotaryLead::TangentLine { length: 1.5 }, "tangent line")] {
        let on = guided(&facets, lead, RotaryGuidedLinks::OneWay, 22.0).unwrap();
        assert_eq!(on.moves, off.moves, "{shape}: no lead under a flange is written");
        let want = format!("pass 1 keeps its plunge - the {shape} lead-in is not written");
        assert!(on.notes.iter().any(|n| n.contains(&want)), "{shape}: {:?}", on.notes);
        assert!(on.notes.iter().any(|n| n.contains("0 lead-ins and 0 lead-outs written")), "{shape}: {:?}", on.notes);
        let clear = guided(&cylinder(), lead, RotaryGuidedLinks::OneWay, 22.0).unwrap();
        assert!(!clear.notes.iter().any(|n| n.contains(" 0 lead-ins")), "{shape}: {:?}", clear.notes);
        assert!(lead_ins(&clear, &guided(&cylinder(), RotaryLead::None, RotaryGuidedLinks::OneWay, 22.0).unwrap()).len() >= 10);
    }
}

#[test]
fn the_door_refuses_a_tangent_arc_radius_or_line_length_by_name() {
    for bad in [0.0, -2.0, f64::NAN] {
        let e = guided(&cylinder(), RotaryLead::TangentArc { radius: bad }, RotaryGuidedLinks::OneWay, 16.0).unwrap_err();
        assert!(e.contains("Rotary Guided") && e.contains("tangent arc lead radius"), "{bad}: {e}");
        let e = guided(&cylinder(), RotaryLead::TangentLine { length: bad }, RotaryGuidedLinks::OneWay, 16.0).unwrap_err();
        assert!(e.contains("Rotary Guided") && e.contains("tangent line lead length"), "{bad}: {e}");
    }
}
