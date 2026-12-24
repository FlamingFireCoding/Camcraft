//! #8079: the tangent arc and the tangent line of Rotary Guided (the 4
//! mm ball's centres ride R 12 over a radius-10 bar, the hop at R 16 or
//! R 22).
//!
//! - No point of either shape stands past the part's axial ends: the
//!   passes run end to end, so a lead at a model end, a stated window's
//!   end or a held end (the stock going on past it, toward the chuck) is
//!   not written, and the note names the pass, the end and the reach.
//! - No lead into or out of an air gap is written: the pass starts and
//!   ends on the gap's rounded edge, where its tangent points in toward
//!   the axis, and a lead along it would run into stock that may stand in
//!   the gap and that no proof reads (round 2's blocker). The note names
//!   the pass and the depth.
//! - So on these parts Rotary Guided writes no tangent arc or line: each
//!   pass keeps its plunge and lift, as with the lead off. The shapes
//!   themselves (the arc's quarter circle, the line's one move, the move
//!   across and the plunge down the join's radial) are pinned on Rotary
//!   Flow, through the same emitter (`tangent_shapes.rs`), and at the
//!   emitter (`rotary_flow_emit::lead`).
//!
//! Every program passes the station and swept-ball pins (the exact
//! segment-to-triangle oracle). A lead that does not fit under the hop
//! is not written either.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_guided,
//! rotary_lead, rotary_lead_shape, rotary_lead_reach, rotary_lead_drive,
//! rotary_flow_emit's lead) on this suite's own parts.
//!
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_motion::cl::Toolpath;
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

/// Round 2's blocker: the parted bar cut from one solid R 11.5 bar (the
/// stock stands in the gap), a 4 mm ball. A 6 mm tangent line into the
/// gap would plunge to R 7.031 and feed through the solid bar, 4.3 mm
/// below the pass start and 3.39 mm deeper than main's deepest half
/// circle there; a 3 mm tangent arc would dip to R 10.421. No tangent
/// arc or line into or out of the gap is written, with or without the
/// stock: each pass keeps its plunge and lift, the note names the pass
/// and the depth, and no centre stands nearer the axis than the lead-off
/// program's.
#[test]
fn a_tangent_arc_or_line_into_the_gap_of_a_solid_bar_is_not_written_and_says_how_deep_it_would_dive() {
    let solid = body(|_, _| 11.5, 0.0, 40.0, 1, 64);
    let least = |p: &Toolpath| centres(p).iter().map(|c| c.x.hypot(c.y)).fold(f64::INFINITY, f64::min);
    let line = |l| RotaryLead::TangentLine { length: l };
    let arc = |r| RotaryLead::TangentArc { radius: r };
    for links in [RotaryGuidedLinks::OneWay, RotaryGuidedLinks::BothWays] {
        let off = guided_with(&gapped(), (RotaryLead::None, links, 16.0), (0.0, 40.0), Some(&solid)).unwrap();
        for (lead, stock) in [(line(6.0), Some(&solid[..])), (line(2.5), None), (line(0.3), Some(&solid[..])), (arc(3.0), Some(&solid[..])), (arc(1.5), None)] {
            let on = guided_with(&gapped(), (lead, links, 16.0), (0.0, 40.0), stock).unwrap();
            let bare = guided_with(&gapped(), (RotaryLead::None, links, 16.0), (0.0, 40.0), stock).unwrap();
            assert_eq!(on.moves, bare.moves, "{links:?} {lead:?}: no lead is written");
            assert!(says(&on, "0 lead-ins and 0 lead-outs written"), "{links:?} {lead:?}: {:?}", on.notes);
            assert!(least(&on) >= least(&off) - 1e-9, "{links:?} {lead:?}: a centre dives under the lead-off program's");
        }
        for (lead, deep) in [(line(6.0), "the 6.000 mm tangent line lead dives to R 7.031 mm"), (arc(3.0), "the 3.000 mm tangent arc lead dives to R 10.4")] {
            let on = guided_with(&gapped(), (lead, links, 16.0), (0.0, 40.0), Some(&solid)).unwrap();
            let shape = lead.name();
            let want = format!("keeps its plunge - the {shape} lead-in is not written: {deep}");
            assert!(on.notes.iter().any(|n| n.contains(&want) && n.contains("nearer the axis than its join with the pass at R 11.326 mm")), "{links:?}: {:?}", on.notes);
            assert!(says(&on, &format!("keeps its lift - the {shape} lead-out is not written: the")) && says(&on, "lead dives to R"), "{links:?}: {:?}", on.notes);
        }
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

#[test]
fn the_door_refuses_a_tangent_arc_radius_or_line_length_by_name() {
    for bad in [0.0, -2.0, f64::NAN] {
        let e = guided(&cylinder(), RotaryLead::TangentArc { radius: bad }, RotaryGuidedLinks::OneWay, 16.0).unwrap_err();
        assert!(e.contains("Rotary Guided") && e.contains("tangent arc lead radius"), "{bad}: {e}");
        let e = guided(&cylinder(), RotaryLead::TangentLine { length: bad }, RotaryGuidedLinks::OneWay, 16.0).unwrap_err();
        assert!(e.contains("Rotary Guided") && e.contains("tangent line lead length"), "{bad}: {e}");
    }
}
