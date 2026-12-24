//! #8079: the tangent arc and the tangent line of Rotary Guided (the 4
//! mm ball's centres ride R 12 over a radius-10 bar, the hop at R 16 or
//! R 22).
//!
//! - No point of either shape stands past the part's axial ends: the
//!   passes run end to end, so a lead at a model end, a stated window's
//!   end or a held end (the stock going on past it, toward the chuck) is
//!   not written, and the note names the pass, the end and the reach.
//! - Where an air gap splits the bar, the leads into and out of the gap
//!   are written. Tangent arc: the first move starts `r` off the pass and
//!   `r` back along it and runs in toward the pass; the arc turns 90
//!   degrees and meets the pass along it, and the tool comes down onto
//!   the arc's start along the join's radial. Tangent line: ONE straight
//!   move along the pass tangent onto the pass start.
//!
//! Every program passes the station and swept-ball pins (the exact
//! segment-to-triangle oracle). A lead that does not fit under the hop,
//! or that would run into the bar across the gap, is not written either.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_guided,
//! rotary_lead, rotary_lead_shape, rotary_lead_reach, rotary_lead_drive,
//! rotary_flow_emit's lead) on this suite's own parts.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{RotaryGuidedLinks, RotaryLead};

use super::parts::*;

/// The ball radius of the suite's 4 mm ball.
const R: f64 = 2.0;
/// The ball-centre radius the passes ride on the radius-10 bar.
const SKIN: f64 = 12.0;

/// The program over `facets` (stations 0 to 40) in the axial `window`,
/// the `stock` stated, pinned against the part.
fn guided_with(facets: &[Triangle], (lead, links, clear): (RotaryLead, RotaryGuidedLinks, f64), window: (f64, f64), stock: Option<&[Triangle]>) -> Result<Toolpath, String> {
    let tool = ball(2.0 * R);
    let mut p = params(&tool, Some(3.0));
    (p.pass_lead, p.links, p.clearance, p.window, p.stock) = (lead, links, clear, Some(window), stock);
    let guide = curve(SKIN, |_| 0.0, 0.0, 40.0, 40);
    let path = plan(&[guide], facets, &p).map_err(|e| e.to_string())?;
    no_gouge(&path, facets, R);
    no_swept_gouge(&path, facets, R);
    Ok(path)
}

fn guided(facets: &[Triangle], lead: RotaryLead, links: RotaryGuidedLinks, clear: f64) -> Result<Toolpath, String> {
    guided_with(facets, (lead, links, clear), (0.0, 40.0), None)
}

/// The parted bar of the #6762 suite: a 9 mm air gap from station 15.5
/// to 24.5 splits every pass.
fn gapped() -> Vec<Triangle> {
    let mut t = body(|_, _| 10.0, 0.0, 15.5, 5, 64);
    t.extend(body(|_, _| 10.0, 24.5, 40.0, 5, 64));
    t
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

/// Each pass start of the lead-off program `off` (its plunge landings)
/// in `on`: the start's index and, where a lead-in was written, the
/// index of the lead's plunge; `None` where the start keeps its plunge.
fn lead_ins(on: &Toolpath, off: &Toolpath) -> Vec<(usize, Option<usize>)> {
    let (c, starts) = (centres(on), centres(off));
    let mut from = 0;
    let mut out = Vec::new();
    for (k, s) in starts.iter().enumerate().filter(|&(k, _)| off.moves[k].kind == MoveKind::Plunge) {
        let Some(i) = (from..c.len()).find(|&j| dist(c[j], *s) < 1e-9) else {
            panic!("pass start {k} of the lead-off program is not reached")
        };
        let lead = (on.moves[i].kind != MoveKind::Plunge).then(|| (0..i).rev().find(|&j| on.moves[j].kind == MoveKind::Plunge).expect("the lead's plunge"));
        out.push((i, lead));
        from = i + 1;
    }
    out
}

#[test]
fn the_tangent_arc_lead_in_starts_r_off_and_r_back_moves_in_and_turns_90_degrees_into_the_pass() {
    let r = 1.5;
    for links in [RotaryGuidedLinks::OneWay, RotaryGuidedLinks::BothWays] {
        let off = guided(&gapped(), RotaryLead::None, links, 16.0).unwrap();
        let on = guided(&gapped(), RotaryLead::TangentArc { radius: r }, links, 16.0).unwrap();
        let c = centres(&on);
        let leads = lead_ins(&on, &off);
        let written: Vec<_> = leads.iter().filter_map(|&(i, p)| p.map(|p| (i, p))).collect();
        assert!(written.len() >= 10, "{links:?}: the passes into the gap take a lead-in: {:?}", on.notes);
        for &(i, p) in &written {
            let pose = on.moves[i].axis.expect("posed");
            let n = p3(pose[0], pose[1], pose[2]);
            let t = unit(c[i], c[i + 1]);
            // The arc's plane: the travel and the radial square to it (the
            // ball rolls over the gap's edge, so the two are not square).
            let m = axpy(n, -n.dot(t), t);
            let m = p3(m.x / m.dot(m).sqrt(), m.y / m.dot(m).sqrt(), m.z / m.dot(m).sqrt());
            assert!(c[i].z > 15.5 && c[i].z < 24.5 + 1e-9, "{links:?} move {i}: only a start at the gap takes a lead");
            // The first move of the lead: r off the pass, r back along it.
            let want = axpy(axpy(c[i], -r, t), r, m);
            assert!(dist(c[p], want) < 1e-6, "{links:?} move {p}: the arc starts at {:?}, not {want:?}", c[p]);
            assert!(unit(c[p], c[p + 1]).dot(m) < -0.99, "{links:?} move {p}: the first move runs in toward the pass");
            assert!(unit(c[i - 1], c[i]).dot(t) > 0.99, "{links:?} move {i}: the arc meets the pass along it");
            assert!((p..=i).all(|j| (dist(c[j], axpy(c[i], r, m)) - r).abs() < 1e-6), "{links:?}: a quarter circle of r");
            assert!(unit(c[p - 1], c[p]).dot(n) < -1.0 + 1e-9, "{links:?} move {p}: down along the join's radial");
            assert!((p - 1..=i).all(|j| on.moves[j].axis == Some(pose)), "{links:?}: the pose turns during the lead-in");
        }
        // The starts at the model's end keep their plunge, and say why.
        assert!(leads.iter().any(|&(i, p)| p.is_none() && (c[i].z.abs() < 1e-6 || (c[i].z - 40.0).abs() < 1e-6)), "{links:?}");
        assert!(says(&on, "past the model's end at"), "{links:?}: {:?}", on.notes);
    }
}

#[test]
fn the_tangent_line_lead_in_is_one_straight_move_along_the_pass_tangent() {
    let l = 2.5;
    let off = guided(&gapped(), RotaryLead::None, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    let on = guided(&gapped(), RotaryLead::TangentLine { length: l }, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    let c = centres(&on);
    let written: Vec<_> = lead_ins(&on, &off).into_iter().filter_map(|(i, p)| p.map(|p| (i, p))).collect();
    assert!(written.len() >= 10, "{:?}", on.notes);
    for (i, p) in written {
        assert_eq!(i, p + 1, "move {p}: the lead-in is one move from the plunge's end onto the pass");
        let t = unit(c[i], c[i + 1]);
        assert!(dist(c[p], axpy(c[i], -l, t)) < 1e-6, "move {p}: the line starts l back along the tangent");
        assert!(unit(c[p], c[i]).dot(t) > 1.0 - 1e-9, "move {p}: one straight line along the tangent");
    }
}

#[test]
fn a_tangent_arc_that_does_not_fit_under_the_hop_keeps_every_plunge_and_lift_and_says_so() {
    let off = guided(&cylinder(), RotaryLead::None, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    // A 4.5 mm arc starts at R 16.5, over the hop cylinder at R 16.
    let on = guided(&cylinder(), RotaryLead::TangentArc { radius: 4.5 }, RotaryGuidedLinks::BothWays, 16.0).unwrap();
    assert_eq!(on.moves, off.moves, "every pass keeps today's plunge and lift");
    for want in ["pass 1 keeps its plunge - the tangent arc lead-in is not written", "does not fit under the hop", "0 lead-ins and 0 lead-outs written"] {
        assert!(says(&on, want), "no note says {want:?}: {:?}", on.notes);
    }
}

/// The pre-review's blocker: a bar held in stock 8 mm past both ends (a
/// chuck past one of them), a 60 mm and a 20 mm tangent line. Each lead
/// would feed along the axis through the held stock, where nothing is
/// modelled. None is written: every pass keeps its plunge and lift, and
/// the note names the pass, the held end and the reach.
#[test]
fn a_tangent_line_past_a_held_end_is_not_written_and_says_why() {
    let stock = body(|_, _| 11.5, -8.0, 48.0, 1, 64);
    let off = guided_with(&cylinder(), (RotaryLead::None, RotaryGuidedLinks::OneWay, 16.0), (0.0, 40.0), Some(&stock)).unwrap();
    for (l, want) in [
        (60.0, "pass 1 keeps its plunge - the tangent line lead-in is not written: the 60.000 mm tangent line lead reaches axial station -60.000 mm, 60.000 mm past the model's end, where the stock is held past it at 0.000 mm"),
        (20.0, "pass 1 keeps its lift - the tangent line lead-out is not written: the 20.000 mm tangent line lead reaches axial station 60.000 mm, 20.000 mm past the model's end, where the stock is held past it at 40.000 mm"),
    ] {
        let on = guided_with(&cylinder(), (RotaryLead::TangentLine { length: l }, RotaryGuidedLinks::OneWay, 16.0), (0.0, 40.0), Some(&stock)).unwrap();
        assert_eq!(on.moves, off.moves, "{l}: no lead past a held end is written");
        assert!(says(&on, want), "{l}: no note says {want:?}: {:?}", on.notes);
        assert!(says(&on, "0 lead-ins and 0 lead-outs written"), "{l}: {:?}", on.notes);
        let reach = centres(&on).iter().map(|q| (-q.z).max(q.z - 40.0)).fold(f64::NEG_INFINITY, f64::max);
        assert!(reach <= 1e-9, "{l}: a move reaches {reach} mm past an end");
    }
}

/// A free end and a stated window's end bound the leads the same way.
#[test]
fn a_tangent_arc_or_line_past_a_free_end_or_the_window_end_is_not_written() {
    for (lead, shape) in [(RotaryLead::TangentArc { radius: 1.5 }, "tangent arc"), (RotaryLead::TangentLine { length: 1.5 }, "tangent line")] {
        let on = guided(&cylinder(), lead, RotaryGuidedLinks::OneWay, 22.0).unwrap();
        let want = format!("pass 1 keeps its plunge - the {shape} lead-in is not written: the 1.500 mm {shape} lead reaches axial station -1.500 mm, 1.500 mm past the model's end at 0.000 mm");
        assert!(says(&on, &want), "{shape}: {:?}", on.notes);
        let win = guided_with(&cylinder(), (lead, RotaryGuidedLinks::OneWay, 22.0), (2.0, 38.0), None).unwrap();
        assert!(says(&win, "past the stated axial window's end at 2.000 mm"), "{shape}: {:?}", win.notes);
        assert!(says(&win, "0 lead-ins and 0 lead-outs written"), "{shape}: {:?}", win.notes);
    }
}

/// A 9 mm line into the far side of the gap would run back into the
/// near bar: the swept-ball proof refuses it by name.
#[test]
fn a_tangent_line_that_would_run_into_the_bar_across_the_gap_keeps_the_plunge() {
    let on = guided(&gapped(), RotaryLead::TangentLine { length: 9.0 }, RotaryGuidedLinks::OneWay, 16.0).unwrap();
    assert!(on.notes.iter().any(|n| n.contains("keeps its plunge - the tangent line lead-in is not written") && n.contains("gouge")), "{:?}", on.notes);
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
